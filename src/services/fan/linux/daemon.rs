use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::Arc;
use std::thread;

use super::{LinuxBackend, socket_path};

use crate::services::fan::{FanBackend, FanError};

use super::protocol;

const SOCKET_MODE: u32 = 0o660;

pub fn serve() -> Result<(), FanError> {
    let backend = Arc::new(LinuxBackend::new("/sys")?);
    let path = socket_path();
    let listener = bind(&path)?;
    crate::debug_log!("helper: listening on {}", path.display());

    for connection in listener.incoming() {
        match connection {
            Ok(stream) => {
                let backend = Arc::clone(&backend);
                let _ = thread::spawn(move || {
                    if let Err(error) = handle(&backend, stream) {
                        crate::debug_log!("helper: connection failed: {error}");
                    }
                });
            }
            Err(error) => {
                crate::debug_log!("helper: accept failed: {error}");
                break;
            }
        }
    }

    backend.restore_safe();
    Ok(())
}

fn bind(path: &Path) -> io::Result<UnixListener> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    if path.exists() {
        if UnixStream::connect(path).is_ok() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "another helper is already listening",
            ));
        }
        fs::remove_file(path)?;
    }
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(SOCKET_MODE))?;
    Ok(listener)
}

fn handle(backend: &LinuxBackend, stream: UnixStream) -> io::Result<()> {
    let mut stream = BufReader::new(stream);
    let mut request = String::new();
    loop {
        request.clear();
        if stream.read_line(&mut request)? == 0 {
            return Ok(());
        }
        let response = respond(backend, request.trim_end());
        let stream = stream.get_mut();
        stream.write_all(response.as_bytes())?;
        stream.write_all(b"\n")?;
        stream.flush()?;
    }
}

fn respond(backend: &LinuxBackend, request: &str) -> String {
    let verb = request
        .split_once(protocol::separator())
        .map_or(request, |(verb, _)| verb);
    let result = match verb {
        "read" => backend
            .read()
            .map(|snapshot| protocol::format_snapshot(&snapshot)),
        "capabilities" => backend.capabilities().map(protocol::format_capabilities),
        "control" => backend.control().map(protocol::format_control),
        "set_auto" => backend.set_auto().map(|()| protocol::ok_line()),
        "set_level" => protocol::parse_set_level(request)
            .ok_or(FanError::Parse)
            .and_then(|level| backend.set_level(level))
            .map(|()| protocol::ok_line()),
        "set_full_speed" => backend.set_full_speed().map(|()| protocol::ok_line()),
        "restore_safe" => {
            backend.restore_safe();
            Ok(protocol::ok_line())
        }
        _ => Err(FanError::Parse),
    };
    result.unwrap_or_else(|error| protocol::error_line(&error))
}
