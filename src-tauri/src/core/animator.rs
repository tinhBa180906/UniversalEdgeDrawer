use super::types::Rect;

/// Default drawer open slide duration in milliseconds (SRS NFR-01 / UC-02).
pub const OPEN_ANIMATION_MS: u32 = 140;

/// Default drawer close slide duration in milliseconds (SRS NFR-01 / UC-02).
pub const CLOSE_ANIMATION_MS: u32 = 120;

/// Ease-Out Cubic curve: `1 - (1 - t)^3`, clamped to `[0.0, 1.0]`.
pub fn ease_out_cubic(t: f64) -> f64 {
    let clamped = t.clamp(0.0, 1.0);
    let inv = 1.0 - clamped;
    1.0 - (inv * inv * inv)
}

/// Pure-math position-only slide animation between two rectangles.
///
/// Width and height are kept constant (`target_rect.width`, `target_rect.height`) across all frames
/// to prevent resize flicker and message-loop stalls on third-party foreign HWNDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlideAnimation {
    pub start_rect: Rect,
    pub target_rect: Rect,
    pub duration_ms: u32,
}

impl SlideAnimation {
    pub const fn new(start_rect: Rect, target_rect: Rect, duration_ms: u32) -> Self {
        Self {
            start_rect,
            target_rect,
            duration_ms,
        }
    }

    pub const fn open(hidden_edge_rect: Rect, open_rect: Rect) -> Self {
        Self::new(hidden_edge_rect, open_rect, OPEN_ANIMATION_MS)
    }

    pub const fn close(open_rect: Rect, hidden_edge_rect: Rect) -> Self {
        Self::new(open_rect, hidden_edge_rect, CLOSE_ANIMATION_MS)
    }

    /// Samples the interpolated rectangle at `elapsed_ms`.
    pub fn sample(&self, elapsed_ms: f64) -> Rect {
        if self.duration_ms == 0 || elapsed_ms >= f64::from(self.duration_ms) {
            return self.target_rect;
        }
        if elapsed_ms <= 0.0 {
            return Rect::new(
                self.start_rect.x,
                self.start_rect.y,
                self.target_rect.width,
                self.target_rect.height,
            );
        }

        let progress = ease_out_cubic(elapsed_ms / f64::from(self.duration_ms));
        let x = lerp_i32(self.start_rect.x, self.target_rect.x, progress);
        let y = lerp_i32(self.start_rect.y, self.target_rect.y, progress);

        Rect::new(x, y, self.target_rect.width, self.target_rect.height)
    }

    pub fn is_finished(&self, elapsed_ms: f64) -> bool {
        elapsed_ms >= f64::from(self.duration_ms)
    }
}

fn lerp_i32(start: i32, end: i32, progress: f64) -> i32 {
    (f64::from(start) + f64::from(end - start) * progress).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_out_cubic_hits_exact_endpoints_and_decelerates() {
        assert_eq!(ease_out_cubic(-0.5), 0.0);
        assert_eq!(ease_out_cubic(0.0), 0.0);
        // At t=0.5: 1 - 0.5^3 = 0.875
        assert!((ease_out_cubic(0.5) - 0.875).abs() < 1e-12);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert_eq!(ease_out_cubic(2.0), 1.0);
    }

    #[test]
    fn slide_animation_preserves_size_and_moves_monotonically_right_edge_open() {
        let hidden = Rect::new(1920, 40, 1152, 956);
        let open = Rect::new(768, 40, 1152, 956);
        let anim = SlideAnimation::open(hidden, open);

        assert_eq!(anim.duration_ms, 140);
        assert_eq!(anim.sample(0.0), hidden);
        assert_eq!(anim.sample(140.0), open);
        assert_eq!(anim.sample(200.0), open);
        assert!(!anim.is_finished(139.9));
        assert!(anim.is_finished(140.0));

        let mut prev_x = hidden.x;
        for step in 1..=14 {
            let rect = anim.sample(f64::from(step * 10));
            assert_eq!(rect.width, open.width);
            assert_eq!(rect.height, open.height);
            assert_eq!(rect.y, open.y);
            assert!(rect.x <= prev_x, "expected monotonic leftward slide");
            prev_x = rect.x;
        }
        assert_eq!(prev_x, open.x);
    }

    #[test]
    fn slide_animation_close_uses_120ms_duration() {
        let open = Rect::new(0, 40, 1000, 900);
        let hidden = Rect::new(-1000, 40, 1000, 900);
        let anim = SlideAnimation::close(open, hidden);

        assert_eq!(anim.duration_ms, 120);
        let mid = anim.sample(60.0);
        assert_eq!(mid.x, -875);
        assert_eq!(mid.width, 1000);
        assert_eq!(mid.height, 900);
    }
}
