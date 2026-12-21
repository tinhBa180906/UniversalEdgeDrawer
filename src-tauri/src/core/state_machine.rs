use super::animator::SlideAnimation;
use super::error::AppError;
use super::layout::{
    clamp_to_safe_bounds, compute_drawer_geometry, DrawerGeometry, ShadowInsets,
};
use super::ports::{DisplayPort, FullscreenGuardPort, SnapshotStore, WindowManagerPort};
use super::types::{
    validate_width_percent, DrawerState, EdgeSide, OpenMode, TriggerMode, WindowHandle,
    WindowSnapshot,
};
use super::MAX_APPS_PER_EDGE;

/// In-memory record of a docked window for zero-I/O critical-path triggers (<16ms NFR-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockedSlot {
    pub hwnd: WindowHandle,
    pub width_percent: u8,
    pub min_track_width: i32,
    pub shadow_insets: ShadowInsets,
    pub geometry: DrawerGeometry,
    pub snapshot: WindowSnapshot,
}

/// Reason a close request was initiated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    PeekKeyReleased,
    FocusLostOrEscape,
    ExplicitClose,
}

/// Pure Rust 5-state Drawer State Machine (SRS Section 6.1).
///
/// Enforces:
/// - Save-Before-Move invariant on Dock
/// - Focus Preservation on Peek Hold / Close
/// - Fullscreen & Exclusion Auto-Pause (FR-012)
/// - No overlapping animations on the same edge
/// - Safe Bounds recovery on Undock and `WM_DISPLAYCHANGE` (FR-004)
#[derive(Debug)]
pub struct DrawerStateMachine {
    edge: EdgeSide,
    state: DrawerState,
    slots: Vec<DockedSlot>,
    active_slot_index: usize,
    previous_focus_hwnd: Option<WindowHandle>,
    pending_open_mode: Option<OpenMode>,
    active_animation: Option<SlideAnimation>,
}

impl DrawerStateMachine {
    pub fn new(edge: EdgeSide) -> Self {
        Self {
            edge,
            state: DrawerState::Idle,
            slots: Vec::new(),
            active_slot_index: 0,
            previous_focus_hwnd: None,
            pending_open_mode: None,
            active_animation: None,
        }
    }

    pub fn edge(&self) -> EdgeSide {
        self.edge
    }

    pub fn state(&self) -> DrawerState {
        self.state
    }

    pub fn slots(&self) -> &[DockedSlot] {
        &self.slots
    }

    pub fn active_slot(&self) -> Option<&DockedSlot> {
        self.slots.get(self.active_slot_index)
    }

    pub fn previous_focus_hwnd(&self) -> Option<WindowHandle> {
        self.previous_focus_hwnd
    }

    pub fn active_animation(&self) -> Option<SlideAnimation> {
        self.active_animation
    }

    /// Docks `hwnd` into this edge drawer (SRS UC-01 / FR-001).
    ///
    /// Strictly enforces **Save-Before-Move**: persists `WindowSnapshot` to `store`
    /// before issuing any move/cloak command to `wm`.
    pub fn dock_window(
        &mut self,
        hwnd: WindowHandle,
        width_percent: u8,
        saved_at: String,
        wm: &dyn WindowManagerPort,
        display: &dyn DisplayPort,
        store: &dyn SnapshotStore,
    ) -> Result<&DockedSlot, AppError> {
        validate_width_percent(width_percent)?;
        if hwnd.is_null() {
            return Err(AppError::InvalidWindow {
                reason: "null window handle".to_string(),
            });
        }
        if matches!(
            self.state,
            DrawerState::AnimatingOpen | DrawerState::AnimatingClose
        ) {
            return Err(AppError::AnimationInProgress);
        }
        if self.slots.iter().any(|s| s.hwnd == hwnd) {
            return Err(AppError::InvalidWindow {
                reason: format!("window {} is already docked", hwnd.to_hex()),
            });
        }
        if self.slots.len() >= MAX_APPS_PER_EDGE {
            return Err(AppError::SlotLimitReached {
                edge: self.edge,
                max: MAX_APPS_PER_EDGE,
            });
        }

        let info = wm.get_window_info(hwnd)?;
        let snapshot = WindowSnapshot::from_window_info(&info, saved_at);

        // Save-Before-Move Invariant: persist snapshot BEFORE any window move/hide.
        store.save_snapshot(&snapshot)?;

        let monitor = display
            .monitor_for_window(hwnd)
            .or_else(|_| display.primary_monitor())?;
        let shadow_insets =
            ShadowInsets::from_rects(info.window_rect, info.extended_frame_bounds);
        let geometry = compute_drawer_geometry(
            monitor.work_area,
            self.edge,
            width_percent,
            info.min_track_width,
            shadow_insets,
        );

        // Park off-screen with target dimensions (position-only slide later), then best-effort cloak.
        if let Err(err) = wm.set_window_rect(hwnd, geometry.offscreen_park_rect, false, false) {
            let _ = store.remove_snapshot(hwnd);
            return Err(err);
        }
        // Best-effort DWMWA_CLOAK: foreign HWND may reject cloaking, off-screen park still hides safely.
        let _ = wm.set_window_cloaked(hwnd, true);

        self.slots.push(DockedSlot {
            hwnd,
            width_percent,
            min_track_width: info.min_track_width,
            shadow_insets,
            geometry,
            snapshot,
        });
        self.active_slot_index = self.slots.len() - 1;
        Ok(&self.slots[self.active_slot_index])
    }

    /// Starts opening the active docked window (`Idle -> Validating -> AnimatingOpen`).
    ///
    /// Returns `Ok(true)` if opening started, `Ok(false)` if suppressed by Fullscreen/Exclusion guard.
    pub fn trigger_open(
        &mut self,
        mode: TriggerMode,
        wm: &dyn WindowManagerPort,
        display: &dyn DisplayPort,
        guard: &dyn FullscreenGuardPort,
        store: &dyn SnapshotStore,
    ) -> Result<bool, AppError> {
        match self.state {
            DrawerState::AnimatingOpen | DrawerState::AnimatingClose => {
                return Err(AppError::AnimationInProgress);
            }
            DrawerState::Open(_) => return Ok(false),
            DrawerState::Idle | DrawerState::Validating => {}
        }

        let slot = match self.slots.get(self.active_slot_index) {
            Some(s) => s.clone(),
            None => return Err(AppError::DrawerEmpty { edge: self.edge }),
        };

        if !wm.is_window_valid(slot.hwnd) {
            self.handle_window_destroyed(slot.hwnd, store);
            return Err(AppError::DrawerEmpty { edge: self.edge });
        }

        // State 2: VALIDATING
        self.state = DrawerState::Validating;

        if guard.is_fullscreen_or_busy() {
            self.state = DrawerState::Idle;
            return Ok(false);
        }

        let foreground = wm.get_foreground_window();
        if let Some(fg_hwnd) = foreground {
            if fg_hwnd != slot.hwnd {
                if let Ok(fg_info) = wm.get_window_info(fg_hwnd) {
                    if guard.is_process_excluded(&fg_info.exe_name) {
                        self.state = DrawerState::Idle;
                        return Ok(false);
                    }
                }
            }
        }

        self.previous_focus_hwnd = foreground.filter(|&h| h != slot.hwnd);

        // Refresh geometry on current monitor if monitor list changed
        if let Ok(monitor) = display.primary_monitor() {
            if let Some(slot_mut) = self.slots.get_mut(self.active_slot_index) {
                let updated = compute_drawer_geometry(
                    monitor.work_area,
                    self.edge,
                    slot_mut.width_percent,
                    slot_mut.min_track_width,
                    slot_mut.shadow_insets,
                );
                slot_mut.geometry = updated;
            }
        }

        let active_geom = self.slots[self.active_slot_index].geometry;

        // State 3: ANIMATING_OPEN
        self.state = DrawerState::AnimatingOpen;
        self.pending_open_mode = Some(match mode {
            TriggerMode::Peek => OpenMode::Peek,
            TriggerMode::Toggle => OpenMode::Toggle,
        });
        let anim = SlideAnimation::open(active_geom.hidden_edge_rect, active_geom.open_rect);
        self.active_animation = Some(anim);

        // Uncloak (best-effort) and move to starting edge frame immediately (<16ms NFR-01)
        let _ = wm.set_window_cloaked(slot.hwnd, false);
        if let Err(err) = wm.set_window_rect(slot.hwnd, active_geom.hidden_edge_rect, true, false) {
            self.state = DrawerState::Idle;
            self.active_animation = None;
            self.pending_open_mode = None;
            return Err(err);
        }

        Ok(true)
    }

    /// Advances an active open animation to `elapsed_ms`.
    /// Transitions to `Open(Peek | Toggle)` once finished.
    pub fn step_open_animation(
        &mut self,
        elapsed_ms: f64,
        wm: &dyn WindowManagerPort,
    ) -> Result<bool, AppError> {
        if self.state != DrawerState::AnimatingOpen {
            return Ok(false);
        }
        let anim = match self.active_animation {
            Some(a) => a,
            None => return Ok(false),
        };
        let slot_hwnd = match self.slots.get(self.active_slot_index) {
            Some(s) => s.hwnd,
            None => return Err(AppError::DrawerEmpty { edge: self.edge }),
        };

        let frame_rect = anim.sample(elapsed_ms);
        let finished = anim.is_finished(elapsed_ms);
        let activate = finished && self.pending_open_mode == Some(OpenMode::Toggle);

        wm.set_window_rect(slot_hwnd, frame_rect, true, activate)?;

        if finished {
            let mode = self.pending_open_mode.take().unwrap_or(OpenMode::Peek);
            self.active_animation = None;
            self.state = DrawerState::Open(mode);
            return Ok(true);
        }
        Ok(false)
    }

    /// Pins an open drawer so passive focus loss or Peek key release won't retract it (UC-02 / FR-007).
    pub fn pin(&mut self) -> bool {
        match self.state {
            DrawerState::Open(OpenMode::Peek) | DrawerState::Open(OpenMode::Toggle) => {
                self.state = DrawerState::Open(OpenMode::Pinned);
                true
            }
            _ => false,
        }
    }

    /// Starts closing an open drawer (`Open -> AnimatingClose`).
    pub fn trigger_close(
        &mut self,
        reason: CloseReason,
        wm: &dyn WindowManagerPort,
    ) -> Result<bool, AppError> {
        match self.state {
            DrawerState::AnimatingOpen | DrawerState::AnimatingClose => {
                return Err(AppError::AnimationInProgress);
            }
            DrawerState::Idle | DrawerState::Validating => return Ok(false),
            DrawerState::Open(OpenMode::Pinned) if reason != CloseReason::ExplicitClose => {
                return Ok(false);
            }
            DrawerState::Open(OpenMode::Peek) if reason == CloseReason::FocusLostOrEscape => {
                return Ok(false);
            }
            DrawerState::Open(_) => {}
        }

        let slot = match self.slots.get(self.active_slot_index) {
            Some(s) => s.clone(),
            None => return Err(AppError::DrawerEmpty { edge: self.edge }),
        };

        self.state = DrawerState::AnimatingClose;
        let anim = SlideAnimation::close(slot.geometry.open_rect, slot.geometry.hidden_edge_rect);
        self.active_animation = Some(anim);
        wm.set_window_rect(slot.hwnd, slot.geometry.open_rect, true, false)?;
        Ok(true)
    }

    /// Advances an active close animation to `elapsed_ms`.
    /// When complete, parks off-screen, best-effort cloaks, restores focus to `previous_focus_hwnd`, and returns to `Idle`.
    pub fn step_close_animation(
        &mut self,
        elapsed_ms: f64,
        wm: &dyn WindowManagerPort,
    ) -> Result<bool, AppError> {
        if self.state != DrawerState::AnimatingClose {
            return Ok(false);
        }
        let anim = match self.active_animation {
            Some(a) => a,
            None => return Ok(false),
        };
        let slot = match self.slots.get(self.active_slot_index) {
            Some(s) => s.clone(),
            None => return Err(AppError::DrawerEmpty { edge: self.edge }),
        };

        let frame_rect = anim.sample(elapsed_ms);
        let finished = anim.is_finished(elapsed_ms);

        if !finished {
            wm.set_window_rect(slot.hwnd, frame_rect, true, false)?;
            return Ok(false);
        }

        // Finalize retraction: park off-screen without topmost, best-effort cloak, restore focus.
        wm.set_window_rect(slot.hwnd, slot.geometry.offscreen_park_rect, false, false)?;
        let _ = wm.set_window_cloaked(slot.hwnd, true);

        if let Some(prev_hwnd) = self.previous_focus_hwnd.take() {
            if wm.is_window_valid(prev_hwnd) {
                let _ = wm.set_foreground_window(prev_hwnd);
            }
        }

        self.active_animation = None;
        self.state = DrawerState::Idle;
        Ok(true)
    }

    /// Undocks `hwnd`, restoring its original coordinates clamped to Safe Bounds (SRS FR-003 / FR-004).
    pub fn undock_window(
        &mut self,
        hwnd: WindowHandle,
        wm: &dyn WindowManagerPort,
        display: &dyn DisplayPort,
        store: &dyn SnapshotStore,
    ) -> Result<(), AppError> {
        let pos = self
            .slots
            .iter()
            .position(|s| s.hwnd == hwnd)
            .ok_or(AppError::InvalidWindow {
                reason: format!("window {} is not docked on {:?} edge", hwnd.to_hex(), self.edge),
            })?;

        let snapshot = store
            .get_snapshot(hwnd)?
            .unwrap_or_else(|| self.slots[pos].snapshot.clone());

        let monitors = display.list_monitors()?;
        let safe_rect = clamp_to_safe_bounds(snapshot.orig_rect(), &monitors)
            .ok_or(AppError::MonitorNotFound)?;

        if wm.is_window_valid(hwnd) {
            let _ = wm.set_window_cloaked(hwnd, false);
            wm.restore_window_placement(hwnd, safe_rect, snapshot.was_maximized)?;
        }

        store.remove_snapshot(hwnd)?;
        self.slots.remove(pos);
        if self.active_slot_index >= self.slots.len() && !self.slots.is_empty() {
            self.active_slot_index = self.slots.len() - 1;
        }
        if self.slots.is_empty() {
            self.state = DrawerState::Idle;
            self.active_animation = None;
            self.pending_open_mode = None;
            self.previous_focus_hwnd = None;
        }
        Ok(())
    }

    /// Handles `EVENT_OBJECT_DESTROY` when the user closes a docked application directly (UC-01 E2).
    pub fn handle_window_destroyed(&mut self, hwnd: WindowHandle, store: &dyn SnapshotStore) {
        if let Some(pos) = self.slots.iter().position(|s| s.hwnd == hwnd) {
            self.slots.remove(pos);
            let _ = store.remove_snapshot(hwnd);
            if self.active_slot_index >= self.slots.len() && !self.slots.is_empty() {
                self.active_slot_index = self.slots.len() - 1;
            }
            if self.slots.is_empty() {
                self.state = DrawerState::Idle;
                self.active_animation = None;
                self.pending_open_mode = None;
                self.previous_focus_hwnd = None;
            }
        }
    }

    /// Recomputes cached geometry for all docked slots after `WM_DISPLAYCHANGE` (FR-004).
    pub fn handle_display_change(&mut self, display: &dyn DisplayPort) -> Result<(), AppError> {
        let primary = display.primary_monitor()?;
        for slot in &mut self.slots {
            slot.geometry = compute_drawer_geometry(
                primary.work_area,
                self.edge,
                slot.width_percent,
                slot.min_track_width,
                slot.shadow_insets,
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use super::*;
    use crate::core::types::{MonitorInfo, Rect, WindowInfo};

    #[derive(Default)]
    struct MockWorld {
        foreground: RefCell<Option<WindowHandle>>,
        windows: RefCell<HashMap<WindowHandle, WindowInfo>>,
        valid: RefCell<HashMap<WindowHandle, bool>>,
        uipi_blocked: RefCell<HashMap<WindowHandle, bool>>,
        events: RefCell<Vec<String>>,
        monitors: RefCell<Vec<MonitorInfo>>,
        snapshots: RefCell<HashMap<WindowHandle, WindowSnapshot>>,
        fail_snapshot_save: RefCell<bool>,
        fullscreen_busy: RefCell<bool>,
        excluded_exes: RefCell<Vec<String>>,
    }

    impl MockWorld {
        fn new_1080p() -> Self {
            let world = Self::default();
            world.monitors.borrow_mut().push(MonitorInfo {
                id: "DISPLAY1".to_string(),
                bounds: Rect::new(0, 0, 1920, 1080),
                work_area: Rect::new(0, 0, 1920, 1040),
                dpi_x: 96,
                dpi_y: 96,
                is_primary: true,
            });
            world
        }

        fn add_window(&self, hwnd: WindowHandle, exe_name: &str, rect: Rect) {
            self.windows.borrow_mut().insert(
                hwnd,
                WindowInfo {
                    hwnd,
                    pid: 1000 + hwnd.0 as u32,
                    process_creation_time: 999_000,
                    exe_path: format!("C:\\Apps\\{exe_name}"),
                    exe_name: exe_name.to_string(),
                    window_class: "Chrome_WidgetWin_1".to_string(),
                    window_rect: rect,
                    extended_frame_bounds: rect,
                    min_track_width: 400,
                    was_maximized: false,
                },
            );
            self.valid.borrow_mut().insert(hwnd, true);
        }
    }

    impl WindowManagerPort for MockWorld {
        fn get_foreground_window(&self) -> Option<WindowHandle> {
            *self.foreground.borrow()
        }

        fn get_window_info(&self, hwnd: WindowHandle) -> Result<WindowInfo, AppError> {
            if *self.uipi_blocked.borrow().get(&hwnd).unwrap_or(&false) {
                return Err(AppError::UipiAccessDenied {
                    hwnd_hex: hwnd.to_hex(),
                });
            }
            self.windows
                .borrow()
                .get(&hwnd)
                .cloned()
                .ok_or_else(|| AppError::InvalidWindow {
                    reason: "not found".to_string(),
                })
        }

        fn is_window_valid(&self, hwnd: WindowHandle) -> bool {
            *self.valid.borrow().get(&hwnd).unwrap_or(&false)
        }

        fn set_window_rect(
            &self,
            hwnd: WindowHandle,
            rect: Rect,
            topmost: bool,
            activate: bool,
        ) -> Result<(), AppError> {
            if *self.uipi_blocked.borrow().get(&hwnd).unwrap_or(&false) {
                return Err(AppError::UipiAccessDenied {
                    hwnd_hex: hwnd.to_hex(),
                });
            }
            self.events.borrow_mut().push(format!(
                "move:{}:{},{},{},{}:top={}:act={}",
                hwnd.to_hex(),
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                topmost,
                activate
            ));
            Ok(())
        }

        fn set_window_cloaked(&self, hwnd: WindowHandle, cloaked: bool) -> Result<(), AppError> {
            self.events
                .borrow_mut()
                .push(format!("cloak:{}:{}", hwnd.to_hex(), cloaked));
            Ok(())
        }

        fn restore_window_placement(
            &self,
            hwnd: WindowHandle,
            rect: Rect,
            was_maximized: bool,
        ) -> Result<(), AppError> {
            self.events.borrow_mut().push(format!(
                "restore:{}:{},{},{},{}:max={}",
                hwnd.to_hex(),
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                was_maximized
            ));
            Ok(())
        }

        fn set_foreground_window(&self, hwnd: WindowHandle) -> Result<(), AppError> {
            *self.foreground.borrow_mut() = Some(hwnd);
            self.events
                .borrow_mut()
                .push(format!("focus:{}", hwnd.to_hex()));
            Ok(())
        }

        fn wait_vsync(&self) {}
    }

    impl DisplayPort for MockWorld {
        fn list_monitors(&self) -> Result<Vec<MonitorInfo>, AppError> {
            Ok(self.monitors.borrow().clone())
        }

        fn monitor_for_window(&self, _hwnd: WindowHandle) -> Result<MonitorInfo, AppError> {
            self.primary_monitor()
        }

        fn primary_monitor(&self) -> Result<MonitorInfo, AppError> {
            self.monitors
                .borrow()
                .first()
                .cloned()
                .ok_or(AppError::MonitorNotFound)
        }
    }

    impl SnapshotStore for MockWorld {
        fn save_snapshot(&self, snapshot: &WindowSnapshot) -> Result<(), AppError> {
            if *self.fail_snapshot_save.borrow() {
                return Err(AppError::SnapshotFailed {
                    message: "disk full".to_string(),
                });
            }
            self.events
                .borrow_mut()
                .push(format!("save_snapshot:{}", snapshot.hwnd_hex));
            self.snapshots
                .borrow_mut()
                .insert(WindowHandle(snapshot.hwnd_raw), snapshot.clone());
            Ok(())
        }

        fn remove_snapshot(&self, hwnd: WindowHandle) -> Result<(), AppError> {
            self.snapshots.borrow_mut().remove(&hwnd);
            self.events
                .borrow_mut()
                .push(format!("remove_snapshot:{}", hwnd.to_hex()));
            Ok(())
        }

        fn get_snapshot(&self, hwnd: WindowHandle) -> Result<Option<WindowSnapshot>, AppError> {
            Ok(self.snapshots.borrow().get(&hwnd).cloned())
        }

        fn list_snapshots(&self) -> Result<Vec<WindowSnapshot>, AppError> {
            Ok(self.snapshots.borrow().values().cloned().collect())
        }
    }

    impl FullscreenGuardPort for MockWorld {
        fn is_fullscreen_or_busy(&self) -> bool {
            *self.fullscreen_busy.borrow()
        }

        fn is_process_excluded(&self, exe_name: &str) -> bool {
            self.excluded_exes
                .borrow()
                .iter()
                .any(|e| e.eq_ignore_ascii_case(exe_name))
        }
    }

    #[test]
    fn dock_enforces_save_before_move_invariant() {
        let world = MockWorld::new_1080p();
        let target = WindowHandle(0x100);
        world.add_window(target, "chrome.exe", Rect::new(100, 100, 1000, 700));

        // If snapshot fails, window MUST NOT be moved
        *world.fail_snapshot_save.borrow_mut() = true;
        let mut sm = DrawerStateMachine::new(EdgeSide::Right);
        let err = sm.dock_window(target, 60, "2026-12-21T00:00:00Z".into(), &world, &world, &world);
        assert!(matches!(err, Err(AppError::SnapshotFailed { .. })));
        assert!(world.events.borrow().is_empty());

        // When snapshot succeeds, save_snapshot MUST appear before move
        *world.fail_snapshot_save.borrow_mut() = false;
        sm.dock_window(target, 60, "2026-12-21T00:00:00Z".into(), &world, &world, &world)
            .unwrap();
        let events = world.events.borrow();
        assert!(events[0].starts_with("save_snapshot:"));
        assert!(events[1].starts_with("move:"));
        assert!(events[2].starts_with("cloak:0x100:true"));
    }

    #[test]
    fn peek_hold_lifecycle_preserves_main_app_focus_and_prevents_overlap() {
        let world = MockWorld::new_1080p();
        let ide = WindowHandle(0xA1);
        let browser = WindowHandle(0xB2);
        world.add_window(ide, "Code.exe", Rect::new(0, 0, 1920, 1040));
        world.add_window(browser, "chrome.exe", Rect::new(200, 100, 1000, 700));
        *world.foreground.borrow_mut() = Some(ide);

        let mut sm = DrawerStateMachine::new(EdgeSide::Right);
        sm.dock_window(browser, 60, "2026-12-21T00:00:00Z".into(), &world, &world, &world)
            .unwrap();
        world.events.borrow_mut().clear();

        // Trigger Peek -> AnimatingOpen
        assert!(sm
            .trigger_open(TriggerMode::Peek, &world, &world, &world, &world)
            .unwrap());
        assert_eq!(sm.state(), DrawerState::AnimatingOpen);
        assert_eq!(sm.previous_focus_hwnd(), Some(ide));

        // Overlapping trigger while animating MUST be rejected
        assert!(matches!(
            sm.trigger_open(TriggerMode::Peek, &world, &world, &world, &world),
            Err(AppError::AnimationInProgress)
        ));

        // Step midway and finish open animation
        assert!(!sm.step_open_animation(70.0, &world).unwrap());
        assert_eq!(sm.state(), DrawerState::AnimatingOpen);
        assert!(sm.step_open_animation(140.0, &world).unwrap());
        assert_eq!(sm.state(), DrawerState::Open(OpenMode::Peek));

        // Release Peek key -> AnimatingClose -> Idle + Focus restored to IDE
        assert!(sm.trigger_close(CloseReason::PeekKeyReleased, &world).unwrap());
        assert_eq!(sm.state(), DrawerState::AnimatingClose);
        assert!(!sm.step_close_animation(60.0, &world).unwrap());
        assert!(sm.step_close_animation(120.0, &world).unwrap());
        assert_eq!(sm.state(), DrawerState::Idle);
        assert_eq!(world.get_foreground_window(), Some(ide));
        assert!(world.events.borrow().iter().any(|e| e == "focus:0xA1"));
    }

    #[test]
    fn fullscreen_or_excluded_app_suppresses_trigger() {
        let world = MockWorld::new_1080p();
        let game = WindowHandle(0x50);
        let docs = WindowHandle(0x60);
        world.add_window(game, "Valorant.exe", Rect::new(0, 0, 1920, 1080));
        world.add_window(docs, "chrome.exe", Rect::new(100, 100, 900, 600));
        *world.foreground.borrow_mut() = Some(game);

        let mut sm = DrawerStateMachine::new(EdgeSide::Left);
        sm.dock_window(docs, 60, "2026-12-21T00:00:00Z".into(), &world, &world, &world)
            .unwrap();

        // Fullscreen D3D active -> ignored
        *world.fullscreen_busy.borrow_mut() = true;
        assert!(!sm
            .trigger_open(TriggerMode::Peek, &world, &world, &world, &world)
            .unwrap());
        assert_eq!(sm.state(), DrawerState::Idle);

        // Excluded process -> ignored
        *world.fullscreen_busy.borrow_mut() = false;
        world.excluded_exes.borrow_mut().push("valorant.exe".into());
        assert!(!sm
            .trigger_open(TriggerMode::Toggle, &world, &world, &world, &world)
            .unwrap());
        assert_eq!(sm.state(), DrawerState::Idle);
    }

    #[test]
    fn pinned_drawer_ignores_passive_close_until_explicit_close() {
        let world = MockWorld::new_1080p();
        let docs = WindowHandle(0x77);
        world.add_window(docs, "Notion.exe", Rect::new(50, 50, 1000, 700));

        let mut sm = DrawerStateMachine::new(EdgeSide::Right);
        sm.dock_window(docs, 60, "2026-12-21T00:00:00Z".into(), &world, &world, &world)
            .unwrap();
        sm.trigger_open(TriggerMode::Peek, &world, &world, &world, &world)
            .unwrap();
        sm.step_open_animation(140.0, &world).unwrap();
        assert!(sm.pin());
        assert_eq!(sm.state(), DrawerState::Open(OpenMode::Pinned));

        assert!(!sm.trigger_close(CloseReason::PeekKeyReleased, &world).unwrap());
        assert!(!sm.trigger_close(CloseReason::FocusLostOrEscape, &world).unwrap());
        assert_eq!(sm.state(), DrawerState::Open(OpenMode::Pinned));

        assert!(sm.trigger_close(CloseReason::ExplicitClose, &world).unwrap());
        assert_eq!(sm.state(), DrawerState::AnimatingClose);
    }

    #[test]
    fn undock_restores_exact_original_coordinates_and_clears_snapshot() {
        let world = MockWorld::new_1080p();
        let target = WindowHandle(0x200);
        world.add_window(target, "chrome.exe", Rect::new(123, 45, 987, 654));

        let mut sm = DrawerStateMachine::new(EdgeSide::Right);
        sm.dock_window(target, 60, "2026-12-21T00:00:00Z".into(), &world, &world, &world)
            .unwrap();

        sm.undock_window(target, &world, &world, &world).unwrap();
        assert!(sm.slots().is_empty());
        assert!(world.get_snapshot(target).unwrap().is_none());
        assert!(world
            .events
            .borrow()
            .iter()
            .any(|e| e == "restore:0x200:123,45,987,654:max=false"));
    }

    #[test]
    fn uipi_access_denied_is_surfaced_without_panic() {
        let world = MockWorld::new_1080p();
        let elevated = WindowHandle(0x999);
        world.add_window(elevated, "Taskmgr.exe", Rect::new(0, 0, 800, 600));
        world.uipi_blocked.borrow_mut().insert(elevated, true);

        let mut sm = DrawerStateMachine::new(EdgeSide::Right);
        let res = sm.dock_window(elevated, 60, "2026-12-21T00:00:00Z".into(), &world, &world, &world);
        assert!(matches!(res, Err(AppError::UipiAccessDenied { .. })));
        assert!(sm.slots().is_empty());
    }

    #[test]
    fn window_destroyed_event_cleans_slot_and_resets_to_idle() {
        let world = MockWorld::new_1080p();
        let target = WindowHandle(0x300);
        world.add_window(target, "Slack.exe", Rect::new(100, 100, 900, 600));

        let mut sm = DrawerStateMachine::new(EdgeSide::Left);
        sm.dock_window(target, 60, "2026-12-21T00:00:00Z".into(), &world, &world, &world)
            .unwrap();
        assert_eq!(sm.slots().len(), 1);

        sm.handle_window_destroyed(target, &world);
        assert!(sm.slots().is_empty());
        assert_eq!(sm.state(), DrawerState::Idle);
        assert!(world.get_snapshot(target).unwrap().is_none());
    }
}
