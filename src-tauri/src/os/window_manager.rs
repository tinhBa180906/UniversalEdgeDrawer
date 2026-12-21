use std::ffi::c_void;
use std::mem::size_of;
use std::path::Path;

use windows::core::PWSTR;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, BOOL, ERROR_ACCESS_DENIED, FILETIME, HANDLE, HWND, LPARAM, RECT,
    WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmFlush, DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_CLOAK,
    DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BeginDeferWindowPos, DeferWindowPos, EndDeferWindowPos, GetClassNameW, GetForegroundWindow,
    GetWindowRect, GetWindowThreadProcessId, IsWindow, IsZoomed, SendMessageTimeoutW,
    SetForegroundWindow, SetWindowPos, ShowWindow, HWND_NOTOPMOST, HWND_TOPMOST, MINMAXINFO,
    SET_WINDOW_POS_FLAGS, SMTO_ABORTIFHUNG, SWP_NOACTIVATE, SW_MAXIMIZE, SW_RESTORE,
    WM_GETMINMAXINFO,
};

use crate::core::error::AppError;
use crate::core::ports::{FullscreenGuardPort, WindowManagerPort};
use crate::core::types::{Rect, WindowHandle, WindowInfo};

use super::display::rect_from_win32;

/// RAII guard for Win32 `HANDLE` ensuring `CloseHandle` is always called on drop.
struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is an owned valid Win32 handle obtained from `OpenProcess`.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Win32/DWM implementation of [`WindowManagerPort`].
#[derive(Debug, Default, Clone, Copy)]
pub struct Win32WindowManager;

impl Win32WindowManager {
    pub fn new() -> Self {
        Self
    }

    fn to_native_hwnd(hwnd: WindowHandle) -> HWND {
        HWND(hwnd.0 as *mut c_void)
    }

    fn map_win32_error(hwnd: WindowHandle, context: &str, err: windows::core::Error) -> AppError {
        // SAFETY: `GetLastError` reads thread-local Win32 error state.
        let last_err = unsafe { GetLastError() };
        if last_err == ERROR_ACCESS_DENIED || err.code() == ERROR_ACCESS_DENIED.to_hresult() {
            return AppError::UipiAccessDenied {
                hwnd_hex: hwnd.to_hex(),
            };
        }
        AppError::OsError {
            message: format!("{context}: {err}"),
        }
    }

    /// Queries `(pid, process_creation_time, exe_path)` for a window's owning process.
    pub fn query_process_identity(hwnd: WindowHandle) -> Result<(u32, u64, String), AppError> {
        let native = Self::to_native_hwnd(hwnd);
        let mut pid: u32 = 0;
        // SAFETY: `pid` is a valid writable `u32` pointer and `GetWindowThreadProcessId` validates `native`.
        unsafe {
            let _ = GetWindowThreadProcessId(native, Some(&raw mut pid));
        }
        if pid == 0 {
            return Err(AppError::InvalidWindow {
                reason: format!("unable to resolve PID for {}", hwnd.to_hex()),
            });
        }

        // SAFETY: Opening process with `PROCESS_QUERY_LIMITED_INFORMATION` for read-only metadata;
        // immediately wrapped in `OwnedHandle` for RAII cleanup.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
            .map_err(|e| Self::map_win32_error(hwnd, "OpenProcess", e))?;
        let owned = OwnedHandle(handle);

        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        // SAFETY: `buf` is writable for `len` UTF-16 code units and `owned.0` is a valid process handle.
        let exe_path = unsafe {
            if QueryFullProcessImageNameW(
                owned.0,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &raw mut len,
            )
            .is_ok()
            {
                String::from_utf16_lossy(&buf[..len as usize])
            } else {
                String::new()
            }
        };

        let mut creation = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        // SAFETY: All four `FILETIME` pointers are valid writable stack variables and `owned.0` is valid.
        let creation_time = unsafe {
            if GetProcessTimes(
                owned.0,
                &raw mut creation,
                &raw mut exit,
                &raw mut kernel,
                &raw mut user,
            )
            .is_ok()
            {
                (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime)
            } else {
                0
            }
        };

        Ok((pid, creation_time, exe_path))
    }

    fn query_min_track_width(native: HWND) -> i32 {
        let mut mmi = MINMAXINFO::default();
        let mut result: usize = 0;
        // SAFETY: `mmi` is valid for the duration of the synchronous `SendMessageTimeoutW` call
        // with a 50ms abort-if-hung timeout so unresponsive foreign windows cannot stall UED.
        let sent = unsafe {
            SendMessageTimeoutW(
                native,
                WM_GETMINMAXINFO,
                WPARAM(0),
                LPARAM((&raw mut mmi) as isize),
                SMTO_ABORTIFHUNG,
                50,
                Some(&raw mut result),
            )
        };
        if sent.0 != 0 && mmi.ptMinTrackSize.x > 0 {
            mmi.ptMinTrackSize.x
        } else {
            0
        }
    }
}

impl WindowManagerPort for Win32WindowManager {
    fn get_foreground_window(&self) -> Option<WindowHandle> {
        // SAFETY: `GetForegroundWindow` has no preconditions and returns NULL if none.
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.0.is_null() {
            None
        } else {
            Some(WindowHandle(hwnd.0 as isize))
        }
    }

    fn get_window_info(&self, hwnd: WindowHandle) -> Result<WindowInfo, AppError> {
        if !self.is_window_valid(hwnd) {
            return Err(AppError::InvalidWindow {
                reason: format!("window {} is not valid", hwnd.to_hex()),
            });
        }

        let native = Self::to_native_hwnd(hwnd);
        let mut raw_rect = RECT::default();
        // SAFETY: `raw_rect` is a valid writable `RECT` pointer.
        unsafe { GetWindowRect(native, &raw mut raw_rect) }
            .map_err(|e| Self::map_win32_error(hwnd, "GetWindowRect", e))?;
        let window_rect = rect_from_win32(raw_rect);

        let mut ext_rect = raw_rect;
        // SAFETY: `DWMWA_EXTENDED_FRAME_BOUNDS` expects a writable `RECT` buffer of exact `size_of::<RECT>()`.
        let extended_frame_bounds = unsafe {
            if DwmGetWindowAttribute(
                native,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&raw mut ext_rect).cast::<c_void>(),
                size_of::<RECT>() as u32,
            )
            .is_ok()
            {
                rect_from_win32(ext_rect)
            } else {
                window_rect
            }
        };

        let mut class_buf = [0u16; 256];
        // SAFETY: `class_buf` is a writable UTF-16 buffer of length 256.
        let class_len = unsafe { GetClassNameW(native, &mut class_buf) };
        let window_class = if class_len > 0 {
            String::from_utf16_lossy(&class_buf[..class_len as usize])
        } else {
            String::new()
        };

        // SAFETY: `IsZoomed` safely queries maximized state for a valid HWND.
        let was_maximized = unsafe { IsZoomed(native).as_bool() };
        let (pid, process_creation_time, exe_path) = Self::query_process_identity(hwnd)?;
        let exe_name = Path::new(&exe_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        let min_track_width = Self::query_min_track_width(native);

        Ok(WindowInfo {
            hwnd,
            pid,
            process_creation_time,
            exe_path,
            exe_name,
            window_class,
            window_rect,
            extended_frame_bounds,
            min_track_width,
            was_maximized,
        })
    }

    fn is_window_valid(&self, hwnd: WindowHandle) -> bool {
        if hwnd.is_null() {
            return false;
        }
        let native = Self::to_native_hwnd(hwnd);
        // SAFETY: `IsWindow` is explicitly designed to validate arbitrary HWND values.
        unsafe { IsWindow(native).as_bool() }
    }

    fn set_window_rect(
        &self,
        hwnd: WindowHandle,
        rect: Rect,
        topmost: bool,
        activate: bool,
    ) -> Result<(), AppError> {
        let native = Self::to_native_hwnd(hwnd);
        let z_order = if topmost {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        let flags = if activate {
            SET_WINDOW_POS_FLAGS(0)
        } else {
            SWP_NOACTIVATE
        };

        // Use `BeginDeferWindowPos`/`DeferWindowPos`/`EndDeferWindowPos` per SRS Section 6.1 & 9.1.
        // SAFETY: `hdwp` returned by `BeginDeferWindowPos` is consumed by `DeferWindowPos` and committed by `EndDeferWindowPos`.
        unsafe {
            let hdwp = BeginDeferWindowPos(1)
                .map_err(|e| Self::map_win32_error(hwnd, "BeginDeferWindowPos", e))?;
            let hdwp = DeferWindowPos(
                hdwp,
                native,
                z_order,
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                flags,
            )
            .map_err(|e| Self::map_win32_error(hwnd, "DeferWindowPos", e))?;
            EndDeferWindowPos(hdwp)
                .map_err(|e| Self::map_win32_error(hwnd, "EndDeferWindowPos", e))?;
        }
        Ok(())
    }

    fn set_window_cloaked(&self, hwnd: WindowHandle, cloaked: bool) -> Result<(), AppError> {
        let native = Self::to_native_hwnd(hwnd);
        let value = BOOL::from(cloaked);
        // SAFETY: `DWMWA_CLOAK` expects a `BOOL` (4-byte integer) of exact `size_of::<BOOL>()`.
        unsafe {
            DwmSetWindowAttribute(
                native,
                DWMWA_CLOAK,
                (&raw const value).cast::<c_void>(),
                size_of::<BOOL>() as u32,
            )
            .map_err(|e| Self::map_win32_error(hwnd, "DwmSetWindowAttribute(DWMWA_CLOAK)", e))
        }
    }

    fn restore_window_placement(
        &self,
        hwnd: WindowHandle,
        rect: Rect,
        was_maximized: bool,
    ) -> Result<(), AppError> {
        let native = Self::to_native_hwnd(hwnd);
        // SAFETY: Restoring window to normal state before applying exact saved bounds, then re-maximizing if needed.
        unsafe {
            if !was_maximized && IsZoomed(native).as_bool() {
                let _ = ShowWindow(native, SW_RESTORE);
            }
            SetWindowPos(
                native,
                HWND_NOTOPMOST,
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                SWP_NOACTIVATE,
            )
            .map_err(|e| Self::map_win32_error(hwnd, "SetWindowPos(restore)", e))?;
            if was_maximized {
                let _ = ShowWindow(native, SW_MAXIMIZE);
            }
        }
        Ok(())
    }

    fn set_foreground_window(&self, hwnd: WindowHandle) -> Result<(), AppError> {
        let native = Self::to_native_hwnd(hwnd);
        // SAFETY: `SetForegroundWindow` safely attempts to restore focus to `native`.
        let ok = unsafe { SetForegroundWindow(native).as_bool() };
        if ok {
            Ok(())
        } else {
            Err(AppError::OsError {
                message: format!("SetForegroundWindow rejected for {}", hwnd.to_hex()),
            })
        }
    }

    fn wait_vsync(&self) {
        // SAFETY: `DwmFlush` synchronizes with the DWM compositor VSync (60Hz/120Hz/144Hz).
        unsafe {
            let _ = DwmFlush();
        }
    }
}

/// Win32 implementation of [`FullscreenGuardPort`] using `SHQueryUserNotificationState` (SRS FR-012).
#[derive(Debug, Default, Clone)]
pub struct Win32FullscreenGuard {
    excluded_exes: Vec<String>,
}

impl Win32FullscreenGuard {
    pub fn new(excluded_exes: Vec<String>) -> Self {
        Self { excluded_exes }
    }
}

impl FullscreenGuardPort for Win32FullscreenGuard {
    fn is_fullscreen_or_busy(&self) -> bool {
        // SAFETY: `SHQueryUserNotificationState` has no memory preconditions and returns a status enum.
        let state = unsafe { SHQueryUserNotificationState() };
        match state {
            Ok(s) => matches!(
                s,
                QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_BUSY | QUNS_PRESENTATION_MODE
            ),
            Err(_) => false,
        }
    }

    fn is_process_excluded(&self, exe_name: &str) -> bool {
        self.excluded_exes
            .iter()
            .any(|e| e.eq_ignore_ascii_case(exe_name))
    }
}
