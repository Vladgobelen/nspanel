//! Транспорт: неблокирующий Unix-сокет-клиент.

use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::Path;

use nix::sys::socket::{recv, MsgFlags};

/// Неблокирующий Unix-сокет-клиент.
pub struct UnixStreamClient {
    stream: UnixStream,
}

impl UnixStreamClient {
    pub fn connect<P: AsRef<Path>>(path: P) -> io::Result<Self> {
        let stream = UnixStream::connect(path)?;
        stream.set_nonblocking(true)?;
        Ok(Self { stream })
    }

    pub fn try_clone(&self) -> io::Result<Self> {
        let stream = self.stream.try_clone()?;
        Ok(Self { stream })
    }

    /// `Ok(0)` — EOF, `Ok(n>0)` — есть данные, `WouldBlock` — нет данных.
    pub fn peek(&mut self) -> io::Result<usize> {
        let mut buf = [0u8; 1];
        match recv(self.stream.as_raw_fd(), &mut buf, MsgFlags::MSG_PEEK) {
            Ok(n) => Ok(n),
            Err(nix::errno::Errno::EAGAIN) => {
                Err(io::Error::from(io::ErrorKind::WouldBlock))
            }
            Err(e) => Err(io::Error::from_raw_os_error(e as i32)),
        }
    }

    pub fn read_into(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.stream.read(buf)
    }

    pub fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
        self.stream.write_all(data)?;
        self.stream.flush()?;
        Ok(())
    }

    pub fn as_raw_fd(&self) -> RawFd {
        self.stream.as_raw_fd()
    }
}

impl AsRawFd for UnixStreamClient {
    fn as_raw_fd(&self) -> RawFd {
        self.stream.as_raw_fd()
    }
}