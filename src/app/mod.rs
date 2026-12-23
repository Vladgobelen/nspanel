//! Приложение: точка входа, runtime, poll-цикл, события.

pub mod events;
pub mod geometry;
pub mod poll;
pub mod r#loop;
pub mod reconnect;
pub mod run;
pub mod runtime;
pub mod setup;
pub mod sockets;
pub mod timers;

pub use run::run;