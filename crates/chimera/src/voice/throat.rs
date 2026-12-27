//! Reduced, flow-driven supraglottal motion. Two thin constrictions above the
//! glottis load the same air column as the vocal folds. No sound is mixed in.
//!
//! Modes describe motor strategies, not measured tissue constants. See
//! docs/throat.md for the physiological observations and the limits of this model.

use crate::airway::network::{AirwayNetwork, Tube, tiny};
use crate::math::{TAU, clamp, exp, smoothstep};
use crate::physics::CM_H2O;

/// Which tissue is brought into the jet and how tightly it follows the vocal folds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ThroatMode {
    #[default]
    Off,
    Rasp,
    Undertone,
    Growl,
    Rattle,
    DeathGrowl,
}

/// Live performance controls. These are independent of the static ventricular
/// posture and the primary glottis's jitter, shimmer and period doubling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Throat {
    pub mode: ThroatMode,
    /// Adduction, 0 (bypass) to 1 (deepest excursion into the air stream).
    pub amount: f64,
    /// Stiffness adjustment, -1..1. Zero is the mode's nominal tuning.
    pub tuning: f64,
    /// Sensitivity to the glottal jet and neighbouring movements, 0..1.
    pub coupling: f64,
}

impl Default for Throat {
    fn default() -> Self {
        Self { mode: ThroatMode::Off, amount: 0.75, tuning: 0.0, coupling: 0.6 }
    }
}

/// Instantaneous normalized excursions into the airway, for displays and
/// measurement. These are model states, not lengths or areas in a human.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThroatState {
    pub false_folds: f64,
    pub aryepiglottic: f64,
    pub arytenoids: f64,
}

/// A 32 ms view at 8 kHz. Each frame contains the primary glottal area in
/// cm² followed by the three excursions above, in order. No audio samples.
pub const THROAT_FRAMES: usize = 256;

#[derive(Clone, Debug)]
struct Scope {
    history: Vec<[f32; 4]>,
    pos: usize,
    elapsed: f64,
    interval: f64,
}

impl Scope {
    fn sample(&mut self, area: f64, s: ThroatState) {
        self.elapsed += 1.0;
        if self.elapsed >= self.interval {
            self.elapsed -= self.interval;
            self.history[self.pos] = [area as f32, s.false_folds as f32, s.aryepiglottic as f32, s.arytenoids as f32];
            self.pos = (self.pos + 1) % THROAT_FRAMES;
        }
    }
}

// A dimensionless mass–spring mode. v is velocity per radian of free motion.
// Flow can overcome damping at small displacement. Tissue contact dissipates
// energy on larger excursions. The fluctuating jet both pushes the mass open
// and modulates stiffness, allowing entrainment at half the forcing rate.
#[derive(Clone, Debug, Default)]
struct Tissue {
    x: f64,
    v: f64,
}

impl Tissue {
    #[inline]
    fn advance(&mut self, w: f64, air: f64, jet: f64, push: f64, neighbour: f64) {
        let damping = 0.34 - air * (0.86 - 2.08 * self.x * self.x);
        let spring = (1.0 + jet) * self.x;
        self.v += w * (neighbour - spring - damping * self.v - push);
        self.x += w * self.v;
        tiny(&mut self.v);
        tiny(&mut self.x);
    }
}

#[derive(Clone, Debug)]
pub(super) struct ThroatModel {
    target: Throat,
    mode: ThroatMode,
    step: f64,
    slew: f64,
    amount: f64,
    tuning: f64,
    coupling: f64,
    flow: f64,
    folds: Tissue,
    rim: Tissue,
    rock: Tissue,
    lower: usize,
    upper: usize,
    scale: f64,
    pub state: ThroatState,
    scope: Scope,
}

impl ThroatModel {
    pub fn new(fs: f64, tube: Tube, scale: f64) -> Self {
        Self {
            target: Throat::default(),
            mode: ThroatMode::Off,
            step: TAU / fs,
            slew: 1.0 - exp(-1.0 / (fs * 0.005)),
            amount: 0.0,
            tuning: 0.0,
            coupling: 0.0,
            flow: 0.0,
            folds: Tissue::default(),
            rim: Tissue::default(),
            rock: Tissue::default(),
            // Roughly 1 cm and 2 cm from the glottis. At least 8 pharyngeal nodes.
            lower: tube.node((tube.n + 4) / 9),
            upper: tube.node((2 * tube.n + 4) / 9),
            scale,
            state: ThroatState::default(),
            scope: Scope { history: vec![[0.0; 4]; THROAT_FRAMES], pos: 0, elapsed: 0.0, interval: fs / 8000.0 },
        }
    }

    pub fn controls(&self) -> Throat {
        self.target
    }

    pub fn denormal_states(&self) -> usize {
        [self.amount, self.tuning, self.coupling, self.flow, self.folds.x, self.folds.v, self.rim.x, self.rim.v, self.rock.x, self.rock.v]
            .into_iter()
            .filter(|&x| crate::airway::network::is_denormal(x))
            .count()
    }

    /// Posture in cm, relative to the sung vowel. Approach from front to
    /// back for growl. Rattle narrows the pharynx without dropping the larynx.
    pub fn posture(&self, gate: f64) -> (f64, f64) {
        let d = self.amount * smoothstep(0.0, 0.25, gate);
        match self.mode {
            ThroatMode::Growl | ThroatMode::DeathGrowl => (-0.42 * d, -0.70 * d),
            ThroatMode::Rattle => (-0.30 * d, 0.0),
            _ => (0.0, 0.0),
        }
    }

    // One possible strategy for an unpitched growl. Ease the vocal folds
    // apart so the existing glottis stops pulsing and the upper tissue can
    // continue on the outgoing breath. This is a synthesis choice: the
    // singer's glottis was hidden in the high-speed recording.
    fn release(&self) -> f64 {
        if self.mode == ThroatMode::DeathGrowl { smoothstep(0.30, 0.97, self.amount) } else { 0.0 }
    }

    pub fn extra_abduction(&self) -> f64 {
        0.22 * self.scale * self.scale * self.release()
    }

    pub fn trace(&self, out: &mut [[f32; 4]; THROAT_FRAMES]) {
        let (past, recent) = self.scope.history.split_at(self.scope.pos);
        out[..recent.len()].copy_from_slice(recent);
        out[recent.len()..].copy_from_slice(past);
    }

    pub fn set(&mut self, mut next: Throat) {
        if !next.amount.is_finite() || !next.tuning.is_finite() || !next.coupling.is_finite() {
            next = Throat::default();
        }
        next.amount = clamp(next.amount, 0.0, 1.0);
        next.tuning = clamp(next.tuning, -1.0, 1.0);
        next.coupling = clamp(next.coupling, 0.0, 1.0);
        tiny(&mut next.amount);
        tiny(&mut next.tuning);
        tiny(&mut next.coupling);
        self.target = next;
    }

    #[inline]
    pub fn active(&self) -> bool {
        self.mode != ThroatMode::Off || (self.target.mode != ThroatMode::Off && self.target.amount > 0.0)
    }

    // Return two (node, inverse aperture in cm⁻²) pairs to the fluid solver.
    #[inline]
    pub fn advance(&mut self, net: &AirwayNetwork, glottis: usize, area: f64, f0: f64, voicing: f64) -> [(usize, f64); 2] {
        use ThroatMode::*;
        let t = self.target;
        // Change the selected tissue only when released. All edits are
        // slewed in simulation time, independently of render block boundaries.
        if self.mode != t.mode || t.amount == 0.0 {
            self.amount *= 1.0 - 3.0 * self.slew;
            if self.amount < 0.001 {
                self.mode = if t.amount > 0.0 { t.mode } else { Off };
                self.amount = 0.0;
                self.flow = 0.0;
                self.folds = Tissue::default();
                self.rim = Tissue::default();
                self.rock = Tissue::default();
                self.scope.history.fill([0.0; 4]);
                self.scope.elapsed = 0.0;
                self.tuning = t.tuning;
                self.coupling = t.coupling;
            }
        } else {
            self.amount += self.slew * (t.amount - self.amount);
            self.tuning += self.slew * (t.tuning - self.tuning);
            self.coupling += self.slew * (t.coupling - self.coupling);
            tiny(&mut self.amount);
            tiny(&mut self.tuning);
            tiny(&mut self.coupling);
        }
        // One sample of acoustic feedback. Reverse flow cannot start the motion.
        let scale2 = self.scale * self.scale;
        let u = clamp(net.u[glottis] / scale2, 0.0, 1800.0);
        self.flow += self.slew * (u - self.flow);
        tiny(&mut self.flow);
        let air = smoothstep(8.0, 70.0, self.flow) * (voicing + self.release() * (1.0 - voicing));
        let jet = clamp((u - self.flow) / (self.flow + 45.0), -1.0, 1.5);
        let pressure = |k: usize| clamp((net.p[k] - net.p[k + 1]) / (8.0 * CM_H2O), -1.0, 1.0);
        let link = self.coupling;
        let rate = self.step * (1.0 + 0.22 * self.tuning);
        let f = clamp(f0, 48.0, 520.0);
        // f₀ is the primary fold rate, never replaced by a divided audio signal.
        // The entry rim and rocking arytenoids have slower, more independent modes.
        let (ff, rim, rock, low, edge, back) = match self.mode {
            Off => (f, 90.0, 70.0, 0.0, 0.0, 0.0),
            // A stiffer adducted pair can follow the main pulse. The more
            // compliant strategy favours the interval of two glottal cycles.
            Rasp => (f * 0.58, 95.0, 72.0, 1.0, 0.0, 0.0),
            Undertone => (f * 0.5, 95.0, 72.0, 1.0, 0.0, 0.0),
            Growl => (f * 0.97, 75.0, 77.0, 0.0, 1.0, 0.72),
            Rattle => (f, 123.0, 73.0, 0.12, 0.36, 1.0),
            DeathGrowl => (121.0, 89.0, 62.0, 0.85, 1.0, 1.0),
        };
        let (x, y, z) = (self.folds.x, self.rim.x, self.rock.x);
        let pump = jet * air * link;
        let p = pressure(self.lower);
        let q = pressure(self.upper);
        if low > 0.0 {
            // In a light rasp the forced movement at the primary note can
            // dominate the weak alternate-cycle motion of the same folds.
            if self.mode == Rasp {
                let drive = 0.40 - 0.07 * smoothstep(205.0, 305.0, f);
                self.folds.advance(rate * ff, drive * air, 0.55 * pump, 0.93 * pump + 0.18 * p, 0.0);
            } else {
                self.folds.advance(rate * ff, air, 0.68 * pump, 0.16 * pump + 0.12 * p, 0.06 * link * edge * (y - x));
            }
        }
        if edge > 0.0 {
            // A soft stop when the epiglottic side and the arytenoids
            // meet. The reaction pushes both outward. This can disturb
            // successive cycles even when the main vocal folds are open.
            let opposed = self.amount * air * (edge * (0.5 + 0.47 * y) + back * (0.5 + 0.47 * z));
            let overlap = clamp(opposed - (1.20 - 0.45 * self.release()), 0.0, 0.8);
            let contact = 24.0 * overlap * overlap;
            let front = link * (0.10 * low * (x - y) + 0.22 * back * (z - y));
            let rear = 0.19 * link * edge * (y - z);
            self.rim.advance(rate * rim, air, 0.25 * pump, 0.11 * pump + 0.24 * q + contact, front);
            self.rock.advance(rate * rock, air, 0.12 * pump, 0.04 * pump + 0.20 * q + contact, rear);
        }
        // The two upper movements share one aperture. The reciprocal-area
        // curve leaves a finite chink even on contact. When the aperture is
        // wider than the existing lumen, the existing geometry wins.
        let depth = self.amount * air;
        let close = |x: f64| depth * clamp(0.50 + 0.47 * x, 0.0, 1.0);
        self.state = ThroatState {
            false_folds: low * close(self.folds.x),
            aryepiglottic: edge * close(self.rim.x),
            arytenoids: back * close(self.rock.x),
        };
        self.scope.sample(area, self.state);
        let a = self.state.false_folds;
        let b = self.state.aryepiglottic + self.state.arytenoids * (1.0 - self.state.aryepiglottic);
        let aperture = |c: f64| (4.0 * c + 75.0 * c * c * c) / scale2;
        [(self.lower, aperture(a)), (self.upper, aperture(b))]
    }
}
