//! A rest in a sung melody (a note of MIDI 0, as in `chimera render notes` and the demo songs):
//! silence for its beats, its syllable unsung, the notes after it still on their beats.
use chimera::phonetics::english::EnglishG2P;
use chimera::phonetics::sing::{SongOptions, SungNote, plan_song};
use chimera::phonetics::syllables::lyrics_to_syllables;
use chimera::phonetics::{Plan, PlannedSegment};

const BPM: f64 = 120.0;
const T0: f64 = 0.5;

fn opts(t0: f64) -> SongOptions {
    SongOptions { body: "male".into(), bpm: BPM, t0, vibrato: 0.0, ..Default::default() }
}

/// "bah" on each [midi, beats]; a rest gets a syllable too, which it must not sing
fn notes(melody: &[[f64; 2]]) -> Vec<SungNote> {
    let mut g = EnglishG2P::new();
    g.load_dict("bah\tB AA1\n");
    let syl = lyrics_to_syllables("bah", &g).remove(0);
    melody.iter().map(|n| SungNote { midi: n[0], beats: n[1], syl: syl.clone() }).collect()
}

fn vowels(segs: &[PlannedSegment]) -> Vec<(f64, f64)> {
    segs.iter().filter(|s| s.kind == "vowel").map(|s| (s.t0, s.t1)).collect()
}

#[test]
fn a_rest_is_silence_and_the_notes_after_it_keep_their_beats() {
    // C D, a beat's rest, E F: beats at 0, 1, (rest 2), 3, 4
    let plan = plan_song(&notes(&[[60.0, 1.0], [62.0, 1.0], [0.0, 1.0], [64.0, 1.0], [65.0, 1.0]]), &opts(T0));
    let beat = 60.0 / BPM;
    let v = vowels(&plan.segments);
    assert_eq!(v.len(), 4, "the rest sang: {v:?}");
    for (k, b) in [0.0, 1.0, 3.0, 4.0].iter().enumerate() {
        assert!((v[k].0 - (T0 + b * beat)).abs() < 1e-6, "vowel {k} at {:.4} s, its beat is {:.4} s", v[k].0, T0 + b * beat);
    }
    // nothing is voiced through the rest: the vowel before it ends by its start
    let rest = (T0 + 2.0 * beat, T0 + 3.0 * beat);
    assert!(v[1].1 <= rest.0 + 1e-9, "the note before the rest ran into it: {:?}", v[1]);
    assert!(plan.end >= T0 + 5.0 * beat - 1e-9);
}

#[test]
fn a_melody_with_rests_plans_each_run_from_its_own_first_beat() {
    // what `render notes` did by hand: one plan per run of sounding notes, from where it starts
    let beat = 60.0 / BPM;
    let all = notes(&[[0.0, 0.5], [60.0, 1.0], [62.0, 1.0], [0.0, 0.5], [0.0, 1.0], [64.0, 2.0], [0.0, 1.0]]);
    let got = plan_song(&all, &opts(T0));
    let a = plan_song(&all[1..3], &opts(T0 + 0.5 * beat));
    let b = plan_song(&all[5..6], &opts(T0 + 4.0 * beat));
    let want = Plan {
        gestures: a.gestures.iter().chain(&b.gestures).copied().collect(),
        segments: a.segments.iter().chain(&b.segments).cloned().collect(),
        end: T0 + 7.0 * beat, // the trailing rest counts
    };
    assert_eq!(got.segments, want.segments);
    assert_eq!(got.gestures.len(), want.gestures.len());
    assert!(got.gestures.iter().zip(&want.gestures).all(|(x, y)| format!("{x:?}") == format!("{y:?}")));
    assert!((got.end - want.end).abs() < 1e-9, "end {} want {}", got.end, want.end);
}

#[test]
fn a_short_rest_leaves_the_next_note_its_onset() {
    // review: each run was planned as a melody's end, so the breath (and a nasal coda's hold)
    // after "ran" ran past a short rest into "ka"'s consonant; now it stops before it, as it
    // does before a phrase inside a run
    let mut g = EnglishG2P::new();
    g.load_dict("ran\tR AE1 N\nka\tK AA1\n");
    let syl = lyrics_to_syllables("ran ka", &g);
    let beat = 60.0 / BPM;
    let melody = [(60.0, 1.0, 0), (0.0, 0.25, 0), (62.0, 1.0, 1)];
    let ns: Vec<SungNote> = melody.iter().map(|&(m, b, k)| SungNote { midi: m, beats: b, syl: syl[k].clone() }).collect();
    let plan = plan_song(&ns, &opts(T0));
    let k = plan.segments.iter().find(|s| s.ipa == "k").expect("k");
    assert!((plan.segments.iter().find(|s| s.kind == "vowel" && s.t0 > k.t0).unwrap().t0 - (T0 + 1.25 * beat)).abs() < 1e-6);
    // what "ran" leaves (gestures that start before "ka"'s k)
    let left = plan.gestures.iter().filter(|g| g.t0 < k.t0 && matches!(g.label_str(), "exhale" | "coda held" | "velum"));
    assert!(left.clone().count() > 0, "nothing to check");
    for g in left {
        assert!(g.end() <= k.t0 + 1e-9, "{} ends at {:.3} s, after k starts at {:.3} s", g.label_str(), g.end(), k.t0);
    }
}

#[test]
fn only_rests_plan_nothing() {
    let plan = plan_song(&notes(&[[0.0, 1.0], [0.0, 1.0]]), &opts(T0));
    assert!(plan.gestures.is_empty() && plan.segments.is_empty());
}
