//! Точка входа панели.

use crate::app::runtime::Runtime;

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut rt = Runtime::setup()?;
    crate::app::r#loop::run(&mut rt)
}