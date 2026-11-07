//! Core library of the harness. The TUI is declared only from the binary.

pub mod conversation;
pub mod provider;
pub mod sse;

/// Entry point called by the binary.
pub fn run() {
    println!("Hello, world!");
}
