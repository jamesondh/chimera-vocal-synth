//! Rising diphthongs (Mandarin's medials as one nucleus): sung, the glide is the last of the onset
//! (done by the beat, short) and the second vowel holds from the beat; a held melisma continues the vowel, not the glide.
use chimera::anatomy::human::BodyMix;
use chimera::phonetics::planner::{PlanOptions, is_vowel, is_vowel_for_lang, plan_utterance};
use chimera::phonetics::sing::{NoteOnOptions, SongOptions, SungNote, plan_note_on, plan_song};
use chimera::phonetics::syllables::Lang;
use chimera::phonetics::{Segment, Syllable};

fn vowels(nucleus: &str, beats: f64) -> Vec<(String, f64)> {
    vowel_spans(nucleus, beats).into_iter().map(|(i, a, b)| (i, b - a)).collect()
}

/// the vowel parts' (ipa, start, end); the note's beat is at 0.5 s
fn vowel_spans(nucleus: &str, beats: f64) -> Vec<(String, f64, f64)> {
    let syl = Syllable { text: "x".into(), onset: vec![Segment::new("x")], nucleus: Segment::new(nucleus), word_end: true, ..Default::default() };
    let p = plan_song(&[SungNote { midi: 57.0, beats, syl }], &SongOptions { body: "male".into(), bpm: 60.0, t0: 0.5, ..Default::default() });
    p.segments.iter().filter(|s| s.kind == "vowel").map(|s| (s.ipa.clone(), s.t0, s.t1)).collect()
}

#[test]
fn a_rising_diphthong_sings_a_short_glide_then_holds_its_vowel() {
    let v = vowels("ua", 2.0);
    assert_eq!(v.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["u", "a"]);
    // a quick transition (50 ms), not a held vowel of its own (it was up to 120 ms, on the beat)
    assert!(v[0].1 <= 0.06, "the glide is at most 60 ms, got {}", v[0].1);
    // and it ends on the beat (0.5 s): the main vowel is what the beat lands on
    let s = vowel_spans("ua", 2.0);
    assert!((s[0].2 - 0.5).abs() < 1e-9 && (s[1].1 - 0.5).abs() < 1e-9, "{s:?}");
    assert!(v[1].1 > 1.5, "the vowel holds the note");
    // a falling diphthong is the other way round: the first vowel holds
    let f = vowels("aɪ", 2.0);
    assert!(f[0].1 > f[1].1);
}

#[test]
fn vietnamese_rising_nuclei_do_not_expand_in_other_speech_plans() {
    for (ipa, parts) in [("iə", ["i", "ə"]), ("ɯə", ["ɯ", "ə"])] {
        assert!(!is_vowel(ipa, BodyMix::MALE), "{ipa} must not enter the shared vowel inventory");
        assert!(is_vowel_for_lang(ipa, BodyMix::MALE, Lang::Vi), "{ipa} must be a Vietnamese vowel");
        let input = [Segment::new(ipa)];
        let english = plan_utterance(&input, &PlanOptions::default());
        assert_eq!(english.segments.iter().map(|s| s.ipa.as_str()).collect::<Vec<_>>(), [ipa]);

        let vietnamese = plan_utterance(&input, &PlanOptions { lang: Lang::Vi, ..Default::default() });
        assert_eq!(
            vietnamese.segments.iter().map(|s| s.ipa.as_str()).collect::<Vec<_>>(),
            parts,
            "{ipa} must expand for Vietnamese"
        );
    }
}

#[test]
fn raw_vietnamese_nucleus_keeps_english_following_vowel_timing() {
    let input = ["p", "iə", "t", "a"].map(Segment::new);
    let plan = plan_utterance(
        &input,
        &PlanOptions { body: "male".into(), t0: 0.3, english_speech: true, ..Default::default() },
    );
    let a = plan.segments.iter().find(|s| s.ipa == "a").unwrap();
    assert!(
        (a.t0 - 0.561).abs() < 0.002,
        "English `a` should start at 0.561 s as on main, got {:.3} s",
        a.t0
    );
}

#[test]
fn timed_notes_expand_vietnamese_rising_nuclei_only_for_vi() {
        let syllable = Syllable { text: "x".into(), onset: vec![Segment::new("x")], nucleus: Segment::new("iə"), word_end: true, ..Default::default() };
        let notes = [SungNote { midi: 57.0, beats: 2.0, syl: syllable }];
        let english = plan_song(&notes, &SongOptions { body: "male".into(), bpm: 60.0, t0: 0.5, ..Default::default() });
        assert_ne!(
            english.segments.iter().filter(|s| s.kind == "vowel").map(|s| s.ipa.as_str()).collect::<Vec<_>>(),
            ["i", "ə"],
            "English must not get a Vietnamese expansion"
        );

        let vietnamese = plan_song(&notes, &SongOptions { body: "male".into(), bpm: 60.0, t0: 0.5, lang: Lang::Vi, ..Default::default() });
        assert_eq!(
            vietnamese.segments.iter().filter(|s| s.kind == "vowel").map(|s| s.ipa.as_str()).collect::<Vec<_>>(),
            ["i", "ə"]
        );
}

#[test]
fn live_notes_use_the_selected_language_for_vietnamese_rising_nuclei() {
    let syllable = Syllable { text: "x".into(), onset: vec![Segment::new("x")], nucleus: Segment::new("iə"), word_end: true, ..Default::default() };
    let english = plan_note_on(&syllable, 57.0, &NoteOnOptions { body: "male".into(), vibrato: 0.0, tag: 1.0, lang: Lang::En, legato_from: None });
    let vietnamese = plan_note_on(&syllable, 57.0, &NoteOnOptions { body: "male".into(), vibrato: 0.0, tag: 1.0, lang: Lang::Vi, legato_from: None });
    assert_ne!(english, vietnamese, "live notes must not apply a Vietnamese glide under English");
}
