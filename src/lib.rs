//! Library surface for i-dream.
//!
//! The binary at `src/main.rs` keeps its own private module tree. This file
//! exposes a small public surface for cross-binary code (the platform
//! abstraction in particular) and for integration tests under `tests/`.
//!
//! Phase A of the Windows-port-and-federation work introduces the platform
//! abstraction; further phases (B onward) may add more public modules here.

pub mod platform;
pub mod report;
pub mod signals;
