//! Independent Crash Recovery Watchdog (`ued-watchdog`) — SRS FR-013 / UC-09 / NFR-03.
//!
//! Monitors the parent UED process via `WaitForSingleObject` (zero idle CPU).
//! When the parent exits or is forcibly killed (`taskkill /F`), immediately reads the Atomic JSON
//! crash snapshot, verifies `HWND + PID + process_creation_time + exe_path` to prevent HWND recycling,
//! uncloaks, removes `WS_EX_TOPMOST`, and restores all docked windows into Safe Bounds (<= 1.5s).

use std::env;
use std::path::PathBuf;

use universal_edge_drawer::core::layout::clamp_to_safe_bounds;
use universal_edge_drawer::core::ports::{DisplayPort, SnapshotStore, WindowManagerPort};
use universal_edge_drawer::core::types::{WindowHandle, WindowSnapshot};
use universal_edge_drawer::os::display::{enable_per_monitor_dpi_awareness, Win32DisplayAdapter};
use universal_edge_drawer::os::window_manager::Win32WindowManager;
use universal_edge_drawer::storage::snapshot::JsonSnapshotStore;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{
    OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE,
};

struct WatchdogArgs {
    parent_pid: u32,
    snapshot_path: PathBuf,
}

fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<WatchdogArgs, String> {
    let mut iter = args.into_iter().skip(1);
    let mut parent_pid: Option<u32> = None;
    let mut snapshot_path: Option<PathBuf> = None;

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--parent-pid" => {
                let raw = iter
                    .next()
                    .ok_or_else(|| "missing value for --parent-pid".to_string())?;
                parent_pid = Some(
                    raw.parse::<u32>()
                        .map_err(|_| format!("invalid --parent-pid: {raw}"))?,
                );
            }
            "--snapshot" => {
                let raw = iter
                    .next()
                    .ok_or_else(|| "missing value for --snapshot".to_string())?;
                snapshot_path = Some(PathBuf::from(raw));
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    Ok(WatchdogArgs {
        parent_pid: parent_pid.ok_or_else(|| "missing --parent-pid".to_string())?,
        snapshot_path: snapshot_path.ok_or_else(|| "missing --snapshot".to_string())?,
    })
}

/// Anti-HWND-recycling verification: requires PID, creation time (when recorded), and exe path to match.
fn snapshot_matches_live_process(
    snapshot: &WindowSnapshot,
    live_pid: u32,
    live_creation_time: u64,
    live_exe_path: &str,
) -> bool {
    if snapshot.pid != live_pid {
        return false;
    }
    if snapshot.process_creation_time != 0
        && live_creation_time != 0
        && snapshot.process_creation_time != live_creation_time
    {
        return false;
    }
    if !snapshot.exe_path.is_empty()
        && !live_exe_path.is_empty()
        && !snapshot.exe_path.eq_ignore_ascii_case(live_exe_path)
    {
        return false;
    }
    true
}

struct OwnedProcessHandle(HANDLE);

impl Drop for OwnedProcessHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is an owned valid handle obtained from `OpenProcess`.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

fn wait_for_parent_exit(parent_pid: u32) {
    // SAFETY: Opening parent process with `PROCESS_SYNCHRONIZE` solely to wait for termination;
    // wrapped in `OwnedProcessHandle` for guaranteed `CloseHandle` on drop.
    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, parent_pid) };
    if let Ok(h) = handle {
        let owned = OwnedProcessHandle(h);
        // SAFETY: `owned.0` is a valid synchronizable process handle; blocks until parent exits.
        unsafe {
            let _ = WaitForSingleObject(owned.0, INFINITE);
        }
    }
}

fn recover_all_snapshots(
    store: &dyn SnapshotStore,
    wm: &dyn WindowManagerPort,
    display: &dyn DisplayPort,
) -> usize {
    let snapshots = match store.list_snapshots() {
        Ok(list) => list,
        Err(err) => {
            eprintln!("[ued-watchdog] failed to read snapshot store: {err}");
            return 0;
        }
    };
    if snapshots.is_empty() {
        return 0;
    }

    let monitors = match display.list_monitors() {
        Ok(m) => m,
        Err(err) => {
            eprintln!("[ued-watchdog] failed to enumerate monitors: {err}");
            return 0;
        }
    };

    let mut restored = 0usize;
    for snap in snapshots {
        let hwnd = WindowHandle(snap.hwnd_raw);
        if !wm.is_window_valid(hwnd) {
            let _ = store.remove_snapshot(hwnd);
            continue;
        }

        match Win32WindowManager::query_process_identity(hwnd) {
            Ok((live_pid, live_creation, live_exe)) => {
                if !snapshot_matches_live_process(&snap, live_pid, live_creation, &live_exe) {
                    eprintln!(
                        "[ued-watchdog] skipping {} (HWND recycled: pid/creation/exe mismatch)",
                        snap.hwnd_hex
                    );
                    let _ = store.remove_snapshot(hwnd);
                    continue;
                }
            }
            Err(err) => {
                eprintln!(
                    "[ued-watchdog] cannot verify process identity for {}: {err}",
                    snap.hwnd_hex
                );
                continue;
            }
        }

        let Some(safe_rect) = clamp_to_safe_bounds(snap.orig_rect(), &monitors) else {
            continue;
        };

        let _ = wm.set_window_cloaked(hwnd, false);
        if let Err(err) = wm.restore_window_placement(hwnd, safe_rect, snap.was_maximized) {
            eprintln!("[ued-watchdog] failed to restore {}: {err}", snap.hwnd_hex);
        } else {
            restored += 1;
            let _ = store.remove_snapshot(hwnd);
        }
    }

    restored
}

fn main() {
    enable_per_monitor_dpi_awareness();

    let args = match parse_args(env::args()) {
        Ok(a) => a,
        Err(msg) => {
            eprintln!("Usage: ued-watchdog --parent-pid <PID> --snapshot <PATH>\nError: {msg}");
            std::process::exit(2);
        }
    };

    wait_for_parent_exit(args.parent_pid);

    let store = JsonSnapshotStore::new(&args.snapshot_path);
    let wm = Win32WindowManager::new();
    let display = Win32DisplayAdapter::new();
    let count = recover_all_snapshots(&store, &wm, &display);
    if count > 0 {
        eprintln!("[ued-watchdog] restored {count} docked window(s) after parent exit.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snap() -> WindowSnapshot {
        WindowSnapshot {
            hwnd_hex: "0x100".to_string(),
            hwnd_raw: 0x100,
            pid: 4242,
            process_creation_time: 133_500_000_000,
            exe_path: "C:\\Program Files\\Chrome\\chrome.exe".to_string(),
            orig_x: 100,
            orig_y: 100,
            orig_w: 1000,
            orig_h: 700,
            was_maximized: false,
            saved_at: "2026-12-21T07:00:00Z".to_string(),
        }
    }

    #[test]
    fn parse_args_accepts_valid_flags_and_rejects_missing() {
        let parsed = parse_args(vec![
            "ued-watchdog".into(),
            "--parent-pid".into(),
            "12345".into(),
            "--snapshot".into(),
            "C:\\temp\\snap.json".into(),
        ])
        .unwrap();
        assert_eq!(parsed.parent_pid, 12345);
        assert_eq!(parsed.snapshot_path, PathBuf::from("C:\\temp\\snap.json"));

        assert!(parse_args(vec!["ued-watchdog".into()]).is_err());
    }

    #[test]
    fn anti_hwnd_recycling_rejects_mismatched_pid_creation_time_or_exe() {
        let snap = sample_snap();
        assert!(snapshot_matches_live_process(
            &snap,
            4242,
            133_500_000_000,
            "c:\\program files\\chrome\\chrome.exe"
        ));
        assert!(!snapshot_matches_live_process(
            &snap,
            9999,
            133_500_000_000,
            "C:\\Program Files\\Chrome\\chrome.exe"
        ));
        assert!(!snapshot_matches_live_process(
            &snap,
            4242,
            133_999_999_999,
            "C:\\Program Files\\Chrome\\chrome.exe"
        ));
        assert!(!snapshot_matches_live_process(
            &snap,
            4242,
            133_500_000_000,
            "C:\\Windows\\notepad.exe"
        ));
    }
}
