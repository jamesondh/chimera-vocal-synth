//! Tense ("fortis") phonation, Korean's ㄲ ㄸ ㅃ ㅉ ㅆ (Segment::tense): the planner raises and
//! constricts the larynx and presses the folds (`press`) into the vowel, and the voice shortens the
//! folds' open phase while a press gesture holds, then gives the performer's back.
use chimera::anatomy::human::{BODY_MALE, BodyMix};
use chimera::anatomy::human::ArticKey;
use chimera::control::score::{ControlKey, Gesture, Targets};
use chimera::phonetics::korean::word_syllables;
use chimera::phonetics::planner::{PlanOptions, plan_utterance};
use chimera::phonetics::{Plan, Segment};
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
    let pressed = v.glottis.params.open_quotient;
    v.set_source(&SourcePatch { pressure: Some(7.3), ..Default::default() });
    assert_eq!(v.glottis.params.open_quotient, pressed);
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
