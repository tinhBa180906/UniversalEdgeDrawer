use std::mem::size_of;

use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HDC, HMONITOR,
    MONITORINFOEXW, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

use crate::core::error::AppError;
use crate::core::layout::BASELINE_DPI;
use crate::core::ports::DisplayPort;
use crate::core::types::{MonitorInfo, Rect, WindowHandle};

/// Enables `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2` for the current process (SRS Section 6.2).
/// Safe to call once at startup; ignores failure if already declared via manifest.
pub fn enable_per_monitor_dpi_awareness() {
    // SAFETY: `SetProcessDpiAwarenessContext` takes a constant pseudo-handle and has no memory preconditions.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

/// Win32 implementation of [`DisplayPort`] using `EnumDisplayMonitors`, `GetMonitorInfoW`, and `GetDpiForMonitor`.
#[derive(Debug, Default, Clone, Copy)]
pub struct Win32DisplayAdapter;

impl Win32DisplayAdapter {
    pub fn new() -> Self {
        Self
    }

    fn query_hmonitor(hmonitor: HMONITOR) -> Result<MonitorInfo, AppError> {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;

        // SAFETY: `info` is stack-allocated with `cbSize` properly initialized to `size_of::<MONITORINFOEXW>()`.
        let ok = unsafe { GetMonitorInfoW(hmonitor, (&raw mut info.monitorInfo)).as_bool() };
        if !ok {
            return Err(AppError::OsError {
                message: "GetMonitorInfoW failed".to_string(),
            });
        }

        let mut dpi_x = BASELINE_DPI;
        let mut dpi_y = BASELINE_DPI;
        // SAFETY: `hmonitor` is a valid monitor handle and `dpi_x`/`dpi_y` are valid writable out-pointers.
        unsafe {
            if GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &raw mut dpi_x, &raw mut dpi_y)
                .is_err()
            {
                dpi_x = BASELINE_DPI;
                dpi_y = BASELINE_DPI;
            }
        }

        let device_len = info
            .szDevice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(info.szDevice.len());
        let id = String::from_utf16_lossy(&info.szDevice[..device_len]);

        let bounds = rect_from_win32(info.monitorInfo.rcMonitor);
        let work_area = rect_from_win32(info.monitorInfo.rcWork);
        let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;

        Ok(MonitorInfo {
            id,
            bounds,
            work_area,
            dpi_x,
            dpi_y,
            is_primary,
        })
    }
}

impl DisplayPort for Win32DisplayAdapter {
    fn list_monitors(&self) -> Result<Vec<MonitorInfo>, AppError> {
        let mut handles: Vec<HMONITOR> = Vec::new();
        let lparam = LPARAM((&raw mut handles) as isize);

        // SAFETY: `enum_monitor_proc` casts `lparam` back to `&mut Vec<HMONITOR>` which lives
        // for the entire synchronous duration of `EnumDisplayMonitors`.
        let ok = unsafe {
            EnumDisplayMonitors(HDC::default(), None, Some(enum_monitor_proc), lparam).as_bool()
        };
        if !ok {
            return Err(AppError::OsError {
                message: "EnumDisplayMonitors failed".to_string(),
            });
        }

        let mut monitors = Vec::with_capacity(handles.len());
        for hm in handles {
            if let Ok(info) = Self::query_hmonitor(hm) {
                monitors.push(info);
            }
        }
        if monitors.is_empty() {
            return Err(AppError::MonitorNotFound);
        }
        Ok(monitors)
    }

    fn monitor_for_window(&self, hwnd: WindowHandle) -> Result<MonitorInfo, AppError> {
        let native_hwnd = HWND(hwnd.0 as *mut std::ffi::c_void);
        // SAFETY: `MonitorFromWindow` safely handles any HWND and falls back to nearest monitor.
        let hmonitor = unsafe { MonitorFromWindow(native_hwnd, MONITOR_DEFAULTTONEAREST) };
        if hmonitor.is_invalid() {
            return Err(AppError::MonitorNotFound);
        }
        Self::query_hmonitor(hmonitor)
    }

    fn primary_monitor(&self) -> Result<MonitorInfo, AppError> {
        // SAFETY: `MonitorFromPoint` with `MONITOR_DEFAULTTOPRIMARY` always returns the primary monitor if present.
        let hmonitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        if hmonitor.is_invalid() {
            return Err(AppError::MonitorNotFound);
        }
        Self::query_hmonitor(hmonitor)
    }
}

unsafe extern "system" fn enum_monitor_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _lprect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    // SAFETY: `lparam` was created from `&mut Vec<HMONITOR>` in `list_monitors` and remains valid during enumeration.
    let list = unsafe { &mut *(lparam.0 as *mut Vec<HMONITOR>) };
    list.push(hmonitor);
    BOOL(1)
}

pub(crate) const fn rect_from_win32(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}
