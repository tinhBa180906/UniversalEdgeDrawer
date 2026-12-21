use super::error::AppError;
use super::types::{MonitorInfo, Rect, WindowHandle, WindowInfo, WindowSnapshot};

/// Layer 4 abstraction for Win32/DWM window manipulation.
pub trait WindowManagerPort {
    fn get_foreground_window(&self) -> Option<WindowHandle>;
    fn get_window_info(&self, hwnd: WindowHandle) -> Result<WindowInfo, AppError>;
    fn is_window_valid(&self, hwnd: WindowHandle) -> bool;
    fn set_window_rect(
        &self,
        hwnd: WindowHandle,
        rect: Rect,
        topmost: bool,
        activate: bool,
    ) -> Result<(), AppError>;
    fn set_window_cloaked(&self, hwnd: WindowHandle, cloaked: bool) -> Result<(), AppError>;
    fn restore_window_placement(
        &self,
        hwnd: WindowHandle,
        rect: Rect,
        was_maximized: bool,
    ) -> Result<(), AppError>;
    fn set_foreground_window(&self, hwnd: WindowHandle) -> Result<(), AppError>;
    fn wait_vsync(&self);
}

/// Layer 4 abstraction for multi-monitor & Per-Monitor DPI metrics.
pub trait DisplayPort {
    fn list_monitors(&self) -> Result<Vec<MonitorInfo>, AppError>;
    fn monitor_for_window(&self, hwnd: WindowHandle) -> Result<MonitorInfo, AppError>;
    fn primary_monitor(&self) -> Result<MonitorInfo, AppError>;
}

/// Layer 5 abstraction for crash-recovery snapshot persistence (Atomic JSON / SQLite).
pub trait SnapshotStore {
    fn save_snapshot(&self, snapshot: &WindowSnapshot) -> Result<(), AppError>;
    fn remove_snapshot(&self, hwnd: WindowHandle) -> Result<(), AppError>;
    fn get_snapshot(&self, hwnd: WindowHandle) -> Result<Option<WindowSnapshot>, AppError>;
    fn list_snapshots(&self) -> Result<Vec<WindowSnapshot>, AppError>;
}

/// Layer 4 abstraction for Fullscreen/Game Auto-Pause & Exclusion list checks (FR-012).
pub trait FullscreenGuardPort {
    fn is_fullscreen_or_busy(&self) -> bool;
    fn is_process_excluded(&self, exe_name: &str) -> bool;
}
