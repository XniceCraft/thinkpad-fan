use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixListener};

const NAME: &[u8] = b"thinkpad-fan-singleton";

pub struct Instance {
    _listener: UnixListener,
}

pub fn acquire() -> Option<Instance> {
    let address = SocketAddr::from_abstract_name(NAME).ok()?;
    UnixListener::bind_addr(&address)
        .ok()
        .map(|listener| Instance {
            _listener: listener,
        })
}
