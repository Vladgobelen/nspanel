//! Связь с nsbridge: Unix-сокет, фреймовый протокол, переподключение.

pub mod connect;
pub mod ipc;

pub use connect::socket_path;
pub use ipc::{build_frame, parse_frames, UnixStreamClient};