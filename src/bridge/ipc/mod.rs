//! Транспорт и фреймовый протокол к nsbridge.

pub mod client;
pub mod frame;

pub use client::UnixStreamClient;
pub use frame::{build_frame, parse_frames, MAX_FRAME};
