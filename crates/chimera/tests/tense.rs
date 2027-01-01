//! Tense ("fortis") phonation, Korean's ㄲ ㄸ ㅃ ㅉ ㅆ (Segment::tense): the planner raises and
//! constricts the larynx and presses the folds (`press`) into the vowel, and the voice shortens the
//! folds' open phase while a press gesture holds, then gives the performer's back.
use chimera::anatomy::human::{BODY_MALE, BodyMix};
use chimera::anatomy::human::ArticKey;
use chimera::control::score::{ControlKey, Gesture, Targets};
use chimera::phonetics::korean::word_syllables;
use chimera::phonetics::planner::{PlanOptions, plan_utterance};
use chimera::phonetics::sing::{NoteOnOptions, SongOptions, SungNote, plan_note_on, plan_song};
use chimera::phonetics::{Plan, Segment, Syllable};
use chimera::voice::human_voice::{HumanVoice, SourcePatch};

fn plan(segs: &[Segment]) -> Plan {
    plan_utterance(segs, &PlanOptions { body: BodyMix::MALE, ..Default::default() })
}

fn tense(segs: &Plan) -> Vec<&Gesture> {
    segs.gestures.iter().filter(|g| g.label.as_ref().is_some_and(|l| l.as_str() == "tense")).collect()
}

#[test]
fn a_tense_consonant_presses_the_folds_into_its_vowel_and_a_plain_one_does_not() {
    let k = Segment { aspirated: Some(false), tense: Some(true), ..Segment::new("k") };
    let p = plan(&[k, Segment::new("a")]);
    let g = tense(&p);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].targets.get(ControlKey::PRESS), Some(1.0));
    // it lasts past the release into the vowel
    let vowel = p.segments.iter().find(|s| s.ipa == "a").unwrap();
    assert!(g[0].end() > vowel.t0 + 0.04, "ends at {} for a vowel from {}", g[0].end(), vowel.t0);
    let plain = plan(&[Segment { aspirated: Some(false), ..Segment::new("k") }, Segment::new("a")]);
    assert!(tense(&plain).is_empty());
    assert!(plain.gestures.iter().all(|g| g.targets.get(ControlKey::PRESS).is_none()));
}

#[test]
fn a_press_gesture_shortens_the_open_phase_and_lets_it_go_after() {
    let mut v = HumanVoice::new(48_000.0, BODY_MALE, 2);
    let mut buf = vec![0.0f32; 4800];
    v.render(&mut buf);
    let plain = v.glottis.params.open_quotient;
    let plain_sharp = v.glottis.params.closure_sharpness;
    let t = v.clock;
    v.schedule(&[Gesture::new(t + 0.01, t + 0.2, 0.02, 0.02, 4.0, Targets::default().with(ControlKey::PRESS, 1.0))]);
    v.render(&mut buf); // 0.1 s: inside the gesture
    let pressed = v.glottis.params.open_quotient;
    assert!(pressed < plain - 0.1, "open quotient {plain} → {pressed}");
    assert!(v.glottis.params.closure_sharpness > plain_sharp);
    for _ in 0..4 {
        v.render(&mut buf);
    }
    assert_eq!(v.glottis.params.open_quotient, plain);
    assert_eq!(v.glottis.params.closure_sharpness, plain_sharp);
}

/// A Hangul syllable as one list of segments.
fn said(block: &str) -> Vec<Segment> {
    word_syllables(block).into_iter().flat_map(|s| s.onset.into_iter().chain([s.nucleus]).chain(s.coda)).collect()
}

/// When the folds of a plan's first consonant are back together (s).
fn folds_back(p: &Plan) -> f64 {
    p.gestures.iter().find(|g| g.targets.get(ControlKey::ABDUCTION).is_some()).unwrap().end()
}

/// Aftertouch and MPE change the source in the middle of a note, between two control steps.
#[test]
fn a_source_change_in_a_tense_consonant_keeps_the_press() {
    let mut v = HumanVoice::new(48_000.0, BODY_MALE, 2);
    let mut buf = vec![0.0f32; 4800];
    v.render(&mut buf);
    let t = v.clock;
    v.schedule(&[Gesture::new(t + 0.01, t + 0.2, 0.02, 0.02, 4.0, Targets::default().with(ControlKey::PRESS, 1.0))]);
    v.render(&mut buf);
    let pressed = (v.glottis.params.open_quotient, v.glottis.params.amplitude);
    v.set_source(&SourcePatch { pressure: Some(7.3), ..Default::default() });
    assert_eq!((v.glottis.params.open_quotient, v.glottis.params.amplitude), pressed);
}

/// The larynx target was absolute, so it pulled the larynx down for a vowel said with it higher.
#[test]
fn a_tense_consonant_raises_the_larynx_whatever_the_vowel() {
    for block in ["씨", "싸", "쑤", "까", "끼", "꾸"] {
        for body in [BodyMix::MALE, BodyMix::FEMALE, BodyMix::CHILD] {
            let p = plan_utterance(&said(block), &PlanOptions { body, ..Default::default() });
            let larynx = |g: &Gesture| g.targets.get(ArticKey::Larynx);
            let vowel = p.gestures.iter().filter(|g| g.label.as_ref().is_some_and(|l| l.as_str() != "tense")).filter_map(larynx).fold(f64::NEG_INFINITY, f64::max);
            assert!(larynx(tense(&p)[0]).unwrap() > vowel + 0.3, "{block}: vowel {vowel}");
        }
    }
}

/// Lax ㅅ keeps its breath before a glide (쇼, 쉬), and has more of it than tense ㅆ.
#[test]
fn lax_s_breathes_before_a_glide_too() {
    for (lax, hard) in [("사", "싸"), ("쇼", "쑈"), ("쉬", "쒸"), ("시", "씨")] {
        let after = |b: &str| {
            let p = plan(&said(b));
            folds_back(&p) - p.segments[0].t1
        };
        let gap = after(lax) - after(hard);
        assert!(gap > 0.04, "{lax} {hard}: {gap}");
    }
}

#[test]
fn tense_alone_is_unaspirated() {
    let said = |aspirated| plan(&[Segment { tense: Some(true), aspirated, ..Segment::new("k") }, Segment::new("a")]);
    assert_eq!(folds_back(&said(None)), folds_back(&said(Some(false))));
    let affricate = |aspirated| plan(&[Segment { tense: Some(true), aspirated, ..Segment::new("tɕ") }, Segment::new("a")]);
    assert_eq!(folds_back(&affricate(None)), folds_back(&affricate(Some(false))));
}

/// `word`'s syllables as equal notes of `beats` at `bpm`.
fn sung(word: &str, beats: f64, bpm: f64) -> Plan {
    let notes: Vec<SungNote> = word_syllables(word).into_iter().map(|syl| SungNote { midi: 57.0, beats, syl }).collect();
    plan_song(&notes, &SongOptions { body: "male".into(), bpm, t0: 0.5, vibrato: 0.0, ..Default::default() })
}

fn live(block: &str) -> Vec<Gesture> {
    let syl: Syllable = word_syllables(block).remove(0);
    plan_note_on(&syl, 57.0, &NoteOnOptions { body: "male".into(), vibrato: 0.0, tag: 2.0, legato_from: None })
}

fn labelled<'a>(gs: &'a [Gesture], label: &str) -> Vec<&'a Gesture> {
    gs.iter().filter(|g| g.label_str() == label).collect()
}

/// A song and a live key copy a syllable's flags segment by segment: both must keep `tense` and ㅅ's breath.
#[test]
fn songs_and_live_notes_press_and_breathe_alike() {
    for gs in [|b| sung(b, 2.0, 90.0).gestures, live] {
        for (lax, hard) in [("사", "싸"), ("가", "까"), ("벼", "뼈")] {
            assert_eq!(labelled(&gs(hard), "tense").len(), 1, "{hard}");
            assert_eq!(labelled(&gs(hard), "tense")[0].targets.get(ControlKey::PRESS), Some(1.0));
            assert!(labelled(&gs(lax), "tense").is_empty(), "{lax}");
        }
        let folds = |b| { let all = gs(b); labelled(&all, "voiceless")[0].clone() };
        let (lax, hard) = (folds("사"), folds("싸"));
        assert!(lax.end() > hard.end() + 0.04);
        // they part as early as for any s: later, and the voice sounded before a phrase's first ㅅ
        assert_eq!(lax.t0, hard.t0);
    }
}

/// A full breath on a fast note took the whole vowel: 사싸 lost its first one.
#[test]
fn a_fast_note_keeps_its_vowel_after_lax_s() {
    let folds = |p: &Plan| labelled(&p.gestures, "voiceless").into_iter().cloned().collect::<Vec<_>>();
    let back = |beats| { let p = sung("사싸", beats, 160.0); folds(&p)[0].end() - p.segments[0].t1 };
    let plain = plan(&[Segment::new("s"), Segment::new("a")]);
    let own = folds(&plain)[0].end() - plain.segments[0].t1;
    assert!((back(0.5) - own).abs() < 0.004, "fast {} plain {own}", back(0.5));
    assert!((back(2.0) - own - 0.025).abs() < 1e-9, "slow {}", back(2.0));
}

/// The press ended with the glide, on a fast note before the folds were back.
#[test]
fn a_tense_consonant_presses_past_a_glide_into_the_vowel() {
    for word in ["뼈", "쑈", "뛰", "꽉", "아뼈아", "아쒸아"] {
        for (beats, bpm) in [(2.0, 90.0), (0.25, 180.0)] {
            let p = sung(word, beats, bpm);
            let t = labelled(&p.gestures, "tense")[0];
            let glide = p.segments.iter().position(|s| (s.t0..s.t1).contains(&t.t0)).unwrap() + 1;
            let vowel = &p.segments[glide + 1];
            assert!(t.end() > vowel.t0 + 0.04 && t.end() <= vowel.t1 + 1e-9, "{word} at {bpm}: {}-{} for a vowel {}-{}", t.t1, t.end(), vowel.t0, vowel.t1);
        }
    }
}

#[test]
fn tense_is_finite_without_a_vowel_and_ignored_on_voiced_sounds() {
    let hard = |ipa: &str| Segment { tense: Some(true), ..Segment::new(ipa) };
    for segs in [vec![hard("k")], vec![Segment::new("a"), hard("k")], vec![hard("s"), hard("t")]] {
        let p = plan(&segs);
        assert!(!tense(&p).is_empty());
        assert!(tense(&p).iter().all(|g| g.t0.is_finite() && g.t1 >= g.t0 && g.end().is_finite()));
    }
    for ipa in ["ɡ", "n", "z"] {
        assert!(tense(&plan(&[hard(ipa), Segment::new("a")])).is_empty(), "{ipa}");
    }
}

/// Cancelled, released or played out, with the performer's edits made meanwhile: nothing of the press stays.
#[test]
fn nothing_of_the_press_outlives_its_note() {
    for how in 0..3 {
        let (mut v, mut reference) = (HumanVoice::new(48_000.0, BODY_MALE, 2), HumanVoice::new(48_000.0, BODY_MALE, 2));
        let edit = SourcePatch { tension: Some(0.63), brightness: Some(0.4), ..Default::default() };
        let held = if how == 1 { 30.0 } else { 0.2 };
        v.schedule(&[Gesture { tag: Some(2.0), ..Gesture::new(0.01, held, 0.02, 0.02, 4.0, Targets::default().with(ControlKey::PRESS, 1.0)) }]);
        v.render(&mut [0.0; 4800]);
        v.set_source(&edit);
        reference.set_source(&edit);
        assert_eq!(v.glottis.params.press, 1.0);
        match how {
            0 => v.cancel_score(),
            1 => v.release(2.0),
            _ => {}
        }
        v.render(&mut [0.0; 9600]);
        reference.render(&mut [0.0; 14400]);
        let (g, own) = (v.glottis.params, reference.glottis.params);
        assert_eq!((g.press, g.amplitude, g.open_quotient, g.closure_sharpness, g.skew), (0.0, own.amplitude, own.open_quotient, own.closure_sharpness, own.skew), "{how}");
    }
}

#[test]
fn a_pressed_note_is_the_same_whatever_the_block_size_and_holds_at_16_khz() {
    let run = |fs: f64, chunk: usize| {
        let mut v = HumanVoice::new(fs, BODY_MALE, 2);
        v.schedule(&live("싸"));
        let mut y = vec![0.0f32; (fs * 0.5) as usize];
        for b in y.chunks_mut(chunk) {
            v.render(b);
        }
        assert!(y.iter().all(|x| x.is_finite() && x.abs() <= 1.0) && y.iter().any(|x| x.abs() > 0.01));
        y
    };
    assert_eq!(run(48_000.0, 127), run(48_000.0, 512));
    run(16_000.0, 128);
}

/// The pressed onset was loud enough for the output limiter, which then held the vowel down.
#[test]
fn the_vowel_does_not_dip_after_a_tense_consonant() {
    for block in ["싸", "까", "빠"] {
        let p = sung(block, 2.0, 90.0);
        let vowel = p.segments.last().unwrap().t0;
        let mut v = HumanVoice::new(48_000.0, BODY_MALE, 2);
        // sung as `chimera render` sings: louder than the default, so nearer the limiter
        v.set_source(&SourcePatch { pressure: Some(9.0), tension: Some(0.55), ..Default::default() });
        v.schedule(&p.gestures);
        let mut y = vec![0.0f32; 48_000 * 2];
        v.render(&mut y);
        let level = |a: f64, b: f64| {
            let s = &y[(a * 48_000.0) as usize..(b * 48_000.0) as usize];
            10.0 * (s.iter().map(|x| (x * x) as f64).sum::<f64>() / s.len() as f64).log10()
        };
        let dip = level(vowel + 0.5, vowel + 0.7) - level(vowel + 0.09, vowel + 0.17);
        assert!(dip < 2.5, "{block}: {dip:.1} dB");
    }
}

/// What the press and ㅅ's breath measure as the vowel: all of a diphthong, and never a sound that isn't one.
#[test]
fn the_press_follows_a_diphthong_and_stops_at_a_glide_with_no_vowel() {
    let hard = |ipa: &str| Segment { tense: Some(true), ..Segment::new(ipa) };
    let dur = |ipa: &str, d: f64| Segment { dur: Some(d), ..Segment::new(ipa) };
    let until = |after: Vec<Segment>| {
        let p = plan(&[vec![hard("k")], after].concat());
        (tense(&p)[0].t1, p)
    };
    let (t, _) = until(vec![dur("ia", 0.2)]);
    let (plain, _) = until(vec![dur("a", 0.2)]);
    assert!((t - plain).abs() < 1e-9, "ia {t}, a {plain}");
    for after in [vec![dur("j", 0.04), Segment::new("t")], vec![dur("w", 0.03), dur("j", 0.03)]] {
        let n = after.iter().filter(|s| s.ipa != "t").count();
        let (t, p) = until(after);
        assert!(t <= p.segments[n].t1, "{t} past {}", p.segments[n].t1);
    }
}
