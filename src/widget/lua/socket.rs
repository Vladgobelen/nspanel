//! `socket` userdata для Lua-виджетов (`socket:read()`, `socket:write(frame)`).

use std::cell::RefCell;
use std::os::fd::AsRawFd;
use std::rc::Rc;

use mlua::{Lua, LuaString, UserData, UserDataMethods};
use nix::errno::Errno;
use nix::sys::socket::{recv, MsgFlags};

use crate::bridge::ipc::UnixStreamClient;

pub struct LuaSocket {
    pub widget_id: String,
    pub stream: Rc<RefCell<UnixStreamClient>>,
}

fn recv_exact_nonblock(fd: i32, buf: &mut [u8]) -> Result<bool, Errno> {
    let mut read_total = 0;
    while read_total < buf.len() {
        match recv(fd, &mut buf[read_total..], MsgFlags::empty()) {
            Ok(0) => return Ok(false),
            Ok(n) => read_total += n,
            Err(Errno::EAGAIN) if read_total == 0 => return Ok(false),
            Err(Errno::EAGAIN) | Err(Errno::EINTR) => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(true)
}

impl UserData for LuaSocket {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method_mut("read", |lua: &Lua, this, ()| {
            let frames_tbl = lua.create_table()?;
            let fd = this.stream.borrow().as_raw_fd();
            let mut idx = 1usize;

            loop {
                let mut hdr = [0u8; 4];
                match recv_exact_nonblock(fd, &mut hdr) {
                    Ok(true) => {}
                    Ok(false) => break,
                    Err(e) => {
                        eprintln!("[CLICK-TRACE:SOCK] '{}' read hdr err: {e}", this.widget_id);
                        break;
                    }
                }
                let len = u32::from_be_bytes(hdr) as usize;
                if len == 0 || len > 16 * 1024 * 1024 {
                    break;
                }
                let mut body = vec![0u8; len];
                match recv_exact_nonblock(fd, &mut body) {
                    Ok(true) => {
                        let s = lua.create_string(&body)?;
                        frames_tbl.set(idx, s)?;
                        idx += 1;
                    }
                    Ok(false) => break,
                    Err(e) => {
                        eprintln!("[CLICK-TRACE:SOCK] '{}' read body err: {e}", this.widget_id);
                        break;
                    }
                }
            }

            Ok(frames_tbl)
        });

        methods.add_method_mut("write", |_, this, data: LuaString| {
            let bytes = data.as_bytes();
            let payload_preview = if bytes.len() > 4 {
                String::from_utf8_lossy(&bytes[4..]).to_string()
            } else {
                format!("<{} bytes>", bytes.len())
            };
            match this.stream.borrow_mut().write_all(&bytes) {
                Ok(()) => {
                    eprintln!(
                        "[CLICK-TRACE:3-SOCK-WRITE] '{}' OK ({} bytes) payload={}",
                        this.widget_id,
                        bytes.len(),
                        payload_preview
                    );
                    Ok(true)
                }
                Err(e) => {
                    eprintln!(
                        "[CLICK-TRACE:3-SOCK-WRITE] '{}' ERR: {e} payload={}",
                        this.widget_id,
                        payload_preview
                    );
                    Ok(false)
                }
            }
        });
    }
}
