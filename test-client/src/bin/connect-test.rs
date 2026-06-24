// Tiny probe: why does std UnixStream::connect fail where python succeeds?
use std::os::unix::net::UnixStream;

fn main() {
    let p = std::env::args().nth(1).expect("usage: connect-test <socket-path>");
    match UnixStream::connect(&p) {
        Ok(_) => println!("connected OK: {p}"),
        Err(e) => println!(
            "connect ERR: {e} (kind={:?}, raw_os_error={:?}) path_len={}",
            e.kind(),
            e.raw_os_error(),
            p.len()
        ),
    }
}
