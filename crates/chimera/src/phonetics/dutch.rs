//! Dutch text → phoneme segments, by spelling rules and a short list of respelled words; no
//! dictionary.
//!
//! Dutch spelling says a vowel's length by its syllable: a single vowel letter is long in an open
//! syllable and short in a closed one ("ma-ken" [makən], "mak-ken" [mɑkən]), and a doubled letter
//! is long anywhere ("maak" [mak]). So a word is cut into letter groups (vowel digraphs, "sch",
//! "ch", "ng", doubled consonants), then into syllables, and each single vowel letter takes its
//! quality from whether its syllable is closed.
//!
//! What spelling doesn't say is which "e" is a schwa, and where the stress is. Both are rules of
//! thumb here:
//! - the prefixes be-, ge-, ver- are schwa syllables (her- and ont- keep their vowel) and the rest
//!   of the word is read as a word of its own ("ge-geven" [ɣəɣevən], "ver-teld" [vəɾtɛlt], while
//!   "geven", "beter", "verder" have no prefix: what would be left is a single schwa syllable);
//! - a final -e, -en, -el, -er, -em, -es, -end, -erd, -eld, -ert, -elt is a schwa, and so is a
//!   medial open "e" ("kinderen" [kɪndəɾən], "telefoon" [teləfon]) and one closed by r, l or n
//!   ("wandelde"), except in the syllable before a last schwa syllable that starts with another
//!   consonant, where the stem's stress is ("opgeven" [ɔpɣevən], "opmerken", "momenten");
//! - -ig and -lijk are [əx] and [lək];
//! - stress is on the first full vowel after any prefix, unless the word ends in a suffix that
//!   takes it ("muziek", "station", "fantastisch") or an acute says where it is ("vóór", "dát").
//!
//! The rules read a compound as one word, so a compound whose parts meet at a vowel goes wrong
//! ("opeten"); a hyphen says where the parts are ("op-eten"). Loans are read as Dutch.

use super::english::{Phrase, is_phrase_punct, normalize_apostrophes, split_keeping};
use super::mandarin::{MandarinLexicon, Pinyin, tone_mark};
use super::syllables::{FrontEnd, Lang, lyrics_in};
use super::{Intonation, Segment, Syllable};

/// Dutch /p t k/ are unaspirated: the tight voice onset time Finnish's stops use
/// (`finnish.rs`, `STOP_VOT`), with the planner's short closing ramp.
const STOP_VOT: f64 = 0.012;
/// Share of a sung note on the second half of ij/ei, ui and ou/au: more than English's 0.2 (the
/// Dutch diphthongs move through the vowel), less than Finnish's balanced 0.45.
const OFFGLIDE_SHARE: f64 = 0.3;

/// What an accent or a respelling says about a vowel letter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Force {
    None,
    /// é: the long vowel, whatever the syllable ("café", "hé")
    Long,
    /// è ê: the short one ("hè", "scène")
    Short,
    /// ə in a respelling
    Schwa,
}

/// One typed letter: its plain lower-case letter, whether a diaeresis starts a new syllable at it
/// ("België", "reünie"), and what its accent says.
#[derive(Clone, Copy, Debug)]
struct Letter {
    c: char,
    brk: bool,
    force: Force,
    /// an acute, or ˈ before the letter in a respelling: the word's stress is on this vowel
    /// ("vóór", "dát", "één")
    stress: bool,
}

fn letter(c: char) -> Option<Letter> {
    let l = c.to_lowercase().next().unwrap_or(c);
    let plain = |c| Some(Letter { c, brk: false, force: Force::None, stress: false });
    let brk = |c| Some(Letter { c, brk: true, force: Force::None, stress: false });
    let acute = |c| Some(Letter { c, brk: false, force: Force::None, stress: true });
    match l {
        'a'..='z' => plain(l),
        'é' => Some(Letter { c: 'e', brk: false, force: Force::Long, stress: true }),
        'è' | 'ê' => Some(Letter { c: 'e', brk: false, force: Force::Short, stress: false }),
        'ə' => Some(Letter { c: 'e', brk: false, force: Force::Schwa, stress: false }),
        'ë' => brk('e'),
        'ï' => brk('i'),
        'ö' => brk('o'),
        'ü' => brk('u'),
        'ä' => brk('a'),
        'á' => acute('a'),
        'ó' => acute('o'),
        'í' => acute('i'),
        'ú' => acute('u'),
        'à' | 'â' => plain('a'),
        'ò' | 'ô' => plain('o'),
        'ì' | 'î' => plain('i'),
        'ù' | 'û' => plain('u'),
        'ç' => plain('s'),
        _ => None,
    }
}

fn is_letter(c: char) -> bool {
    letter(c).is_some() || c == 'ĳ' || c == 'Ĳ'
}

fn plain_vowel(c: char) -> bool {
    "aeiou".contains(c)
}

/// A group of letters that is one vowel, or one consonant sound or cluster written together.
#[derive(Clone, Debug)]
struct Unit {
    vowel: bool,
    /// a vowel group's sound, when the letters say it ("oe", "ij"); None: a single letter, whose
    /// sound depends on its syllable
    fixed: Option<&'static str>,
    single: char,
    force: Force,
    sounds: &'static [&'static str],
    /// the letters `a..b` of the word
    a: usize,
    b: usize,
    /// the vowel before is short though this starts the next syllable ("la-chen", "tak-ken")
    closes: bool,
    /// the written syllable break falls inside ("tak-ken", "zin-gen")
    split: bool,
    /// ng: it ends its syllable, it can't start one
    ng: bool,
}

impl Unit {
    fn v(fixed: Option<&'static str>, single: char, force: Force, a: usize, b: usize) -> Unit {
        Unit { vowel: true, fixed, single, force, sounds: &[], a, b, closes: false, split: false, ng: false }
    }
    fn c(sounds: &'static [&'static str], a: usize, b: usize) -> Unit {
        Unit { vowel: false, fixed: None, single: ' ', force: Force::None, sounds, a, b, closes: false, split: false, ng: false }
    }
    fn closing(mut self) -> Unit {
        self.closes = true;
        self
    }
}

fn consonant(c: char) -> &'static [&'static str] {
    match c {
        'b' => &["b"],
        'c' | 'k' | 'q' => &["k"],
        'd' => &["d"],
        'f' => &["f"],
        'g' => &["ɣ"],
        'h' => &["h"],
        'j' | 'y' => &["j"],
        'l' => &["l"],
        'm' => &["m"],
        'n' => &["n"],
        'p' => &["p"],
        'r' => &["ɾ"],
        's' => &["s"],
        't' => &["t"],
        'v' => &["v"],
        'w' => &["ʋ"],
        'x' => &["k", "s"],
        'z' => &["z"],
        _ => &[],
    }
}

/// The letters of a word → its vowel and consonant groups.
fn units(w: &[Letter]) -> Vec<Unit> {
    let n = w.len();
    let ch = |i: usize| w.get(i).map_or('\0', |l| l.c);
    // a letter that goes on a vowel group: not one a diaeresis starts a syllable at
    let g = |i: usize| w.get(i).filter(|l| !l.brk).map_or('\0', |l| l.c);
    let is_v = |i: usize| {
        let c = ch(i);
        plain_vowel(c) || (c == 'y' && !(i > 0 && plain_vowel(ch(i - 1))) && !plain_vowel(ch(i + 1)))
    };
    let starts_with = |s: &str| s.chars().enumerate().all(|(k, c)| ch(k) == c);
    let mut out: Vec<Unit> = Vec::with_capacity(n);
    let mut seen_vowel = false;
    let mut i = 0;
    while i < n {
        let c = ch(i);
        if is_v(i) {
            seen_vowel = true;
            let f = w[i].force;
            let (c1, c2) = (g(i + 1), g(i + 2));
            // "museum": e-um, not eu
            let eum = c == 'e' && c1 == 'u' && c2 == 'm' && i + 3 == n;
            let two: Option<&'static str> = match (c, c1) {
                _ if f == Force::Schwa || f == Force::Short || eum => None,
                ('a', 'a') => Some("a"),
                ('e', 'e') => Some("e"),
                ('o', 'o') => Some("o"),
                ('u', 'u') => Some("y"),
                ('i', 'e') => Some("i"),
                ('o', 'e') => Some("u"),
                ('e', 'u') => Some("ø"),
                ('u', 'i') => Some("œy"),
                ('o', 'u') | ('a', 'u') => Some("ɑu"),
                ('e', 'i') | ('i', 'j') => Some("ɛi"),
                _ => None,
            };
            if c == 'e' && c1 == 'a' && c2 == 'u' {
                // "cadeau", "bureau"
                out.push(Unit::v(Some("o"), c, f, i, i + 3));
                i += 3;
            } else if let Some(ipa) = two {
                let mut b = i + 2;
                // "vrouw", "blauw": the w is silent unless a vowel follows ("vrou-wen")
                if ipa == "ɑu" && ch(b) == 'w' && !plain_vowel(ch(b + 1)) {
                    b += 1;
                }
                out.push(Unit::v(Some(ipa), c, f, i, b));
                i = b;
                // "nieuw", "leeuw": the u is written, and only the w is said
                if matches!(ipa, "i" | "e") && g(i) == 'u' && ch(i + 1) == 'w' {
                    out.push(Unit::c(&["ʋ"], i, i + 2));
                    i += 2;
                }
                // "mooi", "draaien", "foei": the i is a glide
                if matches!(ipa, "a" | "o" | "u") && g(i) == 'i' {
                    out.push(Unit::c(&["j"], i, i + 1));
                    i += 1;
                }
            } else if (c == 'a' || c == 'o') && c1 == 'i' && f == Force::None && !plain_vowel(ch(i + 2)) {
                // "hoi", "detail": a short vowel and a glide
                out.push(Unit::v(Some(if c == 'a' { "ɑ" } else { "ɔ" }), c, f, i, i + 1));
                out.push(Unit::c(&["j"], i + 1, i + 2));
                i += 2;
            } else {
                out.push(Unit::v(None, c, f, i, i + 1));
                i += 1;
            }
            continue;
        }
        let (c1, c2) = (ch(i + 1), ch(i + 2));
        let before = |back: usize| i.checked_sub(back).map_or('\0', ch);
        // a part of the word ends before this h: "op-halen", "uit-halen", "vast-houden",
        // "recht-hoek", "groot-heid"
        let h_apart = (c == 'p' && i == 1 && before(1) == 'o') || (c == 't' && (before(1) == 's' || (before(1) == 'h' && before(2) == 'c') || (before(1) == 'i' && before(2) == 'u') || (c2 == 'e' && ch(i + 3) == 'i' && ch(i + 4) == 'd')));
        let u = if c == 's' && c1 == 'c' && c2 == 'h' {
            // "-isch", "-ische" are [is], [isə]; elsewhere sch is [sx]
            let isch = i > 0 && ch(i - 1) == 'i' && (i + 3 == n || (i + 4 == n && ch(i + 3) == 'e'));
            if isch { Unit::c(&["s"], i, i + 3) } else { Unit::c(&["s", "x"], i, i + 3).closing() }
        } else if c == 't' && c1 == 's' && c2 == 'j' {
            Unit::c(&["tʃ"], i, i + 3)
        } else if c == 'c' && c1 == 'h' {
            Unit::c(&["x"], i, i + 2).closing()
        } else if c == 'n' && c1 == 'g' && !(i + 2 < n && ((i == 2 && starts_with("aang")) || (i == 1 && (starts_with("ing") || starts_with("ong"))))) {
            // not in "in-gang", "on-geluk", "aan-gaan": there the n and the g are each said
            let mut u = Unit::c(&["ŋ"], i, i + 2).closing();
            u.split = true;
            u.ng = true;
            u
        } else if c == 'n' && c1 == 'k' {
            Unit::c(&["ŋ"], i, i + 1)
        } else if c == 's' && c1 == 'j' {
            // "kus-je", "tas-je": the vowel before is short (a long one is written double: "baasje")
            Unit::c(&["ʃ"], i, i + 2).closing()
        } else if c == 't' && c1 == 'h' && !h_apart {
            Unit::c(&["t"], i, i + 2)
        } else if c == 'p' && c1 == 'h' && !h_apart {
            Unit::c(&["f"], i, i + 2)
        } else if c == 'h' && i + 1 == n && seen_vowel {
            // "joh", "bah": a last h is written, not said, and the vowel is short
            Unit::c(&[], i, i + 1)
        } else if c == 'q' && c1 == 'u' {
            Unit::c(&["k", "ʋ"], i, i + 2)
        } else if c == 'c' && c1 == 'k' {
            Unit::c(&["k"], i, i + 2).closing()
        } else if c == 'd' && c1 == 't' {
            Unit::c(&["t"], i, i + 2)
        } else if c == 't' && c1 == 'i' && c2 == 'e' && (i + 3 == n || (i + 4 == n && ch(i + 3) == 's')) && seen_vowel && ch(i.wrapping_sub(1)) != 's' {
            // "politie", "vakantie": [tsi]
            Unit::c(&["t", "s"], i, i + 1)
        } else if c == 't' && c1 == 'i' && c2 == 'o' && ch(i + 3) == 'n' && seen_vowel && ch(i.wrapping_sub(1)) != 's' {
            // "station", "nationaal": [ʃ], and the i is not a syllable
            Unit::c(&["ʃ"], i, i + 2)
        } else if c == 'c' && c1 == 'c' && "eiy".contains(c2) {
            Unit::c(&["k", "s"], i, i + 2).closing()
        } else if c == 'c' && ("eiy".contains(c1)) {
            Unit::c(&["s"], i, i + 1)
        } else if c == 'x' {
            Unit::c(consonant(c), i, i + 1).closing()
        } else if c1 == c && consonant(c).len() == 1 {
            let mut u = Unit::c(consonant(c), i, i + 2).closing();
            u.split = true;
            u
        } else {
            Unit::c(consonant(c), i, i + 1)
        };
        i = u.b.max(i + 1);
        out.push(u);
    }
    out
}

/// One syllable of a word as the rules read it.
#[derive(Clone, Debug, Default)]
struct Syl {
    onset: Vec<&'static str>,
    nucleus: &'static str,
    coda: Vec<&'static str>,
    /// where its letters start in the word
    text: usize,
    /// an unstressed prefix (be-, ge-, ver-, her-, ont-)
    prefix: bool,
    /// its vowel is written with the word's stress ([`Letter::stress`])
    marked: bool,
    stressed: bool,
}

/// Two consonants that start a syllable together between vowels ("ze-bra", "a-pril"): a stop or
/// fricative and a liquid, or kw, tw, dw, zw. An s stays behind ("kos-ten").
fn cluster(a: &Unit, b: &Unit) -> bool {
    if a.sounds.len() != 1 || b.sounds.len() != 1 || a.closes || a.split || b.split {
        return false;
    }
    let (x, y) = (a.sounds[0], b.sounds[0]);
    (matches!(x, "p" | "b" | "t" | "d" | "k" | "ɣ" | "f" | "v") && matches!(y, "ɾ" | "l") && !(matches!(x, "t" | "d") && y == "l")) || (matches!(x, "k" | "t" | "d" | "z") && y == "ʋ")
}

/// Whether the consonants before a word's first vowel can start a Dutch word: what may follow a
/// prefix ("be-staan", "ge-schreven", not "be-nzine").
fn valid_onset(us: &[&Unit]) -> bool {
    let s_first = |u: &Unit| u.sounds.first() == Some(&"s") && !u.split;
    match us {
        [] => true,
        [a] => !a.split && !a.ng && a.sounds != ["k", "s"] && a.sounds != ["ŋ"],
        [a, b] => !b.split && !b.ng && (s_first(a) || cluster(a, b) || (a.sounds == ["k"] && b.sounds == ["n"])),
        [a, b, c] => s_first(a) && a.sounds.len() == 1 && cluster(b, c),
        _ => false,
    }
}

fn devoiced(s: &'static str) -> &'static str {
    match s {
        "b" => "p",
        "d" => "t",
        "ɣ" => "x",
        "v" => "f",
        "z" => "s",
        "ʋ" => "w",
        s => s,
    }
}

/// The letters after a final "e" that leave it a schwa ("lopen", "tafel", "lopend", "wereld").
const SCHWA_TAILS: &[&str] = &["", "n", "l", "r", "m", "ns", "rs", "ls", "ms", "nd", "rd", "ld", "md", "nds", "rds", "rt", "lt", "mt"];

/// The letters of `w` from `from` on, when they are few enough to be an ending (a longer tail
/// comes back cut short, and matches none: a word of any length costs the same to read).
fn tail(w: &[Letter], from: usize) -> String {
    w[from.min(w.len())..].iter().take(7).map(|l| l.c).collect()
}

/// Whether the last vowel of `w` is a schwa when it ends a word of more than one syllable.
fn final_schwa(w: &[Letter], u: &Unit) -> bool {
    if u.fixed.is_some() {
        return false;
    }
    let tail = tail(w, u.b);
    let before = u.a.checked_sub(1).map_or('\0', |p| w[p].c);
    match u.single {
        'e' if u.force == Force::None => {
            SCHWA_TAILS.contains(&tail.as_str())
                // "alles", "dames", "meisjes"; not "adres", "succes", "prinses"
                || (tail == "s" && !matches!(before, 'r' | 'c') && !(before == 's' && u.a >= 2 && w[u.a - 2].c == 'n'))
        }
        // "-ig": "gelukkig", "twintig"
        'i' if u.force == Force::None => tail == "g",
        _ => false,
    }
}

/// A word's letters → syllables, appended to `out`; `off` is where `w` starts in the whole word.
fn read(w: &[Letter], off: usize, out: &mut Vec<Syl>) {
    read_after(w, off, out, 0);
}

/// [`read`], `prefixes` unstressed prefixes into the word: two at most ("ver-ont-schuldigen"), so
/// that a word of any length is read in a loop's time and depth ("gegegege…").
fn read_after(w: &[Letter], off: usize, out: &mut Vec<Syl>, prefixes: usize) {
    // an unstressed prefix, then the rest as a word of its own
    const PREFIXES: &[(&str, &[&str], &str, &[&str])] =
        &[("be", &["b"], "ə", &[]), ("ge", &["ɣ"], "ə", &[]), ("ver", &["v"], "ə", &["ɾ"]), ("her", &["h"], "ɛ", &["ɾ"]), ("ont", &[], "ɔ", &["n", "t"])];
    for (p, onset, nucleus, coda) in PREFIXES.iter().filter(|_| prefixes < 2) {
        let n = p.chars().count();
        if w.len() <= n || !p.chars().zip(w).all(|(c, l)| l.c == c && !l.brk && l.force == Force::None && !l.stress) {
            continue;
        }
        let rest = &w[n..];
        let us = units(rest);
        let vowels: Vec<&Unit> = us.iter().filter(|u| u.vowel).collect();
        let Some(first) = vowels.first() else { continue };
        let lead: Vec<&Unit> = us.iter().take_while(|u| !u.vowel).collect();
        let ok = if lead.is_empty() {
            if n == 2 {
                // "ge-acht", "be-oordelen", "ge-ërfd"; not "geen", "geur", "beide"
                rest[0].brk || matches!(rest[0].c, 'a' | 'o')
            } else {
                vowels.len() >= 2
            }
        } else {
            valid_onset(&lead)
        };
        // "beter", "geven", "verder", "bezig": no prefix, the rest would be one schwa syllable.
        // But a verb's stem is one: "ver-teld", "ge-beld", "be-kend", "ver-telt", and after ver-
        // and her- "ver-tel", "her-stel" ("gevel", "bedel" have none)
        let stem = vowels.len() == 1 && first.single == 'e' && {
            let t = tail(rest, first.b);
            matches!(t.as_str(), "ld" | "nd" | "rd" | "lt" | "nt" | "rt") || (n == 3 && t == "l")
        };
        if !ok || (vowels.len() == 1 && final_schwa(rest, first) && !stem) {
            continue;
        }
        // "her-halen", "her-kend"; not "herberg", "hertog", "herrie"
        if *p == "her" && vowels.len() == 1 && !stem {
            continue;
        }
        out.push(Syl { onset: onset.to_vec(), nucleus, coda: coda.to_vec(), text: off, prefix: true, marked: false, stressed: false });
        return read_after(rest, off + n, out, prefixes + 1);
    }
    // a first part before a prefix, each read as a word: "on-bekend", "af-gebeld", "voor-gesteld",
    // "over-gebleven" (not "op-geven": "geven" has no prefix)
    const PARTS: &[&str] = &["on", "aan", "af", "in", "op", "uit", "om", "mee", "toe", "voor", "na", "door", "bij", "weg", "neer", "over", "onder"];
    for p in PARTS.iter().filter(|_| prefixes == 0) {
        let n = p.chars().count();
        if w.len() < n + 4 || !p.chars().zip(w).all(|(c, l)| l.c == c && !l.brk && l.force == Force::None && !l.stress) {
            continue;
        }
        let mut rest = Vec::new();
        read_after(&w[n..], off + n, &mut rest, 1);
        if rest.first().is_some_and(|s| s.prefix) {
            read_after(&w[..n], off, out, 2);
            out.append(&mut rest);
            return;
        }
    }

    let us = units(w);
    let vs: Vec<usize> = us.iter().enumerate().filter(|(_, u)| u.vowel).map(|(i, _)| i).collect();
    let n = vs.len();
    let sounds = |r: std::ops::Range<usize>| -> Vec<&'static str> { us[r].iter().flat_map(|u| u.sounds.iter().copied()).collect() };
    // this syllable's onset and where it is written, decided with the syllable before
    let mut onset = vs.first().map(|&v| sounds(0..v)).unwrap_or_default();
    let mut text = 0;
    for (k, &v) in vs.iter().enumerate() {
        let u = &us[v];
        // the consonants up to the next vowel: which stay here, and where the next syllable is written
        let (coda_end, closed, next_text) = match vs.get(k + 1) {
            None => (us.len(), us.len() > v + 1, w.len()),
            Some(&nv) => {
                let run = nv - v - 1;
                let cut = |i: usize| if us[i].split { us[i].a + 1 } else { us[i].a };
                if run == 0 {
                    (v + 1, false, us[nv].a)
                } else if us[nv - 1].ng {
                    (nv, true, cut(nv - 1))
                } else if run == 1 {
                    (v + 1, us[v + 1].closes, cut(v + 1))
                } else {
                    let s = if cluster(&us[nv - 2], &us[nv - 1]) { nv - 2 } else { nv - 1 };
                    (s, s > v + 1 || us[s].closes, cut(s))
                }
            }
        };
        let coda = sounds(v + 1..coda_end);
        let next_onset: Vec<&'static str> = vs.get(k + 1).map(|&nv| sounds(coda_end..nv)).unwrap_or_default();
        // "duw", "uw": [y] before w
        let before_w = us.get(v + 1).is_some_and(|c| c.sounds == ["ʋ"]);
        let last = k + 1 == n;
        let tail = tail(w, u.b);
        // the syllable after this one is the word's last, a schwa, and starts with a consonant
        // other than these: the stem's stressed syllable is here, so its e is no schwa
        let before_last_schwa = |not: &[&str]| k + 2 == n && final_schwa(w, &us[vs[k + 1]]) && us[vs[k + 1]].single == 'e' && next_onset.first().is_some_and(|c| !not.contains(c));
        let nucleus: &'static str = if let Some(ipa) = u.fixed {
            // "-lijk": "moeilijk", "eindelijke"
            let lijk = ipa == "ɛi" && k > 0 && u.a > 0 && w[u.a - 1].c == 'l' && w[u.a].c == 'i' && matches!(tail.as_str(), "k" | "ke" | "ken" | "ker" | "kere" | "ks" | "kst" | "kste" | "kheid" | "kheden");
            if lijk { "ə" } else { ipa }
        } else {
            match (u.single, u.force) {
                (_, Force::Schwa) => "ə",
                (_, Force::Long) => "e",
                (_, Force::Short) => "ɛ",
                ('e', _) => {
                    // a diminutive's t before j doesn't make the syllable full ("vogel-tje", "bloeme-tje")
                    let dim = next_onset.first() == Some(&"j") && matches!(coda.as_slice(), ["t"] | ["ɾ", "t"] | ["l", "t"] | ["n", "t"]);
                    // "wandel-de", "luister-de", "lekker-ste"; not "op-mer-ken", "om-hel-zen", "mo-men-ten"
                    let weak = matches!(coda.as_slice(), ["ɾ"] | ["l"] | ["n"]) && coda_end == v + 2 && !us[v + 1].closes && !before_last_schwa(&["d", "s"]);
                    // "lekker-ste", "boven-ste"
                    let weak = weak || (matches!(coda.as_slice(), ["ɾ", "s"] | ["l", "s"] | ["n", "s"]) && next_onset == ["t"] && before_last_schwa(&[]));
                    // "kin-de-ren", "te-le-foon"; not "op-ge-ven", "mee-ne-men", "pro-ble-men"
                    let open = !closed && !before_last_schwa(&["ɾ", "l", "n"]);
                    let schwa = if last {
                        !closed || (n > 1 && final_schwa(w, u))
                    } else {
                        k > 0 && !us[v + 1].vowel && (open || weak || dim)
                    };
                    if schwa {
                        "ə"
                    } else if closed {
                        "ɛ"
                    } else {
                        "e"
                    }
                }
                // "-ig", "-ige", "-igen": [əx], [əɣə]
                ('i', _) if k > 0 && matches!(tail.as_str(), "g" | "ge" | "gen" | "ger" | "gt" | "gd" | "gde" | "gden" | "gst" | "gste" | "gheid") => "ə",
                ('a', _) => if closed { "ɑ" } else { "a" },
                // The vowel of -isch stays [i] with and without the following -e.
                ('i', _) if k > 0 && tail == "sch" => "i",
                ('i', _) => if closed { "ɪ" } else { "i" },
                ('o', _) => if closed { "ɔ" } else { "o" },
                ('u', _) => if closed && !before_w { "œ" } else { "y" },
                _ => "i", // y
            }
        };
        let marked = w[u.a..u.b].iter().any(|l| l.stress);
        out.push(Syl { onset: std::mem::replace(&mut onset, next_onset), nucleus, coda, text: off + text, prefix: false, marked, stressed: false });
        text = next_text;
    }
}

/// Words that take no stress of their own.
const CLITICS: &[&str] = &["en", "in", "op", "van", "er", "om", "of", "is", "als", "met"];

/// A last syllable that takes the stress ("muziek", "papier", "student", "natuur").
const STRESSED_ENDS: &[&str] = &["aal", "eel", "ier", "eur", "ief", "iek", "ist", "teit", "uur", "oen", "ant", "ent", "tion", "tions", "theek"];

/// Words the rules misread, respelled so that they read them right: ə is a schwa, è a short e,
/// é a long one with the stress, and ˈ puts the stress on the vowel after it.
#[rustfmt::skip]
const RESPELLED: &[(&str, &str)] = &[
    // little words, and the ones written with an apostrophe
    ("het", "hət"), ("een", "ən"), ("'t", "ət"), ("'k", "ək"), ("'n", "ən"), ("'s", "əs"), ("'m", "əm"), ("'r", "ər"), ("'ns", "əns"),
    ("m'n", "mən"), ("z'n", "zən"), ("d'r", "dər"), ("zo'n", "zoon"), ("oh", "oo"), ("ah", "aa"),
    ("eraan", "èraan"), ("erin", "èrin"), ("erop", "èrop"), ("eruit", "èruit"), ("erover", "èrover"), ("jezelf", "jəzelf"), ("mezelf", "məzelf"),
    // a first syllable that is a schwa, or a prefix that isn't one
    ("bijzonder", "biezˈonder"), ("bijzondere", "biezˈondere"), ("tevreden", "təvréden"), ("terug", "tərug"), ("meteen", "məteen"),
    ("meneer", "məneer"), ("mevrouw", "məvrouw"), ("tegelijk", "təgəleik"), ("ongelijk", "ongəleik"),
    ("betere", "bˈetere"), ("bezige", "bˈezige"), ("verbeteren", "verbˈeteren"), ("verbetert", "verbˈetert"), ("verbeterd", "verbˈeterd"),
    ("hersenen", "hˈèrsənən"), ("hersens", "hˈèrsəns"), ("ademen", "adəmen"),
    // a last e that is no schwa
    ("bekende", "bəkènde"), ("bevel", "bəvèl"), ("bestel", "bəstèl"), ("herken", "herkˈèn"), ("hotel", "hotˈèl"), ("model", "modˈèl"),
    ("modern", "modˈèrn"), ("moderne", "modˈèrne"), ("dankjewel", "dankjewˈèl"), ("hoewel", "hoewˈèl"), ("zowel", "zowˈèl"), ("jawel", "jawˈèl"),
    ("vaarwel", "vaarwˈèl"), ("zover", "zovˈèr"), ("weekend", "wiekènt"), ("concert", "consˈèrt"), ("dessert", "dessˈèrt"), ("expert", "expˈèr"), ("alert", "alˈèrt"),
    ("proberen", "probéren"), ("studeren", "studéren"),
    // where the stress is
    ("telefoon", "telefˈoon"), ("adres", "adrˈès"), ("adressen", "adrˈèssen"), ("probleem", "problˈeem"), ("problemen", "problˈemen"),
    ("vandaag", "vandˈaag"), ("wanneer", "wannˈeer"), ("waarom", "waarˈom"), ("minuut", "minˈuut"), ("vriendin", "vriendˈin"),
    ("voorbij", "voorbˈij"), ("elkaar", "elkˈaar"), ("opnieuw", "opnˈieuw"), ("omdat", "omdˈat"), ("kapot", "kapˈot"), ("gitaar", "gitˈaar"),
    ("overal", "overˈal"), ("hallo", "hallˈo"), ("alleen", "allˈeen"), ("ongeveer", "ongevˈeer"), ("helemaal", "helemˈaal"),
    ("alsjeblieft", "alsjeblˈieft"), ("alstublieft", "alstublˈieft"), ("museum", "muséum"), ("collega", "colléga"), ("misschien", "mischˈien"),
    ("september", "septˈember"), ("oktober", "oktˈober"), ("november", "novˈember"), ("december", "decˈember"), ("april", "aprˈil"),
    ("augustus", "augˈustus"), ("januari", "januˈari"), ("februari", "februˈari"), ("theater", "theˈater"), ("natuurlijk", "natˈuurlijk"),
    // loans
    ("chef", "sjef"), ("chocola", "sjokola"), ("chocolade", "sjokolade"), ("machine", "masjine"), ("douche", "doesje"),
];

/// A word's respelling: its own, or with a plural s the one of the word without it ("hotels",
/// "chefs"; not "eens", which isn't "een" and an s).
fn respelled(word: &str) -> Option<String> {
    let find = |w: &str| RESPELLED.iter().find(|(k, _)| *k == w).map(|(_, re)| *re);
    find(word).map(str::to_string).or_else(|| word.strip_suffix('s').filter(|w| w.chars().count() >= 4).and_then(find).map(|re| format!("{re}s")))
}

/// A word's letters, and where each one is in the typed word (in chars): an apostrophe or any
/// other mark between two letters stays with the text around it.
fn letters_of(word: &str) -> (Vec<Letter>, Vec<usize>) {
    let mut letters = Vec::new();
    let mut at = Vec::new();
    let mut stress = false;
    for (i, c) in word.chars().enumerate() {
        if c == 'ĳ' || c == 'Ĳ' {
            for l in ['i', 'j'] {
                letters.push(Letter { c: l, brk: false, force: Force::None, stress: std::mem::take(&mut stress) });
                at.push(i);
            }
        } else if let Some(mut l) = letter(c) {
            l.stress |= std::mem::take(&mut stress);
            letters.push(l);
            at.push(i);
        } else if c == 'ˈ' {
            // in a respelling: the stress is on the vowel after it
            stress = true;
        }
    }
    (letters, at)
}

/// Letters typed as a base letter and a combining accent (as decomposed text has them) → the one
/// letter the rules read: e + ◌̈ is ë, e + ◌́ is é.
fn normalize_nfc(text: &str) -> std::borrow::Cow<'_, str> {
    const MARKS: [char; 5] = ['\u{0300}', '\u{0301}', '\u{0302}', '\u{0308}', '\u{0327}'];
    if !text.contains(MARKS) {
        return std::borrow::Cow::Borrowed(text);
    }
    let composed = |base: char, mark: char| -> Option<char> {
        let lower = base.to_lowercase().next()?;
        let row = match mark {
            '\u{0300}' => "aàeèiìoòuù",
            '\u{0301}' => "aáeéiíoóuú",
            '\u{0302}' => "aâeêiîoôuû",
            '\u{0308}' => "aäeëiïoöuü",
            '\u{0327}' => "cç",
            _ => return None,
        };
        let mut pairs = row.chars();
        while let (Some(b), Some(c)) = (pairs.next(), pairs.next()) {
            if b == lower {
                return if base.is_uppercase() { c.to_uppercase().next() } else { Some(c) };
            }
        }
        None
    };
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match chars.peek().and_then(|m| composed(c, *m)) {
            Some(one) => {
                out.push(one);
                chars.next();
            }
            None => out.push(c),
        }
    }
    std::borrow::Cow::Owned(out)
}

/// Final devoicing ("hand" [hɑnt], "heb" [hɛp]), a w after a vowel as [w], and a sound written
/// twice across a syllable break said once.
fn finish(syls: &mut [Syl]) {
    for k in 0..syls.len() {
        let mut coda: Vec<&'static str> = Vec::with_capacity(syls[k].coda.len());
        for s in syls[k].coda.iter().map(|s| devoiced(s)) {
            if coda.last() != Some(&s) {
                coda.push(s);
            }
        }
        if let Some(next) = syls.get(k + 1).and_then(|n| n.onset.first())
            && coda.last().is_some_and(|c| c == next || devoiced(next) == *c && *c != "w")
        {
            coda.pop();
        }
        syls[k].coda = coda;
        syls[k].onset.dedup();
    }
}

fn stress(syls: &mut [Syl], letters: &[Letter], key: &str) {
    // an acute says where it is ("vóór", "café")
    if let Some(k) = syls.iter().rposition(|s| s.marked) {
        syls[k].stressed = true;
        return;
    }
    if CLITICS.contains(&key) {
        return;
    }
    let n = syls.len();
    let full = |s: &Syl| !s.prefix && s.nucleus != "ə";
    let word: String = letters.iter().map(|l| l.c).collect();
    let mut at = syls.iter().position(full);
    if n >= 2 && at.is_some() {
        let before = |back: usize| n.checked_sub(back).filter(|&k| full(&syls[k]));
        if STRESSED_ENDS.iter().any(|e| word.ends_with(e)) {
            at = before(1).or(at);
        } else if ["tie", "ties", "isch", "enten", "anten", "isten"].iter().any(|e| word.ends_with(e)) {
            at = before(2).or(at);
        } else if word.ends_with("ische") {
            at = before(3).or(at);
        }
    }
    if let Some(k) = at {
        syls[k].stressed = true;
    }
}

/// A word read: its syllables, and each one's part of the spelling as typed.
struct Parsed {
    syls: Vec<Syl>,
    texts: Vec<String>,
    /// the consonants of a word without a vowel ("pff")
    bare: Vec<&'static str>,
}

fn parse(typed: &str) -> Parsed {
    let typed: Vec<char> = typed.chars().map(|c| if c == '’' { '\'' } else { c }).collect();
    // "auto's", "oma's": the vowel stays long, the s joins it
    let plural = matches!(typed.as_slice(), [stem @ .., '\'', 's' | 'S'] if stem.iter().any(|c| is_letter(*c)));
    let stem_len = if plural { typed.len() - 2 } else { typed.len() };
    let key: String = typed[..stem_len].iter().collect::<String>().to_lowercase();
    let stem = key.as_str();
    let (own, at) = letters_of(&typed[..stem_len].iter().collect::<String>());
    // each syllable's part of the typed word, from its first letter to the next one's
    let texts_of = |syls: &[Syl]| -> Vec<String> {
        let start = |k: usize| if k == 0 { 0 } else { syls.get(k).and_then(|s| at.get(s.text)).copied().unwrap_or(typed.len()) };
        (0..syls.len()).map(|k| typed[start(k)..if k + 1 == syls.len() { typed.len() } else { start(k + 1).max(start(k)) }].iter().collect()).collect()
    };
    let mut syls = Vec::new();
    let texts;
    if let Some(re) = respelled(stem) {
        let (letters, _) = letters_of(&re);
        read(&letters, 0, &mut syls);
        finish(&mut syls);
        stress(&mut syls, &letters, stem);
        // the spelling as the rules split it, when that is as many syllables; else the word on
        // its first note
        let mut plain = Vec::new();
        read(&own, 0, &mut plain);
        texts = if plain.len() == syls.len() {
            texts_of(&plain)
        } else {
            let mut t = vec![typed.iter().collect::<String>()];
            t.resize(syls.len(), "~".to_string());
            t
        };
    } else {
        read(&own, 0, &mut syls);
        finish(&mut syls);
        stress(&mut syls, &own, stem);
        texts = texts_of(&syls);
    }
    if plural && let Some(last) = syls.last_mut() {
        last.coda.push("s");
    }
    let bare = if syls.is_empty() { units(&own).iter().flat_map(|u| u.sounds.iter().copied()).collect() } else { Vec::new() };
    Parsed { syls, texts, bare }
}

fn consonant_segment(ipa: &str) -> Segment {
    let stop = matches!(ipa, "p" | "t" | "k");
    Segment { ipa: ipa.to_string(), stress: Some(0), aspirated: stop.then_some(true), vot: stop.then_some(STOP_VOT), short_ramp: stop.then_some(true), ..Default::default() }
}

/// How long a spoken vowel is beside what the duration rules give its symbol: they are English's,
/// where [ɑ] and [ɔ] are long vowels, and in Dutch they are the short ones.
fn spoken_length(ipa: &str) -> Option<f64> {
    match ipa {
        "ɑ" | "ɔ" => Some(0.65),
        "ɛ" => Some(0.9),
        "œ" => Some(1.5),
        "e" | "ø" => Some(1.1),
        _ => None,
    }
}

fn vowel_segment(s: &Syl, spoken: bool) -> Segment {
    // Give ij/ei and ou/au their targets and timing here. A bare ɛi or ɑu in a
    // hand-written score must keep its old reading. The shared inventory already has ui (œy).
    let vowel_pair = matches!(s.nucleus, "ɛi" | "ɑu");
    Segment {
        ipa: s.nucleus.to_string(),
        stress: Some(u8::from(s.stressed)),
        vowel_pair,
        inherent_ms: (spoken && vowel_pair).then_some([230.0, 120.0]),
        length: if spoken { spoken_length(s.nucleus) } else { None },
        ..Default::default()
    }
}

/// One word, as typed, to segments with stress.
pub fn word(typed: &str) -> Vec<Segment> {
    let p = parse(&normalize_nfc(typed));
    let mut out: Vec<Segment> = p.bare.iter().map(|c| consonant_segment(c)).collect();
    for s in &p.syls {
        out.extend(s.onset.iter().map(|c| consonant_segment(c)));
        out.push(vowel_segment(s, true));
        out.extend(s.coda.iter().map(|c| consonant_segment(c)));
    }
    out
}

/// One word's sung syllables, split where Dutch spelling splits them ("zit-ten", "la-chen",
/// "ge-ge-ven").
fn sung_syllables(typed: &str) -> Vec<Syllable> {
    let p = parse(typed);
    p.syls
        .iter()
        .zip(p.texts)
        .map(|(s, text)| Syllable {
            text,
            onset: s.onset.iter().map(|c| consonant_segment(c)).collect(),
            nucleus: vowel_segment(s, false),
            coda: s.coda.iter().map(|c| consonant_segment(c)).collect(),
            offglide_share: matches!(s.nucleus, "ɛi" | "œy" | "ɑu").then_some(OFFGLIDE_SHARE),
            ..Default::default()
        })
        .collect()
}

/// The Dutch front end for the lyrics router ([`super::syllables::read_lyrics`]). Dutch is
/// written in Latin letters, so the router can't tell it from English by script: the player
/// chooses it ([`Lang`]). An apostrophe stays in the word ("'t", "m'n", "auto's"), and typed
/// hyphens split a word your way: each part is read as a word ("op-eten").
pub struct Dutch;

impl FrontEnd for Dutch {
    fn starts(&self, c: char) -> bool {
        is_letter(c) || c == '\''
    }
    fn continues(&self, c: char) -> bool {
        self.starts(c) || c == '-'
    }
    fn word(&self, tok: &str) -> Vec<Syllable> {
        tok.split('-').filter(|p| p.chars().any(is_letter)).flat_map(sung_syllables).collect()
    }
}

/// Pinyin beside Dutch. Both write an acute and a grave: in a Dutch lyric "hé", "hè" and "én" are
/// Dutch words, so pinyin needs a tone digit or a marked vowel Dutch doesn't write ("ni3",
/// "nǐ", "mā", "lǜ").
pub struct PinyinBesideDutch;

impl FrontEnd for PinyinBesideDutch {
    fn starts(&self, c: char) -> bool {
        Pinyin.starts(c)
    }
    fn continues(&self, c: char) -> bool {
        Pinyin.continues(c)
    }
    fn claims(&self, word: &str) -> bool {
        word.chars().any(|c| c.is_ascii_digit() || (!is_letter(c) && c.to_lowercase().any(|l| tone_mark(l).is_some()))) && Pinyin.claims(word)
    }
    fn word(&self, word: &str) -> Vec<Syllable> {
        Pinyin.word(word)
    }
}

/// Give the router a fresh start at the n of "hallo-nǐ". Otherwise Dutch scans through the
/// hyphen and takes the n before pinyin can claim it. Keep Dutch splits and lone holds intact.
pub(crate) fn normalize_lyrics(text: &str) -> std::borrow::Cow<'_, str> {
    let mut text = normalize_nfc(text);
    let mut start = 0;
    while let Some(dash) = text[start..].find('-') {
        start += dash + 1;
        let part = text[start..].split(|c| c != '’' && !Pinyin.continues(c)).next().unwrap_or_default();
        if PinyinBesideDutch.claims(&normalize_apostrophes(part))
            && text[..start - 1].trim_end_matches('-').ends_with(|c| Dutch.starts(c) || c == '’')
        {
            text.to_mut().replace_range(start - 1..start, " ");
        }
    }
    text
}

/// Lyrics → sung syllables with Latin script read as Dutch ([`Lang::Nl`]); other scripts are
/// routed as usual, and no dictionary is needed.
pub fn lyrics_to_syllables(text: &str) -> Vec<Syllable> {
    lyrics_in(text, &|_: &str, _: bool| Vec::<Segment>::new(), &MandarinLexicon::new(), Lang::Nl)
}

/// Dutch text → phrases of segments. Phrase punctuation breaks phrases as in English, a question
/// mark asks; numbers are read out ("1.923,5" → "duizend negen honderd drie en twintig komma vijf").
pub fn to_phrases(text: &str) -> Vec<Phrase> {
    let normalized = spoken_text(text);
    let mut phrases = Vec::new();
    // Each run of punctuation follows the text it ends. Expand decimal commas before splitting.
    for pair in split_keeping(&normalized, is_phrase_punct).chunks(2) {
        let (segments, words) = said(&pair[0]);
        if segments.is_empty() {
            continue;
        }
        let delim = pair.get(1).map_or("", String::as_str);
        let pause = if delim.contains(['.', '!', '?']) {
            0.35
        } else if !delim.is_empty() {
            0.18
        } else {
            0.3
        };
        let intonation = if delim.contains('?') { Intonation::Question } else { Intonation::Statement };
        phrases.push(Phrase { segments, intonation, pause, words });
    }
    phrases
}

fn spoken_text(text: &str) -> String {
    expand_numbers(&normalize_apostrophes(&normalize_nfc(text)))
}

/// Read a stretch of normalized text. A hyphen separates compound parts, an apostrophe stays.
fn said(text: &str) -> (Vec<Segment>, Vec<String>) {
    let mut segments = Vec::new();
    let mut words = Vec::new();
    for w in text.split(|c| !(is_letter(c) || c == '\'')).filter(|w| w.chars().any(is_letter)) {
        let mut ws = word(w);
        let Some(last) = ws.last_mut() else { continue };
        last.word_end = Some(true);
        segments.append(&mut ws);
        words.push(w.to_lowercase());
    }
    (segments, words)
}

/// Dutch words and numbers inside a Mandarin phrase, with the same word ends as in Speak.
pub fn speak_words(text: &str) -> (Vec<Segment>, Vec<String>) {
    said(&spoken_text(text))
}

// ---------------------------------------------------------------- numbers
const SMALL: [&str; 20] = [
    "nul", "één", "twee", "drie", "vier", "vijf", "zes", "zeven", "acht", "negen", "tien", "elf", "twaalf", "dertien", "veertien", "vijftien", "zestien", "zeventien", "achttien", "negentien",
];
const TENS: [&str; 10] = ["", "tien", "twintig", "dertig", "veertig", "vijftig", "zestig", "zeventig", "tachtig", "negentig"];
const SCALES: [(u64, &str); 3] = [(1_000_000_000, "miljard"), (1_000_000, "miljoen"), (1_000, "duizend")];

fn below_thousand(n: u64, out: &mut Vec<&'static str>) {
    let (h, r) = ((n / 100) as usize, (n % 100) as usize);
    // "honderd" and "duizend" stand alone for one hundred and one thousand
    if h > 1 {
        out.push(SMALL[h]);
    }
    if h > 0 {
        out.push("honderd");
    }
    if r >= 20 {
        // the ones come first: "drie en twintig"
        if r % 10 > 0 {
            out.push(SMALL[r % 10]);
            out.push("en");
        }
        out.push(TENS[r / 10]);
    } else if r > 0 {
        out.push(SMALL[r]);
    }
}

/// Digits → Dutch number words, written apart so the spelling rules read each (digit by digit
/// past the billions).
fn number_words(digits: &str) -> String {
    let d = digits.trim_start_matches('0');
    if d.is_empty() {
        return SMALL[0].into();
    }
    let Some(mut n) = d.parse::<u64>().ok().filter(|n| *n < 1_000_000_000_000) else {
        return digits.bytes().map(|b| SMALL[(b - b'0') as usize]).collect::<Vec<_>>().join(" ");
    };
    let mut out = Vec::new();
    for (scale, name) in SCALES {
        let q = n / scale;
        if q > 0 {
            if !(scale == 1_000 && q == 1) {
                below_thousand(q, &mut out);
            }
            out.push(name);
            n %= scale;
        }
    }
    below_thousand(n, &mut out);
    out.join(" ")
}

/// Numbers in text → words. A dot before three digits groups thousands ("1.000"), a comma
/// between digits is the decimal comma ("3,05" → "drie komma nul vijf").
fn expand_numbers(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    let mut out = String::with_capacity(t.len());
    let mut i = 0;
    while i < c.len() {
        // A leading minus can be spaced ("− 3,05"), but not across a line or in "2-3".
        // Only ASCII '-' doubles as a hyphen ("A-3").
        if matches!(c[i], '-' | '−') && (i == 0 || (!digit(i - 1) && (c[i] == '−' || !is_letter(c[i - 1])))) {
            let mut j = i + 1;
            while j < c.len() && c[j].is_whitespace() && !matches!(c[j], '\n' | '\r' | '\u{B}' | '\u{C}' | '\u{85}' | '\u{2028}' | '\u{2029}') {
                j += 1;
            }
            if digit(j) {
                out.push_str(" min");
                i = j;
            }
        }
        if !digit(i) {
            out.push(c[i]);
            i += 1;
            continue;
        }
        let mut int = String::new();
        loop {
            while digit(i) {
                int.push(c[i]);
                i += 1;
            }
            if c.get(i) == Some(&'.') && digit(i + 1) && digit(i + 2) && digit(i + 3) && !digit(i + 4) {
                i += 1;
                continue;
            }
            break;
        }
        out.push(' ');
        out.push_str(&number_words(&int));
        if c.get(i) == Some(&',') && digit(i + 1) {
            i += 1;
            let mut frac = String::new();
            while digit(i) {
                frac.push(c[i]);
                i += 1;
            }
            out.push_str(" komma");
            let zeros = frac.len() - frac.trim_start_matches('0').len();
            for _ in 0..zeros {
                out.push_str(" nul");
            }
            if zeros < frac.len() {
                out.push(' ');
                out.push_str(&number_words(&frac[zeros..]));
            }
        }
        out.push(' ');
    }
    out
}
