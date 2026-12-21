//! Phase 1 Core Engine PoC Runner (`ued-poc`) — SRS Section 10.
//!
//! Wires together:
//! - Layer 3: `DrawerStateMachine` (Left & Right edges, Ease-Out Cubic 140ms/120ms)
//! - Layer 4: `Win32DisplayAdapter`, `Win32WindowManager`, `Win32FullscreenGuard`, `PeekHookManager`
//! - Layer 5: `JsonSnapshotStore` + spawned `ued-watchdog` child process

use std::env;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use universal_edge_drawer::core::ports::WindowManagerPort;
use universal_edge_drawer::core::state_machine::{CloseReason, DrawerStateMachine};
use universal_edge_drawer::core::types::{DrawerState, EdgeSide, TriggerMode};
use universal_edge_drawer::core::DEFAULT_WIDTH_PERCENT;
use universal_edge_drawer::os::display::{enable_per_monitor_dpi_awareness, Win32DisplayAdapter};
use universal_edge_drawer::os::hooks::{HookEvent, HotkeyMatcher, PeekHookManager};
use universal_edge_drawer::os::window_manager::{Win32FullscreenGuard, Win32WindowManager};
use universal_edge_drawer::storage::snapshot::JsonSnapshotStore;

fn run_open_animation(sm: &mut DrawerStateMachine, wm: &Win32WindowManager) {
    let start = Instant::now();
    while sm.state() == DrawerState::AnimatingOpen {
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        match sm.step_open_animation(elapsed, wm) {
            Ok(true) => break,
            Ok(false) => wm.wait_vsync(),
            Err(err) => {
                eprintln!("[ued-poc] open animation error: {err}");
                break;
            }
        }
    }
}

fn run_close_animation(sm: &mut DrawerStateMachine, wm: &Win32WindowManager) {
    let start = Instant::now();
    while sm.state() == DrawerState::AnimatingClose {
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        match sm.step_close_animation(elapsed, wm) {
            Ok(true) => break,
            Ok(false) => wm.wait_vsync(),
            Err(err) => {
                eprintln!("[ued-poc] close animation error: {err}");
                break;
            }
        }
    }
}

fn spawn_watchdog(snapshot_path: &PathBuf) {
    let Ok(current_exe) = env::current_exe() else {
        return;
    };
    let Some(dir) = current_exe.parent() else {
        return;
    };
    let watchdog_exe = dir.join("ued-watchdog.exe");
    if !watchdog_exe.exists() {
        eprintln!(
            "[ued-poc] watchdog binary not found at {} (build with `cargo build --bins`)",
            watchdog_exe.display()
        );
        return;
    }

    let pid = std::process::id().to_string();
    match Command::new(&watchdog_exe)
        .arg("--parent-pid")
        .arg(&pid)
        .arg("--snapshot")
        .arg(snapshot_path)
        .spawn()
    {
        Ok(_) => println!("[ued-poc] spawned ued-watchdog for PID {pid}"),
        Err(err) => eprintln!("[ued-poc] failed to spawn ued-watchdog: {err}"),
    }
}

fn current_timestamp_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("unix:{secs}")
}

fn main() {
    enable_per_monitor_dpi_awareness();

    let snapshot_path = env::temp_dir().join("ued_poc_crash_snapshot.json");
    let store = JsonSnapshotStore::new(&snapshot_path);
    let wm = Win32WindowManager::new();
    let display = Win32DisplayAdapter::new();
    let guard = Win32FullscreenGuard::default();

    spawn_watchdog(&snapshot_path);

    let (_hook_guard, rx) = match PeekHookManager::start(HotkeyMatcher::default()) {
        Ok(pair) => pair,
        Err(err) => {
            eprintln!("[ued-poc] failed to start global keyboard hook: {err}");
            std::process::exit(1);
        }
    };

    let mut right_drawer = DrawerStateMachine::new(EdgeSide::Right);
    let mut left_drawer = DrawerStateMachine::new(EdgeSide::Left);
    let mut last_docked_edge = EdgeSide::Right;

    println!("=== Universal Edge Drawer — Phase 1 Core Engine PoC ===");
    println!("  Win + Alt + Right : Dock / Undock active window on RIGHT edge");
    println!("  Win + Alt + Left  : Dock / Undock active window on LEFT edge");
    println!("  Hold Alt + Space  : Peek Hold (release to retract & restore focus)");
    println!("  Press P while Peek: Pin drawer open (Esc to close)");
    println!("  Ctrl+C / taskkill : Watchdog auto-restores all docked windows");

    for event in rx {
        match event {
            HookEvent::DockToggleActive(edge) => {
                let sm = match edge {
                    EdgeSide::Left => &mut left_drawer,
                    EdgeSide::Right => &mut right_drawer,
                };
                if let Some(slot) = sm.active_slot().cloned() {
                    match sm.undock_window(slot.hwnd, &wm, &display, &store) {
                        Ok(()) => println!("[ued-poc] undocked {} from {edge:?}", slot.hwnd.to_hex()),
                        Err(err) => eprintln!("[ued-poc] undock error: {err}"),
                    }
                } else if let Some(fg) = wm.get_foreground_window() {
                    match sm.dock_window(
                        fg,
                        DEFAULT_WIDTH_PERCENT,
                        current_timestamp_utc(),
                        &wm,
                        &display,
                        &store,
                    ) {
                        Ok(slot) => {
                            last_docked_edge = edge;
                            println!("[ued-poc] docked {} to {edge:?}", slot.hwnd.to_hex());
                        }
                        Err(err) => eprintln!("[ued-poc] dock error: {err}"),
                    }
                }
            }
            HookEvent::PeekPressed => {
                let sm = match last_docked_edge {
                    EdgeSide::Left => &mut left_drawer,
                    EdgeSide::Right => &mut right_drawer,
                };
                match sm.trigger_open(TriggerMode::Peek, &wm, &display, &guard, &store) {
                    Ok(true) => run_open_animation(sm, &wm),
                    Ok(false) => {}
                    Err(err) => eprintln!("[ued-poc] peek open error: {err}"),
                }
            }
            HookEvent::PeekReleased => {
                for sm in [&mut right_drawer, &mut left_drawer] {
                    if let Ok(true) = sm.trigger_close(CloseReason::PeekKeyReleased, &wm) {
                        run_close_animation(sm, &wm);
                    }
                }
            }
            HookEvent::PinRequested => {
                for sm in [&mut right_drawer, &mut left_drawer] {
                    if sm.pin() {
                        println!("[ued-poc] pinned {:?} drawer", sm.edge());
                    }
                }
            }
            HookEvent::EscapePressed => {
                for sm in [&mut right_drawer, &mut left_drawer] {
                    if let Ok(true) = sm.trigger_close(CloseReason::ExplicitClose, &wm) {
                        run_close_animation(sm, &wm);
                    }
                }
            }
        }
    }
}
