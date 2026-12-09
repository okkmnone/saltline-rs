//! Source frame-time hysteresis. Only the live renderer updates this controller.
/// Runtime resolution factor independent of the user-selected graphics tier.
pub(super) struct DynamicResolution {
    scale: f32,
    enabled: bool,
    elapsed: f32,
    samples: u32,
    settle: f32,
    up_wait: f32,
    up_delay: f32,
}
impl DynamicResolution {
    pub fn new(enabled: bool) -> Self {
        Self {
            scale: 1.0,
            enabled,
            elapsed: 0.0,
            samples: 0,
            settle: 3.5,
            up_wait: 4.0,
            up_delay: 4.0,
        }
    }

    /// Returns a new internal-resolution multiplier after a stable measurement window.
    pub fn observe(&mut self, seconds: f32) -> Option<f32> {
        if !self.enabled || !seconds.is_finite() || seconds <= 0.0 || seconds > 1.5 {
            return None;
        }
        self.settle -= seconds;
        self.up_wait -= seconds;
        if self.settle > 0.0 {
            self.elapsed = 0.0;
            self.samples = 0;
            return None;
        }
        self.elapsed += seconds;
        self.samples += 1;
        if self.samples < 45 && self.elapsed < 0.9 {
            return None;
        }
        let ms = self.elapsed * 1000.0 / self.samples as f32;
        self.elapsed = 0.0;
        self.samples = 0;
        let mut scale = self.scale;
        if ms > 21.5 && scale > 0.6 {
            scale = if ms > 45.0 {
                0.6
            } else {
                (scale - if ms > 30.0 { 0.2 } else { 0.1 }).max(0.6)
            };
            self.up_delay = (self.up_delay * 2.0).min(60.0);
            self.up_wait = self.up_delay;
        } else if ms < 17.4 && scale < 1.0 && self.up_wait <= 0.0 {
            scale = (scale + 0.1).min(1.0);
            self.up_wait = 2.0;
        } else if ms < 17.4 && scale >= 1.0 {
            self.up_delay = 4.0;
        }
        scale = (scale * 10.0).round() / 10.0;
        if scale == self.scale {
            return None;
        }
        self.scale = scale;
        self.settle = 1.0;
        Some(scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_thresholds_and_recovery_are_hysteretic() {
        let mut d = DynamicResolution::new(true);
        for _ in 0..60 {
            assert!(d.observe(0.05).is_none());
        }
        let mut changes = Vec::new();
        for _ in 0..60 {
            if let Some(s) = d.observe(0.05) {
                changes.push(s);
            }
        }
        assert_eq!(changes, vec![0.6]);
        for _ in 0..100 {
            assert!(d.observe(0.016).is_none());
        }
        let mut last = 0.6;
        for _ in 0..2000 {
            if let Some(s) = d.observe(0.016) {
                assert!(s > last);
                last = s;
            }
        }
        assert_eq!(last, 1.0);
    }
    #[test]
    fn capture_and_invalid_timing_never_change_scale() {
        let mut d = DynamicResolution::new(false);
        for _ in 0..500 {
            assert!(d.observe(0.05).is_none());
        }
        let mut d = DynamicResolution::new(true);
        for t in [0.0, -1.0, 2.0, f32::NAN, f32::INFINITY] {
            assert!(d.observe(t).is_none());
        }
        assert_eq!(d.scale, 1.0);
    }
}
