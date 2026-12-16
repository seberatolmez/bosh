//! `bosh` core library.
//!
//! Pure parsing, suggestion matching, terminal protocol, and line-buffer logic
//! are platform-independent so they compile and test cleanly on any host OS.
//! Linux-specific PTY, `termios`, `memfd`, and `/proc` code is isolated behind
//! `#[cfg(target_os = "linux")]`.

pub mod cli;
pub mod editor;
pub mod engine;
pub mod fs_cache;
pub mod parser;
pub mod protocol;

#[cfg(target_os = "linux")]
pub mod pty;
