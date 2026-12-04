//! Native Hound ranged-volley chaining and reposition intent.
//! Does not own attack timers or tokens: those remain on the Enemy and mission.
use super::attack_cycle::random_fraction;

/// The reference permits one extra four-shot volley with 40% probability.
pub const FOLLOWUP_CHANCE: f32 = 0.4;

/// State for one Hound between independently telegraphed ranged bursts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HoundVolley {
    pending_followup: bool,
    firing_followup: bool,
}
impl HoundVolley {
    /// Whether the Hound should hold a clear gunfighting lane during its cooldown.
    pub const fn holding_for_followup(&self) -> bool {
        self.pending_followup
    }

    /// After acquiring a fresh combat token and finishing a new warning,
    /// mark the second burst as the final burst in this engagement.
    pub fn started_burst(&mut self) {
        if self.pending_followup {
            self.pending_followup = false;
            self.firing_followup = true;
        }
    }

    /// Return true if a complete sequence should request a new firing position.
    /// The seed is shared with the native actor's existing combat RNG.
    pub fn completed_burst(&mut self, rng: &mut u32) -> bool {
        if self.firing_followup {
            self.firing_followup = false;
            self.pending_followup = false;
            true
        } else if random_fraction(rng) < FOLLOWUP_CHANCE {
            self.pending_followup = true;
            false
        } else {
            true
        }
    }

    /// Sight loss, cover, melee, death or disable voids a deferred second burst.
    pub fn interrupt(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_optional_second_volley_is_bounded_to_one_followup() {
        assert_eq!(FOLLOWUP_CHANCE, 0.4);
        let mut rng = 9001;
        let mut first_double = None;
        let mut first_single = None;
        for seed in 1..200 {
            rng ^= seed;
            let mut volley = HoundVolley::default();
            if !volley.completed_burst(&mut rng) {
                first_double = Some(volley);
            } else {
                first_single = Some(volley);
            }
            if first_double.is_some() && first_single.is_some() {
                break;
            }
        }
        let mut double = first_double.expect("some first volleys schedule second");
        assert!(double.holding_for_followup());
        double.started_burst();
        assert!(!double.holding_for_followup());
        assert!(double.completed_burst(&mut rng));
        let single = first_single.expect("some first volleys reposition");
        assert!(!single.holding_for_followup());
    }

    #[test]
    fn seed_controls_reproducible_chaining_and_cancellation() {
        let run = || {
            let mut rng = 9001;
            let mut outcomes = Vec::new();
            for _ in 0..400 {
                let mut volley = HoundVolley::default();
                let relocate = volley.completed_burst(&mut rng);
                outcomes.push(relocate);
                if !relocate {
                    volley.started_burst();
                    assert!(volley.completed_burst(&mut rng));
                }
                volley.interrupt();
                assert_eq!(volley, HoundVolley::default());
            }
            outcomes
        };
        assert_eq!(run(), run());
        let scheduled = run().iter().filter(|&&relocate| !relocate).count();
        assert!(
            (105..=200).contains(&scheduled),
            "source 40% chance should be reflected over seeded samples: {scheduled}"
        );
    }

    #[test]
    fn pending_second_burst_is_voided_by_interruption() {
        let mut volley = HoundVolley::default();
        let mut rng = 1;
        for _ in 0..100 {
            volley.interrupt();
            if !volley.completed_burst(&mut rng) {
                break;
            }
        }
        assert!(volley.holding_for_followup());
        volley.interrupt();
        assert_eq!(volley, HoundVolley::default());
    }
}
