//! Layer 4: Windows OS Integration Adapters (`windows-rs`).
//!
//! All `unsafe` Win32/DWM calls are isolated inside this module behind `core::ports` traits.

#[cfg(windows)]
pub mod display;
#[cfg(windows)]
pub mod hooks;
#[cfg(windows)]
pub mod window_manager;
