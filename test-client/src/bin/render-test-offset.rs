// Variant of render-test that replicates foot's *exact* wl_shm geometry as seen
// over waypipe: a 512 MiB pool with the buffer placed at a 128 MiB offset.
// This bypasses waypipe entirely to isolate whether cocoa-way honors a non-zero
// wl_shm_pool buffer offset (and a large, sparse, unlinked pool fd).
//
//   RED window  -> cocoa-way handles offset+large pool fine; bug is waypipe's
//                  mapping coherence (data written but not visible to compositor).
//   BLACK window -> cocoa-way mishandles the buffer offset / large pool; the
//                   fix belongs in cocoa-way (or the OS mapping path).
use std::io::{Seek, SeekFrom, Write};
use std::os::fd::AsFd;

use wayland_client::{
    globals::{registry_queue_init, GlobalListContents},
    protocol::{wl_buffer, wl_compositor, wl_registry, wl_shm, wl_shm_pool, wl_surface},
    Connection, Dispatch, QueueHandle,
};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

// foot-over-waypipe values observed in the wire trace:
const POOL_SIZE: i64 = 536_870_912; // 512 MiB
const BUF_OFFSET: i32 = 134_217_728; // 128 MiB
const W: i32 = 1593;
const H: i32 = 1196;
const STRIDE: i32 = 6400;

struct State {
    shm: wl_shm::WlShm,
    surface: wl_surface::WlSurface,
    configured: bool,
    drawn: bool,
}

fn main() {
    env_logger::init();
    let conn = Connection::connect_to_env().expect("connect failed");
    let (globals, mut event_queue) = registry_queue_init::<State>(&conn).unwrap();
    let qh = event_queue.handle();

    let compositor: wl_compositor::WlCompositor = globals.bind(&qh, 1..=4, ()).expect("wl_compositor");
    let shm: wl_shm::WlShm = globals.bind(&qh, 1..=1, ()).expect("wl_shm");
    let wm_base: xdg_wm_base::XdgWmBase = globals.bind(&qh, 1..=6, ()).expect("xdg_wm_base");

    let surface = compositor.create_surface(&qh, ());
    let xdg_surface = wm_base.get_xdg_surface(&surface, &qh, ());
    let toplevel = xdg_surface.get_toplevel(&qh, ());
    toplevel.set_title("cocoa-way render-test-offset".to_string());
    surface.commit();

    let mut state = State { shm, surface, configured: false, drawn: false };

    println!("render-test-offset: 512MiB pool, buffer @128MiB offset (foot geometry)…");
    loop {
        event_queue.blocking_dispatch(&mut state).unwrap();
        if state.configured && !state.drawn {
            draw(&state, &qh);
            state.drawn = true;
            println!("render-test-offset: committed red buffer at offset {BUF_OFFSET}.");
        }
    }
}

fn draw(state: &State, qh: &QueueHandle<State>) {
    let buf_bytes = (STRIDE * H) as usize;
    // Create a tempfile, unlink-like via tempfile crate, size it to 512 MiB
    // (sparse), then write the red buffer ONLY at the 128 MiB offset.
    let mut file = tempfile::tempfile().unwrap();
    file.set_len(POOL_SIZE as u64).unwrap();
    file.seek(SeekFrom::Start(BUF_OFFSET as u64)).unwrap();
    let mut pixels = vec![0u8; buf_bytes];
    for px in pixels.chunks_exact_mut(4) {
        px[0] = 0x00; // B
        px[1] = 0x00; // G
        px[2] = 0xFF; // R
        px[3] = 0xFF; // A
    }
    file.write_all(&pixels).unwrap();
    file.flush().unwrap();

    let pool = state.shm.create_pool(file.as_fd(), POOL_SIZE as i32, qh, ());
    let buffer = pool.create_buffer(BUF_OFFSET, W, H, STRIDE, wl_shm::Format::Argb8888, qh, ());
    state.surface.attach(Some(&buffer), 0, 0);
    state.surface.damage(0, 0, W, H);
    state.surface.commit();
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<xdg_wm_base::XdgWmBase, ()> for State {
    fn event(_: &mut Self, wm_base: &xdg_wm_base::XdgWmBase, event: xdg_wm_base::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let xdg_wm_base::Event::Ping { serial } = event { wm_base.pong(serial); }
    }
}
impl Dispatch<xdg_surface::XdgSurface, ()> for State {
    fn event(state: &mut Self, xdg_surface: &xdg_surface::XdgSurface, event: xdg_surface::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let xdg_surface::Event::Configure { serial } = event {
            xdg_surface.ack_configure(serial);
            state.configured = true;
        }
    }
}
impl Dispatch<xdg_toplevel::XdgToplevel, ()> for State {
    fn event(_: &mut Self, _: &xdg_toplevel::XdgToplevel, _: xdg_toplevel::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

wayland_client::delegate_noop!(State: ignore wl_compositor::WlCompositor);
wayland_client::delegate_noop!(State: ignore wl_surface::WlSurface);
wayland_client::delegate_noop!(State: ignore wl_shm::WlShm);
wayland_client::delegate_noop!(State: ignore wl_shm_pool::WlShmPool);
wayland_client::delegate_noop!(State: ignore wl_buffer::WlBuffer);
