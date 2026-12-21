//! Universal Edge Drawer (UED) — Core Engine & OS Integration Library.
//!
//! Architecture layers (strictly top-down dependency flow):
//! - `core`: Pure Rust orchestration (state machine, layout/DPI math, animator, ports). Zero unsafe Win32.
//! - `os`: Win32 & DWM adapters (`windows-rs`) isolated behind `core::ports` traits.
//! - `storage`: Local persistence (atomic JSON crash snapshots, SQLite WAL in Phase 2).

pub mod core;
pub mod os;
pub mod storage;
