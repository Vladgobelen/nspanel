//! Неблокирующий клиент Unix-сокета с автопереподключением и буферизацией входящих фреймов.

use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use nix::sys::socket::{recv, MsgFlags};

use super::frame::{build_frame, parse_frames};

/// Неблокирующий клиент Unix-сокета с буфером входящих фреймов и автоматическим реконнектом.
pub struct UnixStreamClient {
    path: PathBuf,
    stream: UnixStream,
    read_buf: Vec<u8>,
    disconnected: bool,
}

fn configure_client_stream(stream: &UnixStream) {
    let fd = stream.as_raw_fd();
    let buf_size: libc::c_int = 1024 * 1024;
    unsafe {
        libc::setsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_SNDBUF,
            &buf_size as *const _ as *const libc::c_void,
            std::mem::size_of::<libc::c_int>() as libc::socklen_t,
        );
        libc::setsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_RCVBUF,
            &buf_size as *const _ as *const libc::c_void,
            std::mem::size_of::<libc::c_int>() as libc::socklen_t,
        );
    }
}

impl UnixStreamClient {
    pub fn connect<P: AsRef<Path>>(path: P) -> io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let stream = UnixStream::connect(&path)?;
        configure_client_stream(&stream);
        stream.set_nonblocking(true)?;
        Ok(Self {
            path,
            stream,
            read_buf: Vec::with_capacity(65536),
            disconnected: false,
        })
    }

    pub fn try_clone(&self) -> io::Result<Self> {
        let stream = self.stream.try_clone()?;
        Ok(Self {
            path: self.path.clone(),
            stream,
            read_buf: Vec::new(),
            disconnected: self.disconnected,
        })
    }

    pub fn raw_fd(&self) -> RawFd {
        self.stream.as_raw_fd()
    }

    pub fn as_raw_fd(&self) -> RawFd {
        self.stream.as_raw_fd()
    }

    pub fn is_disconnected(&self) -> bool {
        self.disconnected
    }

    /// `Ok(0)` — EOF, `Ok(n>0)` — есть данные, `WouldBlock` — нет данных.
    pub fn peek(&mut self) -> io::Result<usize> {
        let mut buf = [0u8; 1];
        match recv(self.stream.as_raw_fd(), &mut buf, MsgFlags::MSG_PEEK) {
            Ok(0) => {
                self.disconnected = true;
                Ok(0)
            }
            Ok(n) => Ok(n),
            Err(nix::errno::Errno::EAGAIN) => Err(io::Error::from(io::ErrorKind::WouldBlock)),
            Err(e) => {
                self.disconnected = true;
                Err(io::Error::from_raw_os_error(e as i32))
            }
        }
    }

    /// Переустановить соединение прямо сейчас и запросить актуальное состояние окон.
    pub fn reconnect_now(&mut self) -> io::Result<()> {
        let stream = UnixStream::connect(&self.path)?;
        configure_client_stream(&stream);
        stream.set_nonblocking(true)?;
        self.stream = stream;
        self.read_buf.clear();
        self.disconnected = false;
        if let Ok(req) = build_frame(br#"{"type":"request"}"#) {
            let _ = self.write_raw(&req);
        }
        eprintln!("[bridge-ipc] reconnected to {:?}", self.path);
        Ok(())
    }

    fn write_raw(&mut self, mut data: &[u8]) -> io::Result<()> {
        while !data.is_empty() {
            match self.stream.write(data) {
                Ok(0) => {
                    self.disconnected = true;
                    return Err(io::Error::new(io::ErrorKind::WriteZero, "socket closed"));
                }
                Ok(n) => {
                    data = &data[n..];
                }
                Err(ref e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                    let mut pfd = libc::pollfd {
                        fd: self.stream.as_raw_fd(),
                        events: libc::POLLOUT,
                        revents: 0,
                    };
                    let rc = unsafe { libc::poll(&mut pfd, 1, 100) };
                    if rc <= 0 || (pfd.revents & (libc::POLLERR | libc::POLLHUP)) != 0 {
                        self.disconnected = true;
                        return Err(io::Error::new(
                            io::ErrorKind::BrokenPipe,
                            "socket write blocked/closed",
                        ));
                    }
                }
                Err(e) => {
                    self.disconnected = true;
                    return Err(e);
                }
            }
        }
        Ok(())
    }

    /// Надёжная запись: при разрыве сокета мгновенно переподключается и повторяет отправку.
    pub fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
        if self.disconnected {
            self.reconnect_now()?;
            return self.write_raw(data);
        }

        match self.write_raw(data) {
            Ok(()) => Ok(()),
            Err(first_err) => {
                eprintln!(
                    "[bridge-ipc] write failed ({first_err}), attempting immediate reconnect..."
                );
                self.reconnect_now()?;
                self.write_raw(data)
            }
        }
    }

    /// Прочитать все доступные данные из сокета и разобрать готовые фреймы.
    pub fn read_frames(&mut self) -> io::Result<Vec<Vec<u8>>> {
        if self.disconnected {
            let _ = self.reconnect_now();
        }

        let mut tmp = [0u8; 16384];
        loop {
            match self.stream.read(&mut tmp) {
                Ok(0) => {
                    self.disconnected = true;
                    let _ = self.reconnect_now();
                    break;
                }
                Ok(n) => self.read_buf.extend_from_slice(&tmp[..n]),
                Err(ref e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => {
                    self.disconnected = true;
                    let _ = self.reconnect_now();
                    return Err(e);
                }
            }
        }
        parse_frames(&mut self.read_buf)
    }
}

impl AsRawFd for UnixStreamClient {
    fn as_raw_fd(&self) -> RawFd {
        self.stream.as_raw_fd()
    }
}
