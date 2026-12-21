use super::types::{EdgeSide, MonitorInfo, Rect};
use super::EDGE_GUARD_ZONE_PX;

/// Standard Windows baseline DPI (100% scaling).
pub const BASELINE_DPI: u32 = 96;

/// Default drawer height percentage of monitor work area per SRS UC-01.
pub const DEFAULT_HEIGHT_PERCENT: i32 = 92;

/// Safe off-screen coordinate for parking hidden windows without `ShowWindow(SW_HIDE)`.
pub const OFFSCREEN_PARK_COORD: i32 = -32_000;

/// Invisible DWM drop shadow border thickness around a window (`GetWindowRect` - `DWMWA_EXTENDED_FRAME_BOUNDS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ShadowInsets {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl ShadowInsets {
    /// Computes invisible border insets from `GetWindowRect` and `DWMWA_EXTENDED_FRAME_BOUNDS` (SRS RISK-04).
    pub fn from_rects(window_rect: Rect, extended_frame_bounds: Rect) -> Self {
        Self {
            left: (extended_frame_bounds.x - window_rect.x).max(0),
            top: (extended_frame_bounds.y - window_rect.y).max(0),
            right: (window_rect.right() - extended_frame_bounds.right()).max(0),
            bottom: (window_rect.bottom() - extended_frame_bounds.bottom()).max(0),
        }
    }

    /// Expands a desired visible rectangle into the Win32 `SetWindowPos` rectangle that compensates for drop shadow.
    pub const fn expand_for_win32(self, visible_rect: Rect) -> Rect {
        Rect::new(
            visible_rect.x - self.left,
            visible_rect.y - self.top,
            visible_rect.width + self.left + self.right,
            visible_rect.height + self.top + self.bottom,
        )
    }
}

/// Precomputed Win32 rectangles for a docked drawer (same width & height across all states to avoid resize flicker).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawerGeometry {
    pub open_rect: Rect,
    pub hidden_edge_rect: Rect,
    pub offscreen_park_rect: Rect,
}

/// Scales a logical pixel measurement (96 DPI baseline) to physical pixels for a monitor's DPI.
pub fn scale_px_for_dpi(logical_px: i32, dpi: u32) -> i32 {
    let effective_dpi = if dpi == 0 { BASELINE_DPI } else { dpi };
    ((i64::from(logical_px) * i64::from(effective_dpi) + i64::from(BASELINE_DPI / 2))
        / i64::from(BASELINE_DPI)) as i32
}

/// Computes open, hidden-edge, and off-screen park rectangles for a drawer on `work_area`.
///
/// Guarantees:
/// - Respects `max(configured_width, min_track_width)` clamped to `work_area.width` (SRS Section 6.2).
/// - Compensates for invisible DWM drop shadow (SRS RISK-04).
/// - Uses identical `width` and `height` for `open_rect`, `hidden_edge_rect`, and `offscreen_park_rect`
///   so slide animations are strictly position-only (zero resize flicker).
pub fn compute_drawer_geometry(
    work_area: Rect,
    edge: EdgeSide,
    width_percent: u8,
    min_track_width: i32,
    shadow_insets: ShadowInsets,
) -> DrawerGeometry {
    let configured_w = (i64::from(work_area.width) * i64::from(width_percent) / 100) as i32;
    let visible_w = configured_w
        .max(min_track_width.max(0))
        .min(work_area.width.max(1));

    let visible_h = ((i64::from(work_area.height) * i64::from(DEFAULT_HEIGHT_PERCENT)) / 100)
        .max(1) as i32;
    let visible_y = work_area.y + (work_area.height - visible_h) / 2;

    let (open_visible_x, hidden_visible_x) = match edge {
        EdgeSide::Left => (work_area.x, work_area.x - visible_w),
        EdgeSide::Right => (work_area.right() - visible_w, work_area.right()),
    };

    let open_rect = shadow_insets.expand_for_win32(Rect::new(
        open_visible_x,
        visible_y,
        visible_w,
        visible_h,
    ));
    let hidden_edge_rect = shadow_insets.expand_for_win32(Rect::new(
        hidden_visible_x,
        visible_y,
        visible_w,
        visible_h,
    ));
    let offscreen_park_rect = Rect::new(
        OFFSCREEN_PARK_COORD,
        OFFSCREEN_PARK_COORD,
        open_rect.width,
        open_rect.height,
    );

    DrawerGeometry {
        open_rect,
        hidden_edge_rect,
        offscreen_park_rect,
    }
}

/// Returns `true` if `cursor_y` lies within the top or bottom 60px (DPI-scaled) Edge Guard Zone (SRS FR-008).
pub fn is_in_edge_guard_zone(work_area: Rect, cursor_y: i32, dpi_y: u32) -> bool {
    let guard_px = scale_px_for_dpi(EDGE_GUARD_ZONE_PX, dpi_y).max(EDGE_GUARD_ZONE_PX);
    if work_area.height <= guard_px * 2 {
        return true;
    }
    cursor_y < work_area.y + guard_px || cursor_y >= work_area.bottom() - guard_px
}

/// Returns `true` if cursor `(cursor_x, cursor_y)` is within `edge_thickness_px` of the monitor's trigger edge
/// and outside the top/bottom Edge Guard Zone.
pub fn is_cursor_on_trigger_edge(
    monitor: &MonitorInfo,
    edge: EdgeSide,
    cursor_x: i32,
    cursor_y: i32,
    edge_thickness_px: i32,
) -> bool {
    let thickness = edge_thickness_px.max(1);
    if cursor_y < monitor.work_area.y || cursor_y >= monitor.work_area.bottom() {
        return false;
    }
    if is_in_edge_guard_zone(monitor.work_area, cursor_y, monitor.dpi_y) {
        return false;
    }

    match edge {
        EdgeSide::Left => {
            cursor_x >= monitor.bounds.x && cursor_x < monitor.bounds.x + thickness
        }
        EdgeSide::Right => {
            cursor_x < monitor.bounds.right() && cursor_x >= monitor.bounds.right() - thickness
        }
    }
}

/// Ensures a window rectangle lies safely within at least one active monitor's work area (SRS FR-004).
///
/// Used on `WM_DISPLAYCHANGE` and during Undock / Watchdog crash recovery so a window is never orphaned off-screen.
pub fn clamp_to_safe_bounds(rect: Rect, monitors: &[MonitorInfo]) -> Option<Rect> {
    if monitors.is_empty() {
        return None;
    }

    // Pick the monitor with the largest intersection area; fall back to primary (or first) monitor.
    let target_monitor = monitors
        .iter()
        .max_by_key(|m| intersection_area(rect, m.work_area))
        .filter(|m| intersection_area(rect, m.work_area) > 0)
        .or_else(|| monitors.iter().find(|m| m.is_primary))
        .unwrap_or(&monitors[0]);

    let work = target_monitor.work_area;
    let safe_w = rect.width.clamp(100.min(work.width), work.width.max(1));
    let safe_h = rect.height.clamp(60.min(work.height), work.height.max(1));

    let max_x = work.right() - safe_w;
    let max_y = work.bottom() - safe_h;
    let safe_x = rect.x.clamp(work.x, max_x.max(work.x));
    let safe_y = rect.y.clamp(work.y, max_y.max(work.y));

    Some(Rect::new(safe_x, safe_y, safe_w, safe_h))
}

fn intersection_area(a: Rect, b: Rect) -> i64 {
    let left = a.x.max(b.x);
    let top = a.y.max(b.y);
    let right = a.right().min(b.right());
    let bottom = a.bottom().min(b.bottom());
    let w = i64::from((right - left).max(0));
    let h = i64::from((bottom - top).max(0));
    w * h
}

#[cfg(test)]
mod tests {
    use super::*;

    fn primary_1080p() -> MonitorInfo {
        MonitorInfo {
            id: "DISPLAY1".to_string(),
            bounds: Rect::new(0, 0, 1920, 1080),
            work_area: Rect::new(0, 0, 1920, 1040),
            dpi_x: 96,
            dpi_y: 96,
            is_primary: true,
        }
    }

    fn left_secondary_negative_coords_150_dpi() -> MonitorInfo {
        MonitorInfo {
            id: "DISPLAY2".to_string(),
            bounds: Rect::new(-2560, 0, 2560, 1440),
            work_area: Rect::new(-2560, 0, 2560, 1380),
            dpi_x: 144,
            dpi_y: 144,
            is_primary: false,
        }
    }

    #[test]
    fn shadow_insets_compensate_electron_drop_shadow() {
        // Electron/UWP window with 7px left/right/bottom invisible drop shadow
        let win_rect = Rect::new(93, 100, 814, 607);
        let dwm_bounds = Rect::new(100, 100, 800, 600);
        let insets = ShadowInsets::from_rects(win_rect, dwm_bounds);
        assert_eq!(
            insets,
            ShadowInsets {
                left: 7,
                top: 0,
                right: 7,
                bottom: 7,
            }
        );

        let expanded = insets.expand_for_win32(Rect::new(0, 40, 1152, 956));
        assert_eq!(expanded, Rect::new(-7, 40, 1166, 963));
    }

    #[test]
    fn drawer_geometry_respects_min_track_width_and_constant_size() {
        let work = primary_1080p().work_area;
        let insets = ShadowInsets {
            left: 8,
            top: 0,
            right: 8,
            bottom: 8,
        };
        // 30% of 1920 = 576, but app requires min_track_width = 720
        let geom = compute_drawer_geometry(work, EdgeSide::Right, 30, 720, insets);

        // Visible width should be 720 -> Win32 width = 720 + 8 + 8 = 736
        assert_eq!(geom.open_rect.width, 736);
        assert_eq!(geom.hidden_edge_rect.width, geom.open_rect.width);
        assert_eq!(geom.hidden_edge_rect.height, geom.open_rect.height);
        assert_eq!(geom.offscreen_park_rect.width, geom.open_rect.width);
        assert_eq!(geom.offscreen_park_rect.height, geom.open_rect.height);
        // Right visible edge should align exactly with work.right() = 1920
        assert_eq!(geom.open_rect.x + insets.left + 720, 1920);
        // Hidden edge visible left starts at 1920
        assert_eq!(geom.hidden_edge_rect.x + insets.left, 1920);
    }

    #[test]
    fn drawer_geometry_works_on_negative_coordinate_secondary_monitor() {
        let mon = left_secondary_negative_coords_150_dpi();
        let geom = compute_drawer_geometry(mon.work_area, EdgeSide::Left, 60, 0, ShadowInsets::default());
        let expected_w = (2560 * 60) / 100;
        assert_eq!(geom.open_rect.x, -2560);
        assert_eq!(geom.open_rect.width, expected_w);
        assert_eq!(geom.hidden_edge_rect.x, -2560 - expected_w);
    }

    #[test]
    fn edge_guard_zone_blocks_top_and_bottom_60px_scaled_by_dpi() {
        let mon_100 = primary_1080p();
        assert!(is_in_edge_guard_zone(mon_100.work_area, 0, 96));
        assert!(is_in_edge_guard_zone(mon_100.work_area, 59, 96));
        assert!(!is_in_edge_guard_zone(mon_100.work_area, 60, 96));
        assert!(!is_in_edge_guard_zone(mon_100.work_area, 979, 96));
        assert!(is_in_edge_guard_zone(mon_100.work_area, 980, 96));

        // 150% DPI (144) -> 60 * 1.5 = 90px guard zone
        let mon_150 = left_secondary_negative_coords_150_dpi();
        assert!(is_in_edge_guard_zone(mon_150.work_area, 89, 144));
        assert!(!is_in_edge_guard_zone(mon_150.work_area, 90, 144));
        assert!(is_in_edge_guard_zone(mon_150.work_area, 1290, 144));
    }

    #[test]
    fn cursor_edge_detection_respects_guard_zone_and_thickness() {
        let mon = primary_1080p();
        // Close button corner (top-right) must NOT trigger
        assert!(!is_cursor_on_trigger_edge(&mon, EdgeSide::Right, 1919, 10, 4));
        // Middle-right edge MUST trigger
        assert!(is_cursor_on_trigger_edge(&mon, EdgeSide::Right, 1918, 500, 4));
        // Too far from right edge
        assert!(!is_cursor_on_trigger_edge(&mon, EdgeSide::Right, 1910, 500, 4));
        // Left edge middle MUST trigger
        assert!(is_cursor_on_trigger_edge(&mon, EdgeSide::Left, 2, 500, 4));
    }

    #[test]
    fn clamp_to_safe_bounds_rescues_window_after_secondary_monitor_unplugged() {
        // Window was previously on unplugged left monitor (-2000, 100, 1200, 800)
        let orphan = Rect::new(-2000, 100, 1200, 800);
        let monitors = vec![primary_1080p()];

        let rescued = clamp_to_safe_bounds(orphan, &monitors).unwrap();
        assert_eq!(rescued, Rect::new(0, 100, 1200, 800));
        assert!(rescued.x >= 0 && rescued.right() <= 1920);
        assert!(rescued.y >= 0 && rescued.bottom() <= 1040);
    }

    #[test]
    fn clamp_to_safe_bounds_shrinks_oversized_window_to_work_area() {
        let huge = Rect::new(100, 100, 3840, 2160);
        let monitors = vec![primary_1080p()];

        let clamped = clamp_to_safe_bounds(huge, &monitors).unwrap();
        assert_eq!(clamped, Rect::new(0, 0, 1920, 1040));
    }

    #[test]
    fn clamp_to_safe_bounds_returns_none_when_no_monitors() {
        assert!(clamp_to_safe_bounds(Rect::new(0, 0, 800, 600), &[]).is_none());
    }
}
