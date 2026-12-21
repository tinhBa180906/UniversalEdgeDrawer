use serde::Serialize;
use thiserror::Error;

use super::types::EdgeSide;

/// Structured error type shared across Core, OS Adapters, Storage, and IPC.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "code", content = "details", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AppError {
    #[error("UIPI access denied for elevated window {hwnd_hex}")]
    UipiAccessDenied { hwnd_hex: String },

    #[error("invalid target window: {reason}")]
    InvalidWindow { reason: String },

    #[error("invalid drawer width percent {value} (must be 30..=85)")]
    InvalidWidthPercent { value: u8 },

    #[error("slot limit reached on {edge:?} edge (max {max})")]
    SlotLimitReached { edge: EdgeSide, max: usize },

    #[error("snapshot persistence failed: {message}")]
    SnapshotFailed { message: String },

    #[error("no active display monitor found")]
    MonitorNotFound,

    #[error("drawer animation already in progress")]
    AnimationInProgress,

    #[error("no docked window available on {edge:?} edge")]
    DrawerEmpty { edge: EdgeSide },

    #[error("OS integration error: {message}")]
    OsError { message: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uipi_error_serializes_with_structured_code() {
        let err = AppError::UipiAccessDenied {
            hwnd_hex: "0xBEEF".to_string(),
        };
        let json = serde_json::to_string(&err).unwrap();
        assert!(json.contains("\"code\":\"UIPI_ACCESS_DENIED\""));
        assert!(json.contains("\"hwnd_hex\":\"0xBEEF\""));
    }
}
