//! Motion above the glottis must load the airway, leave the primary note
//! under the performer's control and disappear completely on bypass.
use chimera::anatomy::human::{BodyMix, BodyName};
use chimera::engine::Engine;
use chimera::math::{TAU, cos, sin};
use chimera::phonetics::planner::vowel_artic;
use chimera::voice::human_voice::SourcePatch;
use chimera::voice::throat::{THROAT_FRAMES, Throat, ThroatMode, ThroatState};
use ThroatMode::*;

const MODES: [ThroatMode; 5] = [Rasp, Undertone, Growl, Rattle, DeathGrowl];

fn held(f: f64, controls: Throat) -> Engine {
    let mut e = Engine::new(48000.0);
    e.set_artic(&vowel_artic("i", BodyMix::MALE).unwrap(), None);
    e.set_source(&SourcePatch {
        pressure: Some(10.5),
        tension: Some(0.58),
        breathiness: Some(0.045),
        brightness: Some(0.42),
        drift: Some(0.0),
        vibrato_depth: Some(0.0),
        roughness: Some(0.0),
        ..SourcePatch::f0(f)
    });
    e.voice_mut().set_throat(controls);
    e.set_gate(1.0);
    e
}

#[test]
fn zero_depth_is_bit_exact_and_changing_modes_needs_air() {
    let mut e = held(185.0, Throat::default());
    let mut dry = held(185.0, Throat::default());
    let mut silent = Engine::new(48000.0);
    for mode in MODES {
        let mut out = [0.0; 4096];
        let mut reference = [0.0; 4096];
        e.voice_mut().set_throat(Throat { mode, amount: 0.0, ..Throat::default() });
        e.render(&mut out);
        dry.render(&mut reference);
        assert_eq!(out, reference);
        silent.voice_mut().set_throat(Throat { mode, ..Throat::default() });
        silent.render(&mut out);
        assert!(out.iter().all(|s| *s == 0.0));
        assert_eq!(silent.voice().throat_state(), ThroatState::default());
    }
}

#[test]
fn controls_are_bounded_and_bad_input_releases_the_voice() {
    let mut e = held(150.0, Throat::default());
    let input = Throat { mode: Growl, amount: 2.0, coupling: -0.1, tuning: 9.0 };
    e.voice_mut().set_throat(input);
    assert_eq!(e.voice().throat(), Throat { mode: Growl, amount: 1.0, coupling: 0.0, tuning: 1.0 });
    e.render(&mut [0.0; 4096]);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        e.voice_mut().set_throat(Throat { tuning: bad, ..input });
        assert_eq!(e.voice().throat(), Throat::default());
        let mut out = [0.0; 2048];
        e.render(&mut out);
        assert!(out.iter().all(|x| x.is_finite()));
        assert_eq!(e.voice().throat_state(), ThroatState::default());
    }
}

#[test]
fn open_glottis_can_drive_the_upper_tissue_on_outgoing_breath() {
    let controls = Throat { mode: DeathGrowl, amount: 1.0, ..Throat::default() };
    let mut e = held(149.0, controls);
    let mut out = [0.0; 4096];
    for _ in 0..5 {
        e.render(&mut out);
    }
    assert!(e.voice().glottis.voicing < 0.01);
    assert!(out.iter().any(|s| s.abs() > 0.001));
    let mut trace = [[0.0; 4]; THROAT_FRAMES];
    e.voice().throat_trace(&mut trace);
    for i in 1..4 {
        let min = trace.iter().map(|t| t[i]).fold(1.0_f32, f32::min);
        let max = trace.iter().map(|t| t[i]).fold(0.0_f32, f32::max);
        assert!(max - min > 0.01, "tissue {i} stopped");
    }
    e.set_gate(0.0);
    e.voice_mut().set_throat(Throat { coupling: 0.0, tuning: 0.0, ..controls });
    for _ in 0..24 {
        e.render(&mut out);
        assert_eq!(e.denormal_states(), 0);
    }
    assert_eq!(e.voice().throat_state(), ThroatState::default());
}

#[test]
fn motion_survives_body_changes_and_obeys_the_render_clock() {
    let run = |block| {
        let mut e = held(173.0, Throat::default());
        let mut out = vec![0.0; 5 * 8192];
        for (i, mode) in MODES.into_iter().enumerate() {
            let controls = Throat { mode, ..Throat::default() };
            e.voice_mut().set_throat(controls);
            if i == 3 {
                e.set_body(BodyName::Female);
                assert_eq!(e.voice().throat(), controls);
            }
            for part in out[i * 8192..][..8192].chunks_mut(block) {
                e.render(part);
            }
            let mut trace = [[0.0; 4]; THROAT_FRAMES];
            e.voice().throat_trace(&mut trace);
            assert!(trace.iter().any(|sample| sample[1..].iter().any(|&x| x > 0.1)));
        }
        e.voice_mut().set_throat(Throat::default());
        e.render(&mut [0.0; 2048]);
        assert_eq!(e.voice().throat_state(), ThroatState::default());
        out
    };
    assert_eq!(run(37), run(4096));
}

#[test]
fn extremes_are_finite_at_device_rates() {
    for (fs, body) in [(8000.0, BodyName::Child), (16000.0, BodyName::Male), (32000.0, BodyName::Female),
                       (44100.0, BodyName::Male), (48000.0, BodyName::Child), (192000.0, BodyName::Male)] {
        let mut e = Engine::new(fs);
        e.set_body(body);
        e.set_gate(1.0);
        for (i, mode) in MODES.into_iter().enumerate() {
            let hz = [1100.0, 90.0, 190.0, 455.0, 63.0][i];
            let tuning = if i % 2 == 0 { 1.0 } else { -1.0 };
            e.set_source(&SourcePatch { f0: Some(hz), pressure: Some(22.0), ..Default::default() });
            e.voice_mut().set_throat(Throat { mode, amount: 1.0, tuning, coupling: 1.0 });
            let mut out = vec![0.0; (fs * 0.12) as usize];
            e.render(&mut out);
            assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "{mode:?} at {fs}");
            assert!(out.iter().any(|x| x.abs() > 0.001), "{mode:?} at {fs} went silent");
            let q = e.voice().throat_state();
            for z in [q.false_folds, q.aryepiglottic, q.arytenoids] {
                assert!((0.0..=1.0).contains(&z));
            }
        }
    }
}

// Amplitude of a Fourier component over exactly half a second.
fn component(x: &[f32], hz: f64) -> f64 {
    let mut re = 0.0;
    let mut im = 0.0;
    for (i, &s) in x.iter().enumerate() {
        let phase = TAU * hz * i as f64 / 48000.0;
        re += s as f64 * cos(phase);
        im += s as f64 * sin(phase);
    }
    (re * re + im * im).sqrt() * 2.0 / x.len() as f64
}

#[test]
fn undertone_adds_half_rate_without_replacing_the_note() {
    for f in [136.0, 176.0] {
        let strength = |mode| {
            let mut e = held(f, Throat { mode, amount: 0.86, ..Throat::default() });
            let mut x = vec![0.0; 24000];
            e.render(&mut x);
            e.render(&mut x);
            assert!((e.voice().glottis.f0_now - f).abs() < 0.1);
            (component(&x, f / 2.0), component(&x, f))
        };
        let (before, _) = strength(Off);
        let (sub, root) = strength(Undertone);
        assert!(root > 0.001 && sub > 0.001 && sub > before * 4.0,
                "{f} Hz note, root {root}, half-rate component {before} -> {sub}");
    }
}

#[test]
fn growl_has_a_slow_motion_independent_of_the_sung_note() {
    let mut e = held(155.0, Throat { mode: Growl, ..Throat::default() });
    // Measure upward crossings of the same aperture threshold in successive
    // 32 ms windows. A note divider would follow the large step in pitch.
    let mut measure = |hz| {
        e.set_source(&SourcePatch::f0(hz));
        e.render(&mut [0.0; 12000]);
        let mut trace = [[0.0; 4]; THROAT_FRAMES];
        let mut high = false;
        let mut cycles = 0;
        for _ in 0..16 {
            e.render(&mut [0.0; 1536]);
            e.voice().throat_trace(&mut trace);
            for sample in trace {
                if sample[2] > 0.5 && !high {
                    high = true;
                    cycles += 1;
                } else if sample[2] < 0.25 {
                    high = false;
                }
            }
        }
        assert!((e.voice().glottis.f0_now - hz).abs() < 0.5);
        cycles as f64 / 0.512
    };
    let low = measure(155.0);
    let high = measure(232.0);
    assert!((60.0..95.0).contains(&low) && (high - low).abs() < 8.0, "rim {low} -> {high} Hz");
}
