//! Library surface for i-dream.
//!
//! The binary at `src/main.rs` keeps its own private module tree. This file
//! exposes a small public surface for cross-binary code (the platform
//! abstraction in particular) and for integration tests under `tests/`.
//!
//! Phase 2 of the Windows-port-and-federation rebuild introduces the platform
//! abstraction; further phases may add more public modules here.

pub mod platform;
pub mod signals;
