use serde::{Deserialize, Serialize};

use super::{DEFAULT_WIDTH_PERCENT, MAX_WIDTH_PERCENT, MIN_WIDTH_PERCENT};
use super::error::AppError;

/// Opaque OS window handle (`HWND` as `isize`) kept free of Win32 FFI types in Layer 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WindowHandle(pub isize);

impl WindowHandle {
    pub fn to_hex(self) -> String {
        format!("0x{:X}", self.0 as usize)
    }

    pub fn from_hex(hex: &str) -> Result<Self, AppError> {
        let trimmed = hex
            .trim()
            .strip_prefix("0x")
            .or_else(|| hex.trim().strip_prefix("0X"))
            .unwrap_or(hex.trim());
        let parsed = usize::from_str_radix(trimmed, 16).map_err(|_| AppError::InvalidWindow {
            reason: format!("invalid hwnd hex: {hex}"),
        })?;
        Ok(Self(parsed as isize))
    }

    pub fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Screen-space rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn right(self) -> i32 {
        self.x + self.width
    }

    pub const fn bottom(self) -> i32 {
        self.y + self.height
    }

    pub const fn contains_point(self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }
}

/// Screen edge where a drawer is docked (SRS MVP: Left and Right only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EdgeSide {
    Left,
    Right,
}

/// How the user triggered the drawer open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TriggerMode {
    Peek,
    Toggle,
}

/// Sub-state while the drawer is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OpenMode {
    Peek,
    Toggle,
    Pinned,
}

/// Strict 5-state Drawer State Machine per SRS Section 6.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DrawerState {
    Idle,
    Validating,
    AnimatingOpen,
    Open(OpenMode),
    AnimatingClose,
}

/// Display monitor metrics in physical pixels (Per-Monitor DPI Aware v2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub id: String,
    pub bounds: Rect,
    pub work_area: Rect,
    pub dpi_x: u32,
    pub dpi_y: u32,
    pub is_primary: bool,
}

/// Metadata queried from an OS window before docking or animating.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    pub hwnd: WindowHandle,
    pub pid: u32,
    pub process_creation_time: u64,
    pub exe_path: String,
    pub exe_name: String,
    pub window_class: String,
    pub window_rect: Rect,
    pub extended_frame_bounds: Rect,
    pub min_track_width: i32,
    pub was_maximized: bool,
}

/// Crash-recovery snapshot persisted before moving any window (Save-Before-Move Invariant).
/// Includes `pid` and `process_creation_time` to prevent HWND recycling mistakes in Watchdog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowSnapshot {
    pub hwnd_hex: String,
    pub hwnd_raw: isize,
    pub pid: u32,
    pub process_creation_time: u64,
    pub exe_path: String,
    pub orig_x: i32,
    pub orig_y: i32,
    pub orig_w: i32,
    pub orig_h: i32,
    pub was_maximized: bool,
    pub saved_at: String,
}

impl WindowSnapshot {
    pub fn from_window_info(info: &WindowInfo, saved_at: String) -> Self {
        Self {
            hwnd_hex: info.hwnd.to_hex(),
            hwnd_raw: info.hwnd.0,
            pid: info.pid,
            process_creation_time: info.process_creation_time,
            exe_path: info.exe_path.clone(),
            orig_x: info.window_rect.x,
            orig_y: info.window_rect.y,
            orig_w: info.window_rect.width,
            orig_h: info.window_rect.height,
            was_maximized: info.was_maximized,
            saved_at,
        }
    }

    pub const fn orig_rect(&self) -> Rect {
        Rect::new(self.orig_x, self.orig_y, self.orig_w, self.orig_h)
    }
}

/// Configuration for a docked application slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockedAppConfig {
    pub hwnd: WindowHandle,
    pub edge_side: EdgeSide,
    pub width_percent: u8,
}

impl DockedAppConfig {
    pub fn new(hwnd: WindowHandle, edge_side: EdgeSide, width_percent: u8) -> Result<Self, AppError> {
        validate_width_percent(width_percent)?;
        if hwnd.is_null() {
            return Err(AppError::InvalidWindow {
                reason: "null window handle".to_string(),
            });
        }
        Ok(Self {
            hwnd,
            edge_side,
            width_percent,
        })
    }

    pub fn with_default_width(hwnd: WindowHandle, edge_side: EdgeSide) -> Result<Self, AppError> {
        Self::new(hwnd, edge_side, DEFAULT_WIDTH_PERCENT)
    }
}

/// Validates drawer width percentage against SRS bounds (30..=85).
pub fn validate_width_percent(width_percent: u8) -> Result<u8, AppError> {
    if (MIN_WIDTH_PERCENT..=MAX_WIDTH_PERCENT).contains(&width_percent) {
        Ok(width_percent)
    } else {
        Err(AppError::InvalidWidthPercent {
            value: width_percent,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn width_percent_validation_enforces_srs_bounds() {
        assert!(validate_width_percent(29).is_err());
        assert_eq!(validate_width_percent(30).unwrap(), 30);
        assert_eq!(validate_width_percent(60).unwrap(), 60);
        assert_eq!(validate_width_percent(85).unwrap(), 85);
        assert!(validate_width_percent(86).is_err());
    }

    #[test]
    fn hwnd_hex_round_trip() {
        let handle = WindowHandle(0x001A_2B3C);
        let hex = handle.to_hex();
        assert_eq!(hex, "0x1A2B3C");
        assert_eq!(WindowHandle::from_hex(&hex).unwrap(), handle);
    }

    #[test]
    fn snapshot_serializes_as_camel_case_json() {
        let snapshot = WindowSnapshot {
            hwnd_hex: "0x1234".to_string(),
            hwnd_raw: 0x1234,
            pid: 4242,
            process_creation_time: 133_500_000_000,
            exe_path: "C:\\Program Files\\App\\app.exe".to_string(),
            orig_x: 100,
            orig_y: 50,
            orig_w: 1200,
            orig_h: 800,
            was_maximized: false,
            saved_at: "2026-12-21T07:00:00Z".to_string(),
        };

        let json = serde_json::to_string(&snapshot).unwrap();
        assert!(json.contains("\"hwndHex\""));
        assert!(json.contains("\"processCreationTime\""));
        assert!(json.contains("\"origX\""));
        assert!(json.contains("\"wasMaximized\""));

        let decoded: WindowSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, snapshot);
    }

    #[test]
    fn edge_side_serializes_as_screaming_snake_case() {
        assert_eq!(serde_json::to_string(&EdgeSide::Left).unwrap(), "\"LEFT\"");
        assert_eq!(serde_json::to_string(&EdgeSide::Right).unwrap(), "\"RIGHT\"");
    }

    #[test]
    fn docked_app_config_rejects_null_hwnd() {
        let err = DockedAppConfig::with_default_width(WindowHandle(0), EdgeSide::Right);
        assert!(matches!(err, Err(AppError::InvalidWindow { .. })));
    }
}
