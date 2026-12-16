//! Tense ("fortis") phonation, Korean's ㄲ ㄸ ㅃ ㅉ ㅆ (Segment::tense): the planner raises and
//! constricts the larynx and presses the folds (`press`) into the vowel, and the voice shortens the
//! folds' open phase while a press gesture holds, then gives the performer's back.
use chimera::anatomy::human::{BODY_MALE, BodyMix};
use chimera::control::score::{ControlKey, Gesture, Targets};
use chimera::phonetics::planner::{PlanOptions, plan_utterance};
use chimera::phonetics::{Plan, Segment};
use chimera::voice::human_voice::HumanVoice;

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
