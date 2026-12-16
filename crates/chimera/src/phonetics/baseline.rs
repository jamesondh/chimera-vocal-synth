//! Declarative per-feature baseline for language front ends.
//!
//! By default the shared planner and duration rules (`planner.rs`, `durations.rs`) keep English's
//! defaults whenever a [`Segment`] or [`Syllable`] leaves a field unset. Front ends for other
//! languages can start from [`FrontEndBaseline::english`] and opt out of individual English
//! defaults selectively, or start from [`FrontEndBaseline::neutral`] to opt out of all of them at
//! once and build from a clean slate.
//!
//! Because every option is stamped onto the emitted [`Segment`] / [`Syllable`] values, English
//! stays bit-for-bit unchanged and mixed-language lines continue working seamlessly.

use crate::anatomy::human::{ArticKey, BodyMix};
use crate::math::js_max;

use super::inventory::{Manner, Voicing, phoneme};
use super::planner::offglide;
use super::{OralEnvelope, Segment, Syllable};

/// Floor (s) applied to positive finite [`QuantityDurations`] values so invalid inputs cannot
/// produce zero or negative segment spans.
const MIN_QUANTITY_DUR: f64 = 0.005;

fn finite_dur(d: f64) -> Option<f64> {
    d.is_finite().then(|| js_max(MIN_QUANTITY_DUR, d))
}

/// How a front end handles voiceless stops and affricates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum StopAspiration {
    /// Leave `aspirated`, `vot`, and `short_ramp` unset so the planner applies English's rules
    /// (stress/onset aspiration, 50 ms default VOT, 45 ms closing ramp).
    #[default]
    EnglishDefault,
    /// Explicitly control voiceless stop/affricate aspiration and voice onset time.
    Explicit {
        aspirated: bool,
        vot: Option<f64>,
        short_ramp: bool,
    },
}

/// Direct phonemic spoken durations (s), stamped onto [`Segment::dur`] so `durations.rs` bypasses
/// Klatt's English rules (clause-final lengthening, unstressed reduction, pre-voicing rules).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuantityDurations {
    pub short_vowel: f64,
    pub long_vowel: f64,
    pub diphthong: f64,
    pub short_consonant: f64,
    pub geminate_consonant: f64,
}

impl QuantityDurations {
    /// Balanced phonemic starting point for syllable-timed / quantity languages.
    pub const fn neutral() -> Self {
        Self {
            short_vowel: 0.085,
            long_vowel: 0.190,
            diphthong: 0.165,
            short_consonant: 0.055,
            geminate_consonant: 0.145,
        }
    }
}

/// How a front end supplies spoken segment durations.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum DurationPolicy {
    /// Leave [`Segment::dur`] unset so `durations.rs` applies Klatt's English rules.
    #[default]
    KlattEnglish,
    /// Emit explicit phonemic durations via [`Segment::dur`], bypassing Klatt completely.
    Quantity(QuantityDurations),
}

/// Optional singing defaults stamped onto emitted [`Syllable`] values.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SungDefaults {
    /// Share of a sung diphthong spent on its second target (`Syllable::offglide_share`);
    /// `None` keeps English's `0.20` hold-then-glide default.
    pub offglide_share: Option<f64>,
    pub voice_lag: Option<f64>,
    pub onset_share: Option<f64>,
    pub closing: Option<f64>,
    pub nasal_lead: Option<f64>,
}

/// Declarative per-feature baseline for a language front end.
///
/// Every feature defaults to English's existing behaviour under [`FrontEndBaseline::english`] and
/// opts into a neutral, language-agnostic default under [`FrontEndBaseline::neutral`]. Individual
/// features can be toggled independently with the `with_*` builders.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrontEndBaseline {
    pub stop_aspiration: StopAspiration,
    pub oral_envelope: Option<OralEnvelope>,
    pub alveolar_fronting: Option<bool>,
    pub nasal_anticipation: Option<bool>,
    pub spoken_durations: DurationPolicy,
    pub spoken_offglide_share: Option<f64>,
    pub sung: SungDefaults,
}

impl FrontEndBaseline {
    /// All features left at the planner's existing English defaults (`None` / `EnglishDefault` /
    /// `KlattEnglish`). Emitted segments and syllables match `Segment::new` / `Syllable::default`.
    pub const fn english() -> Self {
        Self {
            stop_aspiration: StopAspiration::EnglishDefault,
            oral_envelope: None,
            alveolar_fronting: None,
            nasal_anticipation: None,
            spoken_durations: DurationPolicy::KlattEnglish,
            spoken_offglide_share: None,
            sung: SungDefaults {
                offglide_share: None,
                voice_lag: None,
                onset_share: None,
                closing: None,
                nasal_lead: None,
            },
        }
    }

    /// Clean-slate baseline opting out of all currently mandated English defaults:
    /// - plain unaspirated voiceless stops,
    /// - crisp consonant oral envelope (`OralEnvelope::neutral()`),
    /// - no automatic English alveolar tongue-body fronting,
    /// - segment-aligned nasal velum without English anticipatory vowel nasalization,
    /// - direct phonemic spoken durations bypassing Klatt's English rules,
    /// - balanced `0.50` diphthong split in both speech and singing.
    pub const fn neutral() -> Self {
        Self {
            stop_aspiration: StopAspiration::Explicit {
                aspirated: false,
                vot: None,
                short_ramp: false,
            },
            oral_envelope: Some(OralEnvelope::neutral()),
            alveolar_fronting: Some(false),
            nasal_anticipation: Some(false),
            spoken_durations: DurationPolicy::Quantity(QuantityDurations::neutral()),
            spoken_offglide_share: Some(0.50),
            sung: SungDefaults {
                offglide_share: Some(0.50),
                voice_lag: None,
                onset_share: None,
                closing: None,
                nasal_lead: None,
            },
        }
    }

    pub const fn with_stop_aspiration(mut self, stop_aspiration: StopAspiration) -> Self {
        self.stop_aspiration = stop_aspiration;
        self
    }

    pub const fn with_oral_envelope(mut self, oral_envelope: Option<OralEnvelope>) -> Self {
        self.oral_envelope = oral_envelope;
        self
    }

    pub const fn with_alveolar_fronting(mut self, alveolar_fronting: Option<bool>) -> Self {
        self.alveolar_fronting = alveolar_fronting;
        self
    }

    pub const fn with_nasal_anticipation(mut self, nasal_anticipation: Option<bool>) -> Self {
        self.nasal_anticipation = nasal_anticipation;
        self
    }

    pub const fn with_spoken_durations(mut self, spoken_durations: DurationPolicy) -> Self {
        self.spoken_durations = spoken_durations;
        self
    }

    pub const fn with_spoken_offglide_share(mut self, share: Option<f64>) -> Self {
        self.spoken_offglide_share = share;
        self
    }

    pub const fn with_sung(mut self, sung: SungDefaults) -> Self {
        self.sung = sung;
        self
    }

    /// Build a spoken monophthong vowel segment using this baseline's duration policy.
    pub fn vowel(&self, ipa: &str, long: bool) -> Segment {
        let mut seg = Segment::new(ipa);
        if let DurationPolicy::Quantity(q) = self.spoken_durations {
            seg.dur = finite_dur(if long { q.long_vowel } else { q.short_vowel });
        }
        seg
    }

    /// Build a spoken diphthong segment using this baseline's duration policy and off-glide share.
    ///
    /// Default `spoken_offglide_share` is only stamped on falling/opening diphthongs (where
    /// `offglide(ipa).is_some()`, leaving rising medial glides like Mandarin `ua` at their 30/70
    /// split unless `share_override` is explicitly given).
    pub fn diphthong(&self, ipa: &str, share_override: Option<f64>) -> Segment {
        let mut seg = Segment::new(ipa);
        if let DurationPolicy::Quantity(q) = self.spoken_durations {
            seg.dur = finite_dur(q.diphthong);
        }
        seg.offglide_share = share_override.or_else(|| offglide(ipa).and(self.spoken_offglide_share));
        seg
    }

    /// Build a spoken consonant segment with this baseline's consonant and duration settings.
    pub fn consonant(&self, ipa: &str, geminate: bool) -> Segment {
        let mut seg = Segment::new(ipa);
        self.apply_consonant(&mut seg, Some(geminate));
        seg
    }

    /// Build a sung nucleus vowel segment (leaves `dur` unset so melody note lengths govern it).
    pub fn sung_vowel(&self, ipa: &str) -> Segment {
        Segment::new(ipa)
    }

    /// Build a sung consonant segment with this baseline's consonant settings. Leaves `dur` unset
    /// unless `dur_override` is given so `sing.rs` applies its normal sung consonant scaling.
    pub fn sung_consonant(&self, ipa: &str, dur_override: Option<f64>) -> Segment {
        let mut seg = Segment::new(ipa);
        seg.dur = dur_override;
        self.apply_consonant(&mut seg, None);
        seg
    }

    /// Stamp this baseline's consonant defaults onto `seg` without overwriting fields already set
    /// by the caller (including merging unset sub-fields of a pre-populated [`OralEnvelope`]).
    /// Pass `spoken_geminate = Some(bool)` for spoken segments or `None` for sung segments.
    pub fn apply_consonant(&self, seg: &mut Segment, spoken_geminate: Option<bool>) {
        let Some(def) = phoneme(&seg.ipa, BodyMix::MALE) else { return };
        if def.manner == Manner::Vowel {
            return;
        }
        if let (Some(geminate), DurationPolicy::Quantity(q)) = (spoken_geminate, self.spoken_durations)
            && seg.dur.is_none()
        {
            // Keep taps (ɾ, ɽ) at their brief ballistic duration unless explicitly geminated.
            if def.manner == Manner::Tap && !geminate {
                seg.dur = finite_dur(def.dur);
            } else {
                seg.dur = finite_dur(if geminate { q.geminate_consonant } else { q.short_consonant });
            }
        }
        if def.voicing == Voicing::Voiceless
            && matches!(def.manner, Manner::Stop | Manner::Affricate)
            && seg.aspirated.is_none()
            && seg.vot.is_none()
            && let StopAspiration::Explicit { aspirated, vot, short_ramp } = self.stop_aspiration
        {
            // Plain unaspirated voiceless affricates already use `affricate_folds` (full 0.36
            // abduction for the frication, closing cleanly at t1) when aspirated/vot are None.
            if !(def.manner == Manner::Affricate && !aspirated && vot.is_none()) {
                seg.aspirated = Some(aspirated);
                if aspirated {
                    seg.vot = vot;
                    if seg.short_ramp.is_none() && short_ramp {
                        seg.short_ramp = Some(true);
                    }
                }
            }
        }
        if !matches!(def.manner, Manner::Glottal | Manner::Trill)
            && let Some(mut env) = self.oral_envelope
        {
            // Taps rely on their fast ballistic speed (2.8); don't slow them down via baseline speed.
            if def.manner == Manner::Tap {
                env.speed = None;
            }
            if env != OralEnvelope::default() {
                seg.oral_envelope = Some(match seg.oral_envelope {
                    Some(existing) => existing.or(env),
                    None => env,
                });
            }
        }
        if def.place == "alveolar"
            && def.targets.get(ArticKey::TbX).is_none()
            && matches!(def.manner, Manner::Stop | Manner::Nasal | Manner::Fricative | Manner::Affricate | Manner::Tap)
            && seg.alveolar_fronting.is_none()
        {
            seg.alveolar_fronting = self.alveolar_fronting;
        }
        if def.nasal == Some(true) && seg.nasal_anticipation.is_none() {
            seg.nasal_anticipation = self.nasal_anticipation;
        }
    }

    /// Build a sung [`Syllable`] and stamp this baseline's [`SungDefaults`] onto unset fields.
    /// `offglide_share` is only stamped when the nucleus has a falling/opening off-glide.
    pub fn syllable(&self, text: impl Into<String>, onset: Vec<Segment>, nucleus: Segment, coda: Vec<Segment>) -> Syllable {
        let mut syl = Syllable {
            text: text.into(),
            onset,
            nucleus,
            coda,
            ..Default::default()
        };
        self.apply_syllable(&mut syl);
        syl
    }

    /// Stamp this baseline's [`SungDefaults`] onto unset fields of `syl`.
    pub fn apply_syllable(&self, syl: &mut Syllable) {
        if syl.offglide_share.is_none() && offglide(&syl.nucleus.ipa).is_some() {
            syl.offglide_share = self.sung.offglide_share;
        }
        if syl.voice_lag.is_none() {
            syl.voice_lag = self.sung.voice_lag;
        }
        if syl.onset_share.is_none() {
            syl.onset_share = self.sung.onset_share;
        }
        if syl.closing.is_none() {
            syl.closing = self.sung.closing;
        }
        if syl.nasal_lead.is_none() {
            syl.nasal_lead = self.sung.nasal_lead;
        }
    }
}
