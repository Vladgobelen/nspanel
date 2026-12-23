//! Транспорт и фреймовый протокол к nsbridge.

pub mod frame;
pub mod socket;

pub use frame::{build_frame, parse_frames, MAX_FRAME};
pub use socket::UnixStreamClient;