//! Linux sensors and terminal handling.

mod mem;
mod rapl;

pub mod cpu;
pub mod term;

/// Nothing to set up on Linux.
pub fn setup() {}
