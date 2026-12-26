//! Приложение: точка входа, runtime, poll-цикл, события.

pub mod autohide;
pub mod geometry;
pub mod r#loop;
pub mod reconnect;
pub mod run;
pub mod runtime;
pub mod setup;
pub mod sockets;

pub use run::run;
