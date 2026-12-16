use chimera::anatomy::human::{ArticKey, BODY_MALE, BodyMix};
use chimera::control::score::ControlKey;
use chimera::phonetics::planner::{PlanOptions, plan_utterance};
use chimera::phonetics::sing::{LiveNoteOn, LiveSyllable, SongOptions, SungNote, plan_note_off_into, plan_note_on_into, plan_song};
use chimera::phonetics::{
    DurationPolicy, FrontEndBaseline, OralEnvelope, QuantityDurations, Segment, StopAspiration, SungDefaults,
};
use chimera::voice::human_voice::{HumanVoice, oversample_for};

fn opts() -> PlanOptions {
    PlanOptions { body: BodyMix::MALE, t0: 0.0, ..Default::default() }
}

fn song_opts() -> SongOptions {
    SongOptions { body: BodyMix::MALE, bpm: 120.0, t0: 0.3, vibrato: 0.0 }
}

#[test]
fn english_baseline_matches_raw_segments_and_syllables() {
    let en = FrontEndBaseline::english();
    assert_eq!(en.vowel("ɑ", false), Segment::new("ɑ"));
    assert_eq!(en.vowel("ɑ", true), Segment::new("ɑ"));
    assert_eq!(en.diphthong("aɪ", None), Segment::new("aɪ"));
    assert_eq!(en.consonant("t", false), Segment::new("t"));
    assert_eq!(en.consonant("n", false), Segment::new("n"));
    assert_eq!(en.consonant("l", false), Segment::new("l"));

    let syl = en.syllable("la", vec![en.sung_consonant("l", None)], en.sung_vowel("ɑ"), vec![]);
    assert_eq!(syl.offglide_share, None);
    assert_eq!(syl.voice_lag, None);
    assert_eq!(syl.onset_share, None);
    assert_eq!(syl.closing, None);
    assert_eq!(syl.nasal_lead, None);
}

#[test]
fn oral_envelope_selectively_overrides_ramps_speed_and_release_hold() {
    let base_segs = vec![Segment::new("l"), Segment::new("ɑ")];
    let base_plan = plan_utterance(&base_segs, &opts());
    let base_l = base_plan
        .gestures
        .iter()
        .find(|g| g.label_str() == "l" && g.targets.has(ArticKey::TtY))
        .expect("default l dominant gesture");
    assert!((base_l.ramp_in - 0.03).abs() < 1e-9);
    assert!((base_l.ramp_out - 0.018).abs() < 1e-9);
    assert!((base_l.speed.unwrap() - 1.3).abs() < 1e-9);
    assert!((base_l.release_hold.unwrap() - 0.045).abs() < 1e-9);

    // Partial override: only release_hold changes, ramps and speed keep English defaults.
    let partial = FrontEndBaseline::english().with_oral_envelope(Some(OralEnvelope {
        release_hold: Some(0.0),
        ..Default::default()
    }));
    let p_segs = vec![partial.consonant("l", false), partial.vowel("ɑ", false)];
    let p_plan = plan_utterance(&p_segs, &opts());
    let p_l = p_plan
        .gestures
        .iter()
        .find(|g| g.label_str() == "l" && g.targets.has(ArticKey::TtY))
        .expect("partial-override l gesture");
    assert!((p_l.ramp_in - 0.03).abs() < 1e-9);
    assert!((p_l.ramp_out - 0.018).abs() < 1e-9);
    assert!((p_l.speed.unwrap() - 1.3).abs() < 1e-9);
    assert!((p_l.release_hold.unwrap() - 0.0).abs() < 1e-9);

    // Full neutral envelope across Speak, Sing, and Live notes.
    let neutral = FrontEndBaseline::neutral();
    let n_segs = vec![neutral.consonant("l", false), neutral.vowel("ɑ", false)];
    let n_plan = plan_utterance(&n_segs, &opts());
    let n_l = n_plan
        .gestures
        .iter()
        .find(|g| g.label_str() == "l" && g.targets.has(ArticKey::TtY))
        .expect("neutral l gesture");
    assert!((n_l.ramp_in - 0.015).abs() < 1e-9);
    assert!((n_l.ramp_out - 0.015).abs() < 1e-9);
    assert!((n_l.speed.unwrap() - 2.0).abs() < 1e-9);
    assert!((n_l.release_hold.unwrap() - 0.0).abs() < 1e-9);

    // Sing (`plan_song`) propagates oral_envelope.
    let syl = neutral.syllable("la", vec![neutral.sung_consonant("l", None)], neutral.sung_vowel("ɑ"), vec![]);
    let song = plan_song(&[SungNote { midi: 60.0, beats: 1.0, syl: syl.clone() }], &song_opts());
    let s_l = song
        .gestures
        .iter()
        .find(|g| g.label_str() == "l" && g.targets.has(ArticKey::TtY))
        .expect("sung neutral l gesture");
    assert!(s_l.t0.is_finite() && s_l.t1.is_finite());
    assert!((s_l.ramp_in - 0.015).abs() < 1e-9);
    assert!((s_l.release_hold.unwrap() - 0.0).abs() < 1e-9);

    // Live note (`plan_note_on_into`) propagates oral_envelope.
    let live_syl = LiveSyllable::from(&syl);
    let mut live_out = Vec::with_capacity(64);
    plan_note_on_into(&live_syl, 60.0, &LiveNoteOn { body: BodyMix::MALE, vibrato: 0.0, tag: 1.0, legato_from: None }, &mut live_out);
    let live_l = live_out
        .iter()
        .find(|g| g.label_str() == "l" && g.targets.has(ArticKey::TtY))
        .expect("live neutral l gesture");
    assert!((live_l.ramp_in - 0.015).abs() < 1e-9);
    assert!((live_l.speed.unwrap() - 2.0).abs() < 1e-9);
    assert!((live_l.release_hold.unwrap() - 0.0).abs() < 1e-9);
}

#[test]
fn alveolar_fronting_opt_out_removes_automatic_tbx_tby_gesture() {
    let has_fronting = |gs: &[chimera::control::score::Gesture], label: &str| {
        gs.iter().any(|g| g.label_str() == label && g.targets.has(ArticKey::TbX) && (g.strength - 1.2).abs() < 1e-9)
    };

    // Default English alveolar /n/ emits the automatic TbX=3.2, TbY=7.4 fronting gesture.
    let en_plan = plan_utterance(&[Segment::new("n"), Segment::new("u")], &opts());
    assert!(has_fronting(&en_plan.gestures, "n"));

    // Selectively opting out removes it in Speak, Sing, and Live notes.
    let no_front = FrontEndBaseline::english().with_alveolar_fronting(Some(false));
    let n_seg = no_front.consonant("n", false);
    assert_eq!(n_seg.alveolar_fronting, Some(false));
    // Non-alveolar consonants do not get cluttered with alveolar_fronting.
    assert_eq!(no_front.consonant("m", false).alveolar_fronting, None);

    let nf_plan = plan_utterance(&[n_seg.clone(), no_front.vowel("u", false)], &opts());
    assert!(!has_fronting(&nf_plan.gestures, "n"));

    let syl = no_front.syllable("nu", vec![no_front.sung_consonant("n", None)], no_front.sung_vowel("u"), vec![]);
    let song = plan_song(&[SungNote { midi: 60.0, beats: 1.0, syl: syl.clone() }], &song_opts());
    assert!(!has_fronting(&song.gestures, "n"));

    let live_syl = LiveSyllable::from(&syl);
    let mut live_out = Vec::with_capacity(64);
    plan_note_on_into(&live_syl, 60.0, &LiveNoteOn { body: BodyMix::MALE, vibrato: 0.0, tag: 1.0, legato_from: None }, &mut live_out);
    assert!(!has_fronting(&live_out, "n"));
}

#[test]
fn nasal_anticipation_opt_out_aligns_velum_to_segment_span() {
    let make = |anticipate: Option<bool>| {
        let mut n = Segment::new("n");
        n.dur = Some(0.08);
        n.nasal_anticipation = anticipate;
        let mut a = Segment::new("ɑ");
        a.dur = Some(0.10);
        let mut d = Segment::new("d");
        d.dur = Some(0.08);
        plan_utterance(&[a, n, d], &opts())
    };

    let en = make(None);
    let en_n = en.segments.iter().find(|s| s.ipa == "n").unwrap();
    let en_v = en.gestures.iter().find(|g| g.label_str() == "velum").unwrap();
    assert!((en_v.t0 - (en_n.t0 - 0.02)).abs() < 1e-9);
    assert!((en_v.t1 - (en_n.t1 - 0.005)).abs() < 1e-9); // Beddor before voiced stop
    assert!((en_v.ramp_in - 0.05).abs() < 1e-9);

    let tight = make(Some(false));
    let t_n = tight.segments.iter().find(|s| s.ipa == "n").unwrap();
    let t_v = tight.gestures.iter().find(|g| g.label_str() == "velum").unwrap();
    assert!((t_v.t0 - t_n.t0).abs() < 1e-9);
    assert!((t_v.t1 - (t_n.t1 - 0.015)).abs() < 1e-9);
    assert!((t_v.ramp_in - 0.02).abs() < 1e-9);
    assert!((t_v.ramp_out - 0.02).abs() < 1e-9);

    // Also verify Live notes propagate nasal_anticipation: Some(false).
    let no_ant = FrontEndBaseline::english().with_nasal_anticipation(Some(false));
    let syl = no_ant.syllable("na", vec![no_ant.sung_consonant("n", Some(0.08))], no_ant.sung_vowel("ɑ"), vec![]);
    let live_syl = LiveSyllable::from(&syl);
    let mut live_out = Vec::with_capacity(64);
    plan_note_on_into(&live_syl, 60.0, &LiveNoteOn { body: BodyMix::MALE, vibrato: 0.0, tag: 1.0, legato_from: None }, &mut live_out);
    let live_v = live_out.iter().find(|g| g.label_str() == "velum").unwrap();
    assert!((live_v.ramp_in - 0.02).abs() < 1e-9);
    assert!((live_v.ramp_out - 0.02).abs() < 1e-9);
}

#[test]
fn spoken_offglide_share_overrides_diphthong_split() {
    let mut def = Segment::new("aɪ");
    def.dur = Some(0.20);
    let def_plan = plan_utterance(&[def], &opts());
    assert_eq!(def_plan.segments.len(), 2);
    assert!((def_plan.segments[0].t1 - def_plan.segments[0].t0 - 0.11).abs() < 1e-9);
    assert!((def_plan.segments[1].t1 - def_plan.segments[1].t0 - 0.09).abs() < 1e-9);

    let custom = FrontEndBaseline::english()
        .with_spoken_durations(DurationPolicy::Quantity(QuantityDurations { diphthong: 0.20, ..QuantityDurations::neutral() }))
        .with_spoken_offglide_share(Some(0.60));
    let plan = plan_utterance(&[custom.diphthong("aɪ", None)], &opts());
    assert_eq!(plan.segments.len(), 2);
    assert!((plan.segments[0].t1 - plan.segments[0].t0 - 0.08).abs() < 1e-9);
    assert!((plan.segments[1].t1 - plan.segments[1].t0 - 0.12).abs() < 1e-9);
}

#[test]
fn quantity_durations_bypass_klatt_english_rules() {
    let q = QuantityDurations {
        short_vowel: 0.080,
        long_vowel: 0.190,
        diphthong: 0.160,
        short_consonant: 0.050,
        geminate_consonant: 0.140,
    };
    let b = FrontEndBaseline::neutral().with_spoken_durations(DurationPolicy::Quantity(q));

    // Compare short vowel before voiceless stop vs before voiced fricative in phrase-final position:
    // Klatt lengthens before voiced fricatives (×1.6) and phrase-finally (×1.4); Quantity does not.
    let p_bat = plan_utterance(&[b.consonant("p", false), b.vowel("ɑ", false), b.consonant("t", false)], &opts());
    let p_baz = plan_utterance(&[b.consonant("p", false), b.vowel("ɑ", false), b.consonant("z", false)], &opts());
    let d_bat = p_bat.segments[1].t1 - p_bat.segments[1].t0;
    let d_baz = p_baz.segments[1].t1 - p_baz.segments[1].t0;
    assert!((d_bat - 0.080).abs() < 1e-9);
    assert!((d_baz - 0.080).abs() < 1e-9);

    // Long vowel and geminate consonant preserve exact phonemic targets.
    let p_long = plan_utterance(&[b.consonant("t", true), b.vowel("ɑ", true)], &opts());
    assert!((p_long.segments[0].t1 - p_long.segments[0].t0 - 0.140).abs() < 1e-9);
    assert!((p_long.segments[1].t1 - p_long.segments[1].t0 - 0.190).abs() < 1e-9);
}

#[test]
fn selective_composition_and_mixed_language_isolation() {
    let custom = FrontEndBaseline::neutral()
        .with_stop_aspiration(StopAspiration::Explicit { aspirated: true, vot: Some(0.012), short_ramp: true })
        .with_sung(SungDefaults { offglide_share: Some(0.60), voice_lag: Some(0.02), ..Default::default() });

    let p = custom.consonant("p", false);
    assert_eq!(p.aspirated, Some(true));
    assert_eq!(p.vot, Some(0.012));
    assert_eq!(p.short_ramp, Some(true));

    // Caller's explicit override is preserved by apply_consonant.
    let mut manual = Segment::new("p");
    manual.aspirated = Some(false);
    custom.apply_consonant(&mut manual, Some(false));
    assert_eq!(manual.aspirated, Some(false));
    assert_eq!(manual.vot, None);
    assert_eq!(manual.short_ramp, None);

    // Mixed-language song: English syllable followed by neutral syllable.
    let en = FrontEndBaseline::english();
    let en_syl = en.syllable("ta", vec![en.sung_consonant("t", None)], en.sung_vowel("ɑ"), vec![]);
    let nu_syl = custom.syllable("tie", vec![custom.sung_consonant("n", None)], custom.sung_vowel("ie"), vec![]);
    assert_eq!(nu_syl.offglide_share, Some(0.60));
    assert_eq!(nu_syl.voice_lag, Some(0.02));
    // Monophthong syllable does not receive offglide_share.
    let mono_syl = custom.syllable("na", vec![custom.sung_consonant("n", None)], custom.sung_vowel("ɑ"), vec![]);
    assert_eq!(mono_syl.offglide_share, None);

    let song = plan_song(
        &[
            SungNote { midi: 60.0, beats: 1.0, syl: en_syl },
            SungNote { midi: 62.0, beats: 1.0, syl: nu_syl },
        ],
        &song_opts(),
    );
    // English /t/ still has English's alveolar fronting (strength 1.2) and 45 ms release hold.
    let en_t_dom = song.gestures.iter().find(|g| g.label_str() == "t" && g.targets.has(ArticKey::TtY)).unwrap();
    assert!((en_t_dom.release_hold.unwrap() - 0.045).abs() < 1e-9);
    assert!(song.gestures.iter().any(|g| g.label_str() == "t" && g.targets.has(ArticKey::TbX) && (g.strength - 1.2).abs() < 1e-9));
    // Neutral /n/ on the next note has neither alveolar fronting nor English 45 ms release hold.
    let nu_n_dom = song.gestures.iter().find(|g| g.label_str() == "n" && g.targets.has(ArticKey::TtY)).unwrap();
    assert!((nu_n_dom.release_hold.unwrap() - 0.0).abs() < 1e-9);
    assert!(!song.gestures.iter().any(|g| g.label_str() == "n" && g.targets.has(ArticKey::TbX) && (g.strength - 1.2).abs() < 1e-9));
}

#[test]
fn neutral_baseline_renders_cleanly_at_16khz_and_48khz() {
    let b = FrontEndBaseline::neutral();
    let segs = vec![
        b.consonant("p", false),
        b.diphthong("aɪ", None),
        b.consonant("n", false),
        b.vowel("u", false),
        b.consonant("l", false),
        b.vowel("ɑ", true),
        b.consonant("s", false),
        b.consonant("k", false),
        b.vowel("i", false),
    ];
    let plan = plan_utterance(&segs, &opts());
    assert!(plan.gestures.iter().any(|g| g.targets.has(ControlKey::BREATH)));

    for sr in [16000.0, 48000.0] {
        let mut voice = HumanVoice::new(sr, BODY_MALE, oversample_for(sr));
        voice.score.add_all(&plan.gestures);
        let n = ((plan.end + 0.15) * sr) as usize;
        let mut buf = vec![0.0f32; n];
        for block in buf.chunks_mut(128) {
            voice.render(block);
        }
        assert!(buf.iter().all(|x| x.is_finite()), "non-finite sample at {sr} Hz");
        let peak = buf.iter().fold(0.0f32, |m, &x| m.max(x.abs()));
        assert!(peak > 0.01, "rendered audio silent at {sr} Hz (peak={peak})");
    }
}

#[test]
fn segment_serde_roundtrip_and_default_omission() {
    let bare = Segment::new("l");
    assert_eq!(serde_json::to_string(&bare).unwrap(), r#"{"ipa":"l"}"#);

    let neutral = FrontEndBaseline::neutral();
    let seg = neutral.consonant("n", false);
    let json = serde_json::to_string(&seg).unwrap();
    assert!(json.contains("oralEnvelope"));
    assert!(json.contains("alveolarFronting"));
    assert!(json.contains("nasalAnticipation"));
    let back: Segment = serde_json::from_str(&json).unwrap();
    assert_eq!(back, seg);
}

#[test]
fn non_finite_and_out_of_range_overrides_clamp_safely_at_16khz() {
    let mut s = Segment::new("t");
    s.dur = Some(0.06);
    s.oral_envelope = Some(OralEnvelope {
        ramp_in: Some(f64::INFINITY),
        ramp_out: Some(f64::NAN),
        speed: Some(100.0),
        release_hold: Some(f64::INFINITY),
    });
    let mut v = Segment::new("aɪ");
    v.dur = Some(0.18);
    v.offglide_share = Some(f64::INFINITY);

    let plan = plan_utterance(&[s, v], &opts());
    let t_dom = plan
        .gestures
        .iter()
        .find(|g| g.label_str() == "t" && g.targets.has(ArticKey::TtY))
        .unwrap();
    // Non-finite ramp_in / ramp_out / release_hold fall back to defaults; speed clamps to <= 2.5.
    assert!((t_dom.ramp_in - 0.03).abs() < 1e-9);
    assert!((t_dom.ramp_out - 0.018).abs() < 1e-9);
    assert!((t_dom.speed.unwrap() - 2.5).abs() < 1e-9);
    assert!((t_dom.release_hold.unwrap() - 0.045).abs() < 1e-9);
    assert!(plan.end.is_finite());

    let mut voice = HumanVoice::new(16000.0, BODY_MALE, oversample_for(16000.0));
    voice.score.add_all(&plan.gestures);
    let n = ((plan.end + 0.15) * 16000.0) as usize;
    let mut buf = vec![0.0f32; n];
    for block in buf.chunks_mut(128) {
        voice.render(block);
    }
    assert!(buf.iter().all(|x| x.is_finite()));
}

#[test]
fn neutral_preserves_affricates_taps_trills_rising_diphthongs_and_merges_partial_envelope() {
    let n = FrontEndBaseline::neutral();

    // Plain voiceless affricate keeps `affricate_folds` (ABDUCTION = 0.36) instead of stop 0.22.
    let ts = n.consonant("ts", false);
    assert_eq!(ts.aspirated, None);
    let aff_plan = plan_utterance(&[ts, n.vowel("ɑ", false)], &opts());
    let aff_asp = aff_plan.gestures.iter().find(|g| g.label_str() == "aspiration").unwrap();
    assert!((aff_asp.targets.get(ControlKey::ABDUCTION).unwrap() - 0.36).abs() < 1e-9);

    // Tap keeps brief ballistic duration and fast speed (2.8, not slowed to 2.0).
    let tap = n.consonant("ɾ", false);
    assert!(tap.dur.unwrap() < 0.035);
    assert_eq!(tap.oral_envelope.unwrap().speed, None);
    let tap_plan = plan_utterance(&[n.vowel("ɑ", false), tap, n.vowel("ɑ", false)], &opts());
    let tap_dom = tap_plan.gestures.iter().find(|g| g.label_str() == "ɾ" && g.targets.has(ArticKey::TtY)).unwrap();
    assert!((tap_dom.speed.unwrap() - 2.8).abs() < 1e-9);

    // Trill does not get an inert oral_envelope stamped.
    assert_eq!(n.consonant("r", false).oral_envelope, None);

    // Rising diphthong keeps its 30/70 medial split unless caller explicitly overrides.
    assert_eq!(n.diphthong("ua", None).offglide_share, None);
    assert_eq!(n.diphthong("aɪ", None).offglide_share, Some(0.50));
    assert_eq!(n.diphthong("ua", Some(0.65)).offglide_share, Some(0.65));

    // Partial OralEnvelope pre-set on Segment merges field-by-field with baseline.
    let mut custom_l = Segment::new("l");
    custom_l.oral_envelope = Some(OralEnvelope { speed: Some(1.6), ..Default::default() });
    n.apply_consonant(&mut custom_l, Some(false));
    let env = custom_l.oral_envelope.unwrap();
    assert_eq!(env.speed, Some(1.6));
    assert_eq!(env.ramp_in, Some(0.015));
    assert_eq!(env.ramp_out, Some(0.015));
    assert_eq!(env.release_hold, Some(0.0));
}

#[test]
fn rate_scaling_live_coda_and_syllabic_consonant_propagate_baseline_options() {
    let n = FrontEndBaseline::neutral();

    // Fast speech (`rate = 2.0`) scales custom OralEnvelope ramps and tight nasal velum ramps.
    let mut fast = opts();
    fast.rate = Some(2.0);
    let plan = plan_utterance(&[n.consonant("n", false), n.vowel("ɑ", false)], &fast);
    let n_dom = plan.gestures.iter().find(|g| g.label_str() == "n" && g.targets.has(ArticKey::TtY)).unwrap();
    assert!((n_dom.ramp_in - 0.0075).abs() < 1e-9);
    let vel = plan.gestures.iter().find(|g| g.label_str() == "velum").unwrap();
    assert!((vel.ramp_in - 0.01).abs() < 1e-9);

    // Live note release (`plan_note_off_into`) and legato coda carry neutral coda options.
    let syl_coda = n.syllable("an", vec![], n.sung_vowel("ɑ"), vec![n.sung_consonant("n", Some(0.07))]);
    let live_coda = LiveSyllable::from(&syl_coda);
    let mut off_out = Vec::with_capacity(64);
    plan_note_off_into(&live_coda, 60.0, BodyMix::MALE, &mut off_out);
    let off_v = off_out.iter().find(|g| g.label_str() == "velum").unwrap();
    assert!((off_v.ramp_in - 0.02).abs() < 1e-9);
    assert!(!off_out.iter().any(|g| g.label_str() == "n" && g.targets.has(ArticKey::TbX) && (g.strength - 1.2).abs() < 1e-9));

    // Legato transition inherits previous syllable's neutral coda options too.
    let next_syl = LiveSyllable::from(&n.syllable("a", vec![], n.sung_vowel("ɑ"), vec![]));
    let mut leg_out = Vec::with_capacity(64);
    plan_note_on_into(&next_syl, 62.0, &LiveNoteOn { body: BodyMix::MALE, vibrato: 0.0, tag: 2.0, legato_from: Some((live_coda, 60.0)) }, &mut leg_out);
    let leg_v = leg_out.iter().find(|g| g.label_str() == "velum").unwrap();
    assert!((leg_v.ramp_in - 0.02).abs() < 1e-9);

    // Syllabic consonant nucleus (e.g. hummed /n/) keeps its oral_envelope and nasal_anticipation.
    let hum = n.syllable("n", vec![], n.sung_consonant("n", None), vec![]);
    let hum_song = plan_song(&[SungNote { midi: 60.0, beats: 1.0, syl: hum }], &song_opts());
    let hum_v = hum_song.gestures.iter().find(|g| g.label_str() == "velum").unwrap();
    assert!(hum_v.t0.is_finite() && hum_v.t1.is_finite());
    assert!((hum_v.ramp_in - 0.02).abs() < 1e-9);
}

