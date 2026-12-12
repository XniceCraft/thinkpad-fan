use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::Mutex;

use crate::services::fan::{Capabilities, FanBackend, FanControl, FanError};
use crate::types::fan::{FanLevel, Snapshot};

use super::protocol;
use super::socket_path;

pub struct RemoteBackend {
    connection: Mutex<BufReader<UnixStream>>,
}

impl RemoteBackend {
    pub fn connect() -> Result<Self, FanError> {
        let connection = open().map_err(|error| {
            crate::debug_log!("remote: cannot reach helper: {error}");
            FanError::Unavailable
        })?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    fn request(&self, request: &str) -> Result<String, FanError> {
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| FanError::Io(io::Error::other("helper connection lock poisoned")))?;
        match exchange(&mut connection, request) {
            Ok(line) => Ok(line),
            Err(error) => {
                crate::debug_log!("remote: reconnecting after: {error}");
                *connection = open()?;
                exchange(&mut connection, request)
            }
        }
    }
}

impl FanBackend for RemoteBackend {
    fn capabilities(&self) -> Result<Capabilities, FanError> {
        protocol::parse_capabilities(&self.request("capabilities")?)
    }

    fn read(&self) -> Result<Snapshot, FanError> {
        protocol::parse_snapshot(&self.request("read")?)
    }

    fn control(&self) -> Result<Option<FanControl>, FanError> {
        protocol::parse_control(&self.request("control")?)
    }

    fn set_auto(&self) -> Result<(), FanError> {
        protocol::parse_unit(&self.request("set_auto")?)
    }

    fn set_level(&self, level: FanLevel) -> Result<(), FanError> {
        protocol::parse_unit(&self.request(&format!("set_level\t{}", level.value()))?)
    }

    fn set_full_speed(&self) -> Result<(), FanError> {
        protocol::parse_unit(&self.request("set_full_speed")?)
    }

    fn restore_safe(&self) {
        if let Err(error) = self.request("restore_safe") {
            crate::debug_log!("remote: restore failed: {error}");
        }
    }
}

fn open() -> io::Result<BufReader<UnixStream>> {
    UnixStream::connect(socket_path()).map(BufReader::new)
}

fn exchange(connection: &mut BufReader<UnixStream>, request: &str) -> Result<String, FanError> {
    let stream = connection.get_mut();
    stream.write_all(request.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.flush()?;

    let mut line = String::new();
    if connection.read_line(&mut line)? == 0 {
        return Err(FanError::Io(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "helper closed the connection",
        )));
    }
    Ok(line.trim_end().to_owned())
}
