//! Layer 3: Core Orchestration Engine (Pure Rust, zero Win32 unsafe calls).

pub mod animator;
pub mod error;
pub mod layout;
pub mod ports;
pub mod state_machine;
pub mod types;

/// Default drawer width percentage per SRS FR-001 / Data Dictionary (`DOCKED_APPS.width_percent`).
pub const DEFAULT_WIDTH_PERCENT: u8 = 60;

/// Minimum allowed drawer width percentage per SRS FR-007.
pub const MIN_WIDTH_PERCENT: u8 = 30;

/// Maximum allowed drawer width percentage per SRS FR-007.
pub const MAX_WIDTH_PERCENT: u8 = 85;

/// Edge Guard Zone excluded from top and bottom of screen edges in physical pixels (SRS FR-008).
pub const EDGE_GUARD_ZONE_PX: i32 = 60;

/// Maximum docked applications per screen edge (SRS FR-002).
pub const MAX_APPS_PER_EDGE: usize = 5;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_constants_match_srs_bounds() {
        assert_eq!(MIN_WIDTH_PERCENT, 30);
        assert_eq!(MAX_WIDTH_PERCENT, 85);
        assert_eq!(DEFAULT_WIDTH_PERCENT, 60);
        assert_eq!(EDGE_GUARD_ZONE_PX, 60);
        assert_eq!(MAX_APPS_PER_EDGE, 5);
    }
}
