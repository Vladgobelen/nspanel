#![forbid(unsafe_code)]
//! nspanel — панель NSDE на тулките nstk.

mod app;
mod bridge;
mod config;
mod panel;
mod widget;

fn main() {
    if let Err(e) = app::run() {
        eprintln!("nspanel: fatal error: {e}");
        std::process::exit(1);
    }
}
