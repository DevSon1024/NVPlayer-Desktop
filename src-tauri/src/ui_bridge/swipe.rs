pub const COMMIT_DISTANCE: f32 = 115.0;
pub const FLICK_MIN_DISTANCE: f32 = 48.0;
pub const FLICK_MIN_VELOCITY: f32 = 0.65;
pub const MAX_VISUAL_STRETCH: f32 = 175.0;
pub const MAX_PARALLAX_PX: f32 = 28.0;
pub const SETTLE_TIMEOUT_MS: u64 = 160;
pub const INERTIA_LOCKOUT_MS: u64 = 450;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwipeDirection {
    Back,
    Forward,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwipeVisualState {
    pub active: bool,
    pub settling: bool,
    pub direction: Option<SwipeDirection>,
    pub progress: f32,
    pub armed: bool,
    pub visual_offset: f32,
    pub parallax_x: f32,
}

impl Default for SwipeVisualState {
    fn default() -> Self {
        Self {
            active: false,
            settling: false,
            direction: None,
            progress: 0.0,
            armed: false,
            visual_offset: 0.0,
            parallax_x: 0.0,
        }
    }
}

pub struct SwipeNavigationController {
    raw_offset: f32,
    velocity: f32,
    active: bool,
    last_event_ms: u64,
    lockout_until_ms: u64,
}

impl Default for SwipeNavigationController {
    fn default() -> Self {
        Self::new()
    }
}

fn rubber_band(raw: f32) -> f32 {
    let abs = raw.abs();
    if abs <= 0.0 {
        return 0.0;
    }
    raw.signum() * MAX_VISUAL_STRETCH * (1.0 - (-abs / 180.0).exp())
}

impl SwipeNavigationController {
    pub fn new() -> Self {
        Self {
            raw_offset: 0.0,
            velocity: 0.0,
            active: false,
            last_event_ms: 0,
            lockout_until_ms: 0,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn feed_wheel(
        &mut self,
        delta_x: f32,
        delta_y: f32,
        now_ms: u64,
        enabled: bool,
        can_go_back: bool,
        can_go_forward: bool,
    ) -> Option<SwipeVisualState> {
        if !enabled {
            self.reset();
            return Some(SwipeVisualState::default());
        }

        if now_ms < self.lockout_until_ms {
            return None;
        }

        let abs_x = delta_x.abs();
        let abs_y = delta_y.abs();
        if abs_x < 1.0 || abs_x <= abs_y * 1.35 {
            return None;
        }

        let dt = now_ms.saturating_sub(self.last_event_ms).max(4) as f32;
        self.last_event_ms = now_ms;

        if self.active {
            let instant_vel = delta_x / dt;
            self.velocity = self.velocity * 0.55 + instant_vel * 0.45;
        } else {
            self.velocity = 0.0;
        }

        // Pulling right (+delta_x) navigates Back; pulling left (-delta_x) navigates Forward.
        let mut next_raw = self.raw_offset + delta_x;
        if next_raw > 0.0 && !can_go_back {
            next_raw = 0.0;
        }
        if next_raw < 0.0 && !can_go_forward {
            next_raw = 0.0;
        }

        if next_raw == 0.0 && !self.active {
            return None;
        }

        self.active = true;
        self.raw_offset = next_raw;

        Some(self.current_visual_state())
    }

    pub fn current_visual_state(&self) -> SwipeVisualState {
        if !self.active {
            return SwipeVisualState::default();
        }
        let direction = if self.raw_offset > 2.0 {
            Some(SwipeDirection::Back)
        } else if self.raw_offset < -2.0 {
            Some(SwipeDirection::Forward)
        } else {
            None
        };
        let abs_raw = self.raw_offset.abs();
        let dist_prog = abs_raw / COMMIT_DISTANCE;
        let flick_prog = if self.velocity.abs() >= FLICK_MIN_VELOCITY {
            abs_raw / FLICK_MIN_DISTANCE
        } else {
            0.0
        };
        let progress = dist_prog.max(flick_prog).clamp(0.0, 1.0);
        let armed = direction.is_some()
            && (abs_raw >= COMMIT_DISTANCE
                || (abs_raw >= FLICK_MIN_DISTANCE && self.velocity.abs() >= FLICK_MIN_VELOCITY));
        let visual_offset = rubber_band(self.raw_offset);
        let parallax_x = (visual_offset * 0.16).clamp(-MAX_PARALLAX_PX, MAX_PARALLAX_PX);

        SwipeVisualState {
            active: true,
            settling: false,
            direction,
            progress,
            armed,
            visual_offset,
            parallax_x,
        }
    }

    /// Commits only on release settlement if armed; otherwise springs back cleanly.
    pub fn settle(&mut self, now_ms: u64) -> (Option<SwipeDirection>, SwipeVisualState) {
        if !self.active {
            return (None, SwipeVisualState::default());
        }
        let vis = self.current_visual_state();
        let committed = if vis.armed { vis.direction } else { None };
        self.active = false;
        self.raw_offset = 0.0;
        self.velocity = 0.0;

        if committed.is_some() {
            self.lockout_until_ms = now_ms.saturating_add(INERTIA_LOCKOUT_MS);
            return (committed, SwipeVisualState::default());
        }

        (
            None,
            SwipeVisualState {
                active: false,
                settling: true,
                direction: vis.direction,
                progress: 0.0,
                armed: false,
                visual_offset: 0.0,
                parallax_x: 0.0,
            },
        )
    }

    pub fn reset(&mut self) {
        self.raw_offset = 0.0;
        self.velocity = 0.0;
        self.active = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancels_cleanly_when_pulled_back_before_lift() {
        let mut ctrl = SwipeNavigationController::new();
        let st = ctrl
            .feed_wheel(130.0, 0.0, 100, true, true, true)
            .expect("should activate");
        assert!(st.armed);
        assert_eq!(st.direction, Some(SwipeDirection::Back));

        // User slides fingers back toward origin before lifting
        let st2 = ctrl
            .feed_wheel(-100.0, 0.0, 120, true, true, true)
            .expect("still active");
        assert!(!st2.armed);
        assert!(st2.progress < 1.0);

        let (committed, settled) = ctrl.settle(300);
        assert_eq!(committed, None);
        assert!(settled.settling);
    }

    #[test]
    fn commits_once_on_release_and_enforces_450ms_inertia_lockout() {
        let mut ctrl = SwipeNavigationController::new();
        ctrl.feed_wheel(125.0, 0.0, 1000, true, true, false);
        let (committed, _) = ctrl.settle(1160);
        assert_eq!(committed, Some(SwipeDirection::Back));

        // Within 450ms lockout window (1160 + 450 = 1610): must be ignored
        assert!(ctrl
            .feed_wheel(140.0, 0.0, 1400, true, true, false)
            .is_none());

        // After lockout expires: allowed again
        let next = ctrl.feed_wheel(120.0, 0.0, 1650, true, true, false);
        assert!(next.is_some());
    }

    #[test]
    fn rejects_vertical_scroll_dominance() {
        let mut ctrl = SwipeNavigationController::new();
        assert!(ctrl
            .feed_wheel(10.0, 25.0, 100, true, true, true)
            .is_none());
        assert!(!ctrl.is_active());
    }
}
