// Minimal native Wayland SHM client to isolate cocoa-way's renderer from the
// waypipe transport. Connects directly to a locally-running cocoa-way (no
// waypipe), creates an xdg_toplevel, and commits a solid-red ARGB8888 wl_shm
// buffer.
//
//   RED window  -> cocoa-way's Metal renderer blits wl_shm fine; the black
//                  windows over `vm gui` are a waypipe-darwin transport bug.
//   BLACK window -> cocoa-way itself never blits committed wl_shm buffers.
//
// Run:  WAYLAND_DISPLAY=wayland-1 XDG_RUNTIME_DIR=<cocoa-way dir> render-test
use std::io::Write;
use std::os::fd::AsFd;

use wayland_client::{
    globals::{registry_queue_init, GlobalListContents},
    protocol::{wl_buffer, wl_compositor, wl_registry, wl_shm, wl_shm_pool, wl_surface},
    Connection, Dispatch, QueueHandle,
};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

struct State {
    shm: wl_shm::WlShm,
    surface: wl_surface::WlSurface,
    configured: bool,
    drawn: bool,
    width: i32,
    height: i32,
}

fn main() {
    env_logger::init();
    let conn = Connection::connect_to_env()
        .expect("connect failed — is cocoa-way running and WAYLAND_DISPLAY/XDG_RUNTIME_DIR set?");
    let (globals, mut event_queue) = registry_queue_init::<State>(&conn).unwrap();
    let qh = event_queue.handle();

    let compositor: wl_compositor::WlCompositor =
        globals.bind(&qh, 1..=4, ()).expect("wl_compositor");
    let shm: wl_shm::WlShm = globals.bind(&qh, 1..=1, ()).expect("wl_shm");
    let wm_base: xdg_wm_base::XdgWmBase = globals.bind(&qh, 1..=6, ()).expect("xdg_wm_base");

    let surface = compositor.create_surface(&qh, ());
    let xdg_surface = wm_base.get_xdg_surface(&surface, &qh, ());
    let toplevel = xdg_surface.get_toplevel(&qh, ());
    toplevel.set_title("cocoa-way render-test".to_string());
    surface.commit();

    let mut state = State {
        shm,
        surface,
        configured: false,
        drawn: false,
        width: 400,
        height: 300,
    };

    println!("render-test: connected. Waiting for configure, then committing solid red…");
    loop {
        event_queue.blocking_dispatch(&mut state).unwrap();
        if state.configured && !state.drawn {
            draw(&state, &qh);
            state.drawn = true;
            println!(
                "render-test: committed a solid-red ARGB8888 buffer ({}x{}).",
                state.width, state.height
            );
            println!("  RED  -> cocoa-way renderer OK; black `vm gui` = waypipe transport bug.");
            println!("  BLACK-> cocoa-way is not blitting wl_shm buffers.");
        }
    }
}

fn draw(state: &State, qh: &QueueHandle<State>) {
    let (w, h) = (state.width, state.height);
    let stride = w * 4;
    let size = (stride * h) as usize;

    let mut file = tempfile::tempfile().unwrap();
    let mut pixels = vec![0u8; size];
    for px in pixels.chunks_exact_mut(4) {
        // ARGB8888 stored little-endian: bytes [B, G, R, A]
        px[0] = 0x00; // B
        px[1] = 0x00; // G
        px[2] = 0xFF; // R
        px[3] = 0xFF; // A
    }
    file.write_all(&pixels).unwrap();
    file.flush().unwrap();

    let pool = state.shm.create_pool(file.as_fd(), size as i32, qh, ());
    let buffer = pool.create_buffer(0, w, h, stride, wl_shm::Format::Argb8888, qh, ());
    state.surface.attach(Some(&buffer), 0, 0);
    state.surface.damage(0, 0, w, h);
    state.surface.commit();
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for State {
    fn event(
        _: &mut Self,
        wm_base: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm_base.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for State {
    fn event(
        state: &mut Self,
        xdg_surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            xdg_surface.ack_configure(serial);
            state.configured = true;
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for State {
    fn event(
        state: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_toplevel::Event::Configure { width, height, .. } = event {
            if width > 0 && height > 0 {
                state.width = width;
                state.height = height;
            }
        }
    }
}

wayland_client::delegate_noop!(State: ignore wl_compositor::WlCompositor);
wayland_client::delegate_noop!(State: ignore wl_surface::WlSurface);
wayland_client::delegate_noop!(State: ignore wl_shm::WlShm);
wayland_client::delegate_noop!(State: ignore wl_shm_pool::WlShmPool);
wayland_client::delegate_noop!(State: ignore wl_buffer::WlBuffer);
