//! German text → phoneme segments. German spelling is only half phonemic, so this is a rule
//! engine plus a short list of frequent words the rules get wrong:
//! - Short vowels are the lax ones ([ɪ ɛ ɔ ʊ y œ]), long vowels the tense ones ([iː eː oː uː yː
//!   øː]), and length follows the spelling: a doubled vowel, a lengthening `h`, `ie` (always
//!   [iː]), `ß` after the vowel and a stressed open syllable are long; two consonant letters
//!   (`ck`, `tz`, `ss`, a cluster) make it short: "Bahn" [baːn], "Bett" [bɛt], "Straße"
//!   [ʃtʁaːsə].
//! - `ch` is [x] after a back vowel and [ç] after a front one ("Buch" [buːx], "Blech" [blɛç]);
//!   `-ig` at the end of a word is [ɪç] ("König" [køːnɪç]), and `chs` is [ks] ("sechs").
//! - `s` before a vowel is voiced [z] ("Sonne", "lesen"), `ß` and `ss` are [s], `z` is [ts],
//!   `v` is [f], `w` is [v], `qu` is [kv], `sp`/`st` at the start of a word are [ʃp]/[ʃt].
//! - Final devoicing: `b d g` are [p t k] at the end of a word and before a voiceless consonant
//!   ("Rad" [ʁaːt], "gib" [giːp]).
//! - `r` is the uvular [ʁ]; the `-er` at the end of a word is the vowel [ɐ] ("Vater" [faːtɐ]),
//!   and an unstressed final `e` is [ə].
//! - A word that starts with a vowel starts with a glottal stop [ʔ], as German does.
//!
//! Stress falls on the first syllable, except behind the unstressed prefixes `be ge ver er ent
//! emp zer`, on the `ie` of `-ieren`, and on the endings `-ei -ie -tion -tät -ismus -ent -ant
//! -iv -ur -al` ("besuchen" beSUchen, "studieren" stuDIERen, "Bäckerei" bäckeREI).
//!
//! The lax [ʏ] (short ü, "Brücke") is sung as the tense [y] the inventory has; adding [ʏ] to the
//! inventory is a separate step (it needs its own articulatory targets).
//!
//! Missing: a lexicon for the words rules can't get (this is a front end, not a dictionary —
//! `WORDS` holds the frequent short ones), the vowel of `-er` in `-ern`, and German speech
//! prosody, which comes with the shared speech work.

use super::english::{Phrase, is_phrase_punct, split_keeping};
use super::inventory::phoneme;
use super::mandarin::MandarinLexicon;
use super::syllables::{FrontEnd, Lang, lyrics_in};
use crate::anatomy::human::BodyMix;
use super::{Intonation, Segment, Syllable};

/// A long vowel lasts this many times what the duration rules give it (as the IPA tokenizer
/// lengthens a vowel marked ː).
const LONG_VOWEL: f64 = 1.7;
/// A doubled consonant (or `ck`, `tz`, `ss`) lasts this many times its single inherent duration.
const GEMINATE: f64 = 1.7;

fn is_vowel_letter(c: char) -> bool {
    "aeiouäöüy".contains(c)
}

/// Vowels that make a following `ch` velar.
fn is_back_vowel(c: char) -> bool {
    "aou".contains(c)
}

fn is_letter(c: char) -> bool {
    c.is_ascii_alphabetic() || "äöüßÄÖÜẞ".contains(c)
}

fn de_lower(c: char) -> char {
    match c {
        'ẞ' => 'ß',
        c => c.to_lowercase().next().unwrap_or(c),
    }
}

/// A vowel written with more than one letter: its length in letters, its IPA (without the length
/// mark, which `length` carries) and whether it is long.
fn vowel_grapheme(w: &[char], i: usize) -> Option<(usize, &'static str, bool)> {
    let at = |k: usize, c: char| w.get(k) == Some(&c);
    let c = w[i];
    match c {
        'e' if at(i + 1, 'u') => Some((2, "ɔɪ", false)),
        'e' if at(i + 1, 'i') => Some((2, "aɪ", false)),
        'a' if at(i + 1, 'u') => Some((2, "aʊ", false)),
        'a' if at(i + 1, 'i') => Some((2, "aɪ", false)),
        'ä' if at(i + 1, 'u') => Some((2, "ɔɪ", false)),
        'i' if at(i + 1, 'e') => Some((2, "i", true)),
        'a' if at(i + 1, 'a') => Some((2, "a", true)),
        'e' if at(i + 1, 'e') => Some((2, "e", true)),
        'o' if at(i + 1, 'o') => Some((2, "o", true)),
        _ => None,
    }
}

/// The IPA of one vowel letter, lax when short and tense when long.
fn vowel_ipa(c: char, long: bool) -> &'static str {
    match (c, long) {
        ('a', true) => "a",
        ('a', false) => "a",
        ('e', true) => "e",
        ('e', false) => "ɛ",
        ('i', true) => "i",
        ('i', false) => "ɪ",
        ('o', true) => "o",
        ('o', false) => "ɔ",
        ('u', true) => "u",
        ('u', false) => "ʊ",
        ('ä', true) => "ɛ",
        ('ä', false) => "ɛ",
        ('ö', true) => "ø",
        ('ö', false) => "œ",
        ('ü', true) => "y",
        ('ü', false) => "y",
        ('y', true) => "y",
        ('y', false) => "y",
        _ => "ə",
    }
}

/// Whether the vowel at `i` is long: in an open syllable and before one consonant. German keeps a
/// long vowel in an unstressed syllable too ("studieren" [ʃtuˈdiːʁən]); the frequent short words
/// the rules would lengthen live in `WORDS`. An umlaut before `ch` is short ("Bücher"), where a
/// plain vowel is long ("Buch").
fn is_long(w: &[char], i: usize, stressed: bool) -> bool {
    let vowel = w[i];
    // -ation keeps its a short ("Nation", "Station", "Information")
    if vowel == 'a' && w[i..].iter().collect::<String>().starts_with("ation") {
        return false;
    }
    let mut k = i + 1;
    let mut run = 0;
    while k < w.len() && !is_vowel_letter(w[k]) {
        if run == 0 && w[k] == 'h' {
            // a lengthening h ("Bahn", "sehen"); it is silent
            return true;
        }
        // `ch` and the learned spellings `ph th` are one consonant to the length rule ("Buch",
        // "Methode"); `ck tz ss sch ng pf` close the syllable and count as two ("Brücke",
        // "singen", "Tisch")
        let (step, weight) = match (w[k], w.get(k + 1).copied()) {
            ('c', Some('h')) => (2, 1),
            ('p', Some('h')) | ('t', Some('h')) => (2, 1),
            ('s', Some('c')) if w.get(k + 2) == Some(&'h') => (3, 2),
            ('c', Some('k')) | ('t', Some('z')) | ('s', Some('s')) | ('p', Some('f')) | ('n', Some('g')) => (2, 2),
            _ => (1, 1),
        };
        if weight == 1 && step == 2 && w[k] == 'c' && "äöü".contains(vowel) {
            // "Bücher", "Töchter": the umlaut plural keeps its vowel short
            return false;
        }
        run += weight;
        k += step;
    }
    match run {
        0 => stressed,
        _ => run <= 1,
    }
}

/// One sound of a word: the vowel's syllable (its ordinal), the letter it starts with, and a
/// duration for a long consonant.
struct Phone {
    ipa: &'static str,
    syllable: Option<usize>,
    length: Option<f64>,
    dur: Option<f64>,
    letter: usize,
}

/// The stressed vowel's ordinal (0 = the first vowel), or None for a word without vowels.
fn stressed_vowel(w: &[char], vowels: &[usize]) -> Option<usize> {
    if vowels.is_empty() {
        return None;
    }
    let word: String = w.iter().collect();
    // function words carry no pitch accent: stressing each of them ("und DAS KIND liest SIE") made a
    // sentence sound like a word list
    if is_function_word(&word) {
        return None;
    }
    let n = vowels.len();
    // unstressed prefixes: the stress goes to the first syllable after them
    for p in ["ver", "ent", "emp", "zer", "ge", "be", "er"] {
        if n >= 2 && word.starts_with(p) && word.len() > p.len() + 1 && n >= 3 {
            return Some(1);
        }
    }
    // -ieren and its forms stress the ie
    if let Some(p) = ["ieren", "iert", "ierte", "ierten"].iter().find_map(|s| word.strip_suffix(s).map(|_| word.len() - s.len())) {
        let ord = w[..p].iter().filter(|c| is_vowel_letter(**c)).count();
        return Some(ord.min(n - 1));
    }
    // the tens: -zig and -ßig stress the syllable before them ("zwanzig", "einundzwanzig")
    if n >= 2 && (word.ends_with("zig") || word.ends_with("ßig")) {
        return Some(n - 2);
    }
    // endings that take the stress themselves
    for s in ["tion", "tät", "ismus", "ent", "ant", "iv", "ur", "al", "ei", "ie"] {
        if n >= 2 && word.ends_with(s) {
            return Some(n - 1);
        }
    }
    Some(0)
}

/// The letter positions of the vowels (one per vowel grapheme).
fn vowel_positions(w: &[char]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < w.len() {
        if is_vowel_letter(w[i]) {
            out.push(i);
            i += vowel_grapheme(w, i).map(|(l, _, _)| l).unwrap_or(1);
        } else {
            i += 1;
        }
    }
    out
}

/// Whether the consonant letter at `i` sits at the end of a syllable: a word end or before a
/// voiceless consonant (final devoicing).
fn devoiced(w: &[char], i: usize) -> bool {
    match w.get(i + 1) {
        None => true,
        Some(c) if !is_vowel_letter(*c) => matches!(c, 's' | 't' | 'p' | 'k' | 'f' | 'z' | 'ß' | 'c' | 'x'),
        _ => false,
    }
}

fn letters_to_phones(w: &[char], stressed: Option<usize>) -> Vec<Phone> {
    let mut out: Vec<Phone> = Vec::with_capacity(w.len() + 2);
    let mut nv = 0usize;
    let mut i = 0;
    let n = w.len();
    let mut last_vowel_letter: Option<char> = None;
    // a vowel-initial word starts with a glottal stop
    if w.first().is_some_and(|c| is_vowel_letter(*c)) {
        out.push(Phone { ipa: "ʔ", syllable: None, length: None, dur: None, letter: 0 });
    }
    while i < n {
        let c = w[i];
        let at = |k: usize, ch: char| w.get(k) == Some(&ch);
        // ---------------------------------------------------------------- vowels
        if is_vowel_letter(c) {
            let syl = nv;
            nv += 1;
            last_vowel_letter = Some(c);
            let stressed_here = stressed == Some(syl);
            if let Some((len, ipa, long)) = vowel_grapheme(w, i) {
                out.push(Phone { ipa, syllable: Some(syl), length: long.then_some(LONG_VOWEL), dur: None, letter: i });
                i += len;
                continue;
            }
            // -ig at the end of a word is [ɪç] ("König", "billig")
            if c == 'i' && i + 2 == n && at(i + 1, 'g') {
                out.push(Phone { ipa: "ɪ", syllable: Some(syl), length: None, dur: None, letter: i });
                i += 1;
                continue;
            }
            // a final -er is the vowel ɐ ("Vater", "größer")
            if c == 'e' && i + 2 == n && at(i + 1, 'r') && syl > 0 {
                out.push(Phone { ipa: "ɐ", syllable: Some(syl), length: None, dur: None, letter: i });
                i += 2;
                continue;
            }
            // an unstressed e is schwa: the final -e, the -en -el -em -et -es of a last syllable,
            // and any other unstressed e ("besuchen", "Bäckerei")
            let tail_e = c == 'e' && !stressed_here && (i + 1 == n || (i + 2 == n && matches!(w[i + 1], 'n' | 'l' | 'm' | 't' | 's' | 'r')) || syl > 0);
            if tail_e || (c == 'e' && !stressed_here) {
                out.push(Phone { ipa: "ə", syllable: Some(syl), length: None, dur: None, letter: i });
                i += 1;
                continue;
            }
            // before another vowel a vowel is short ("Nation" [naˈtsi̯oːn])
            let hiatus = w.get(i + 1).is_some_and(|n| is_vowel_letter(*n));
            let long = !hiatus && is_long(w, i, stressed_here);
            out.push(Phone { ipa: vowel_ipa(c, long), syllable: Some(syl), length: long.then_some(LONG_VOWEL), dur: None, letter: i });
            i += 1;
            continue;
        }
        // ---------------------------------------------------------------- consonants
        // an h after a vowel is silent and lengthened it already ("sehen", "zehn")
        if c == 'h' && i > 0 && is_vowel_letter(w[i - 1]) {
            i += 1;
            // between vowels the h is silent too, and the vowel after it starts its own syllable
            continue;
        }
        // consonant graphemes, longest first
        let (ipa, step, geminate) = if c == 't' && at(i + 1, 's') && at(i + 2, 'c') && at(i + 3, 'h') {
            ("tʃ", 4, false)
        } else if c == 'd' && at(i + 1, 's') && at(i + 2, 'c') && at(i + 3, 'h') {
            ("dʒ", 4, false)
        } else if c == 't' && at(i + 1, 'i') && at(i + 2, 'o') && at(i + 3, 'n') && i + 4 == n {
            // -tion: [tsi̯oːn], the i a short glide into the stressed o
            out.push(Phone { ipa: "ts", syllable: None, length: None, dur: None, letter: i });
            i += 1;
            continue;
        } else if c == 's' && at(i + 1, 'c') && at(i + 2, 'h') {
            ("ʃ", 3, false)
        } else if c == 'c' && at(i + 1, 'h') && at(i + 2, 's') {
            ("k", 2, false)
        } else if c == 'c' && at(i + 1, 'h') {
            // velar after a back vowel, palatal everywhere else
            let back = last_vowel_letter.is_some_and(is_back_vowel);
            (if back { "x" } else { "ç" }, 2, false)
        } else if c == 'c' && at(i + 1, 'k') {
            ("k", 2, true)
        } else if c == 'p' && at(i + 1, 'f') {
            ("pf", 2, true)
        } else if c == 't' && at(i + 1, 'z') {
            ("ts", 2, true)
        } else if c == 't' && at(i + 1, 'h') {
            ("t", 2, false)
        } else if c == 'd' && at(i + 1, 't') {
            ("t", 2, false)
        } else if c == 'p' && at(i + 1, 'h') {
            ("f", 2, false)
        } else if c == 'n' && at(i + 1, 'k') {
            ("ŋ", 1, false)
        } else if c == 'n' && at(i + 1, 'g') {
            ("ŋ", 2, false)
        } else if c == 's' && at(i + 1, 's') {
            ("s", 2, true)
        } else if c == 'ß' {
            ("s", 1, false)
        } else if c == 'g' && i + 1 == n && out.last().is_some_and(|p| p.ipa == "ɪ") {
            // the g of a final -ig ("König")
            ("ç", 1, false)
        } else {
            // sp/st at the start of a word are [ʃp]/[ʃt]
            if i == 0 && c == 's' && (at(1, 'p') || at(1, 't')) {
                out.push(Phone { ipa: "ʃ", syllable: None, length: None, dur: None, letter: i });
                i += 1;
                continue;
            }
            let single = match c {
                'b' => if devoiced(w, i) { "p" } else { "b" },
                'd' => if devoiced(w, i) { "t" } else { "d" },
                'f' => "f",
                'g' => if devoiced(w, i) { "k" } else { "g" },
                'h' => "h",
                'j' => "j",
                'k' => "k",
                'l' => "l",
                'm' => "m",
                'n' => "n",
                'p' => "p",
                'q' => "k",
                'r' => "ʁ",
                's' => if w.get(i + 1).is_some_and(|n| is_vowel_letter(*n)) { "z" } else { "s" },
                't' => "t",
                'v' => "f",
                'w' => "v",
                'x' => "ks",
                'y' => "j",
                'z' => "ts",
                'c' => "k",
                _ => "",
            };
            if single.is_empty() {
                i += 1;
                continue;
            }
            // a doubled consonant is one long consonant
            let doubled = w.get(i + 1) == Some(&c) && "bdgklmnprstf".contains(c);
            let dur = if doubled {
                let inherent = phoneme(single, BodyMix::MALE).map(|d| d.dur).unwrap_or(0.08);
                Some(GEMINATE * inherent)
            } else {
                None
            };
            out.push(Phone { ipa: single, syllable: None, length: None, dur, letter: i + usize::from(doubled) });
            i += if doubled { 2 } else { 1 };
            continue;
        };
        let dur = if geminate {
            let inherent = phoneme(ipa, BodyMix::MALE).map(|d| d.dur).unwrap_or(0.09);
            Some(GEMINATE * inherent)
        } else {
            None
        };
        out.push(Phone { ipa, syllable: None, length: None, dur, letter: i });
        i += step;
    }
    out
}

// ---------------------------------------------------------------- frequent words

/// Words the rules get wrong: frequent short ones whose vowel length or consonant the spelling
/// doesn't tell. Written in IPA, `ː` marking a long vowel and `ˈ` the stress.
#[rustfmt::skip]
const WORDS: &[(&str, &str)] = &[
    ("der", "deːɐ̯"), ("die", "diː"), ("das", "das"), ("den", "deːn"), ("dem", "deːm"), ("des", "dɛs"),
    ("ein", "aɪn"), ("und", "ʊnt"), ("oder", "ˈoːdɐ"), ("aber", "ˈaːbɐ"), ("als", "als"), ("auch", "aʊx"),
    ("auf", "aʊf"), ("aus", "aʊs"), ("bei", "baɪ"), ("mit", "mɪt"), ("nach", "naːx"), ("noch", "nɔx"),
    ("nur", "nuːɐ̯"), ("schon", "ʃoːn"), ("sehr", "zeːɐ̯"), ("mehr", "meːɐ̯"), ("so", "zoː"), ("wie", "viː"),
    ("was", "vas"), ("wer", "veːɐ̯"), ("wo", "voː"), ("wann", "van"), ("warum", "vaˈʁʊm"), ("von", "fɔn"),
    ("vom", "fɔm"), ("zum", "tsʊm"), ("zur", "tsuːɐ̯"), ("im", "ɪm"), ("in", "ɪn"), ("an", "an"), ("am", "am"),
    ("um", "ʊm"), ("es", "ɛs"), ("ich", "ɪç"), ("du", "duː"), ("er", "eːɐ̯"), ("sie", "ziː"), ("wir", "viːɐ̯"),
    ("ihr", "iːɐ̯"), ("nicht", "nɪçt"), ("nichts", "nɪçts"), ("doch", "dɔx"), ("ja", "jaː"), ("nein", "naɪn"),
    ("ist", "ɪst"), ("sind", "zɪnt"), ("war", "vaːɐ̯"), ("hat", "hat"), ("bin", "bɪn"), ("bist", "bɪst"),
    ("mich", "mɪç"), ("dich", "dɪç"), ("sich", "zɪç"), ("uns", "ʊns"), ("euch", "ɔɪç"), ("bis", "bɪs"),
    ("ab", "ap"), ("ob", "ɔp"), ("weg", "veːk"), ("man", "man"), ("bus", "bʊs"), ("typ", "tyːp"), ("zwei", "tsvaɪ"),
    ("drei", "dʁaɪ"), ("vier", "fiːɐ̯"), ("fünf", "fynf"), ("sechs", "zɛks"), ("sieben", "ˈziːbn̩"),
    ("acht", "axt"), ("neun", "nɔɪn"), ("zehn", "tseːn"), ("sehr", "zeːɐ̯"),
    // Partizipien: die Vorsilbenregel greift erst ab drei Vokalen, und "ge" allein ist zu unsicher
    ("gemacht", "gəˈmaxt"), ("gesagt", "gəˈzaːkt"), ("gesehen", "gəˈzeːən"),
    ("gegeben", "gəˈgeːbən"), ("gefunden", "gəˈfʊndən"), ("genommen", "gəˈnɔmən"),
    ("gegessen", "gəˈgɛsən"), ("gehört", "gəˈhøːɐ̯t"), ("gelesen", "gəˈleːzən"),
    ("geschrieben", "gəˈʃʁiːbən"), ("gelaufen", "gəˈlaʊfən"), ("gewesen", "gəˈveːzən"),
];

/// Words that lean on a neighbour and take no pitch accent of their own: articles, pronouns,
/// prepositions, conjunctions and the copula. Stress on them is what makes synthetic German
/// machine-gunned.
const FUNCTION_WORDS: &[&str] = &[
    "der", "die", "das", "den", "dem", "des", "ein", "eine", "einen", "einem", "einer", "eines",
    "und", "oder", "aber", "denn", "weil", "dass", "wenn", "ob", "als", "wie", "so",
    "ich", "du", "er", "sie", "es", "wir", "ihr", "mich", "dich", "uns", "euch", "sich", "man",
    "ist", "sind", "war", "waren", "bin", "bist", "hat", "haben", "hatte",
    "in", "im", "an", "am", "auf", "mit", "von", "vom", "zu", "zum", "zur", "bei", "nach", "aus",
    "für", "über", "unter", "vor", "durch", "gegen", "ohne", "um",
    "nicht", "kein", "keine", "keinen", "auch", "nur", "noch", "schon", "ja", "nein",
];

fn is_function_word(word: &str) -> bool {
    FUNCTION_WORDS.contains(&word)
}

fn exception(word: &str) -> Option<&'static str> {
    WORDS.iter().find(|(w, _)| *w == word).map(|(_, ipa)| *ipa)
}

// ---------------------------------------------------------------- syllables

/// A consonant cluster that can start a German syllable (IPA).
const ONSETS: &[&str] = &[
    "ʃpʁ", "ʃtʁ", "ʃpl", "ʃp", "ʃt", "ʃl", "ʃm", "ʃn", "ʃv", "ʃʁ", "ʃ",
    "pf", "ts", "tsv", "kv", "ks", "pʁ", "pl", "bʁ", "bl", "tʁ", "dʁ", "kʁ", "kl", "gʁ", "gl",
    "fʁ", "fl", "kn", "gn", "pn", "ʃt", "t", "p", "k", "b", "d", "g", "f", "v", "z", "s", "m",
    "n", "l", "ʁ", "h", "j", "ʔ",
];

fn is_german_onset(cluster: &[Segment]) -> bool {
    let s: String = cluster.iter().map(|c| c.ipa.as_str()).collect();
    ONSETS.contains(&s.as_str())
}

/// Syllable boundaries over a phone list, as (onset start, nucleus, end) index triples: the longest legal onset
/// starts the second syllable ("Fens-ter", "Stra-ße").
fn syllable_ranges(segs: &[Segment], nuclei: &[bool]) -> Vec<(usize, usize, usize)> {
    let vowels: Vec<usize> = nuclei.iter().enumerate().filter(|(_, n)| **n).map(|(i, _)| i).collect();
    if vowels.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut start = 0;
    for (k, &v) in vowels.iter().enumerate() {
        let mut end = segs.len();
        if let Some(&next) = vowels.get(k + 1) {
            let between = &segs[v + 1..next];
            let mut take = 0;
            for len in (1..=between.len()).rev() {
                if is_german_onset(&between[between.len() - len..]) {
                    take = len;
                    break;
                }
            }
            end = next - take;
        }
        out.push((start, v, end));
        start = end;
    }
    out
}

fn parsed_segments(w: &[char], stressed: Option<usize>) -> (Vec<Segment>, Vec<usize>, Vec<bool>) {
    let phones = letters_to_phones(w, stressed);
    let mut segs = Vec::with_capacity(phones.len());
    let mut letters = Vec::with_capacity(phones.len());
    let mut nuclei = Vec::with_capacity(phones.len());
    for p in &phones {
        let mut s = Segment { ipa: p.ipa.to_string(), length: p.length, dur: p.dur, ..Default::default() };
        if p.syllable.is_some() {
            s.stress = Some(u8::from(p.syllable == stressed));
        }
        segs.push(s);
        letters.push(p.letter);
        nuclei.push(p.syllable.is_some());
    }
    (segs, letters, nuclei)
}

/// One word, as typed, to segments with stress.
pub fn word(typed: &str, _phrase_initial: bool) -> Vec<Segment> {
    let letters: Vec<char> = typed.chars().filter(|c| is_letter(*c)).map(de_lower).collect();
    if letters.is_empty() {
        return Vec::new();
    }
    let word: String = letters.iter().collect();
    if let Some(ipa) = exception(&word) {
        let mut segs = super::ipa::tokenize_ipa(ipa);
        // an exception without a stress mark is a content word: give it one, unless it is a
        // function word, which takes none
        if !is_function_word(&word)
            && !segs.iter().any(|s| s.stress == Some(1))
            && let Some(v) = segs.iter_mut().find(|s| is_nucleus(&s.ipa))
        {
            v.stress = Some(1);
        }
        return segs;
    }
    let stressed = stressed_vowel(&letters, &vowel_positions(&letters));
    parsed_segments(&letters, stressed).0
}

/// Whether an IPA segment parsed from a written form is a syllable's nucleus (a German
/// diphthong counts as one, as the tokenizer keeps it).
fn is_nucleus(ipa: &str) -> bool {
    super::planner::is_vowel(ipa, BodyMix::MALE) || matches!(ipa, "aɪ" | "aʊ" | "ɔɪ")
}

/// One word's sung syllables. The text of each is the spelling it covers; a word from `WORDS`
/// keeps its whole spelling on its first note.
fn sung_syllables(typed: &str, phrase_initial: bool) -> Vec<Syllable> {
    let typed_chars: Vec<char> = typed.chars().filter(|c| is_letter(*c)).collect();
    let letters: Vec<char> = typed_chars.iter().map(|c| de_lower(*c)).collect();
    if letters.is_empty() {
        return Vec::new();
    }
    let word: String = letters.iter().collect();
    let (segs, letters_of, nuclei) = match exception(&word) {
        Some(ipa) => {
            let mut segs = super::ipa::tokenize_ipa(ipa);
            // a one-note word says its stress, even when the entry left the mark out
            if !segs.iter().any(|s| s.stress == Some(1))
                && let Some(v) = segs.iter_mut().find(|s| is_nucleus(&s.ipa))
            {
                v.stress = Some(1);
            }
            let mut flags: Vec<bool> = segs.iter().map(|s| is_nucleus(&s.ipa)).collect();
            // a non-syllabic ɐ right after a vowel belongs to that vowel ("der" [deːɐ̯], "wir"): one
            // note, not two — and the schwa of a final -en stays a nucleus of its own
            for i in 1..flags.len() {
                if flags[i] && segs[i].ipa == "ɐ" && flags[i - 1] {
                    flags[i] = false;
                }
            }
            (segs, vec![0usize; flags.len()], flags)
        }
        None => parsed_segments(&letters, stressed_vowel(&letters, &vowel_positions(&letters))),
    };
    let ranges = syllable_ranges(&segs, &nuclei);
    let mut out: Vec<Syllable> = Vec::new();
    for (k, &(a, b, c)) in ranges.iter().enumerate() {
        let from = letters_of.get(a).copied().unwrap_or(0);
        let to = ranges.get(k + 1).map(|&(na, _, _)| letters_of.get(na).copied().unwrap_or(typed_chars.len())).unwrap_or(typed_chars.len());
        let _ = phrase_initial;
        out.push(Syllable {
            text: typed_chars[from.min(typed_chars.len())..to.min(typed_chars.len())].iter().collect(),
            onset: segs[a..b].to_vec(),
            nucleus: segs[b].clone(),
            coda: segs[b + 1..c].to_vec(),
            ..Default::default()
        });
    }
    out
}

/// The German front end for the lyrics router ([`super::syllables::read_lyrics`]). German shares
/// the Latin alphabet with English, Turkish and Finnish, so the player chooses it (`Lang::De`).
pub struct German;

impl FrontEnd for German {
    fn starts(&self, c: char) -> bool {
        is_letter(c)
    }
    fn continues(&self, c: char) -> bool {
        is_letter(c) || c == '-' || c == '\''
    }
    fn word(&self, tok: &str) -> Vec<Syllable> {
        self.word_after(tok, None)
    }
    fn word_after(&self, tok: &str, prev: Option<&str>) -> Vec<Syllable> {
        let mut initial = prev.is_none();
        let mut out = Vec::new();
        for part in tok.split('-').filter(|p| p.chars().any(is_letter)) {
            out.append(&mut sung_syllables(part, initial));
            initial = false;
        }
        out
    }
}

/// Lyrics → sung syllables with Latin script read as German ([`Lang::De`]).
pub fn lyrics_to_syllables(text: &str) -> Vec<Syllable> {
    lyrics_in(text, &|_: &str, _: bool| Vec::<Segment>::new(), &MandarinLexicon::new(), Lang::De)
}

/// German text → phrases of segments. Phrase punctuation breaks phrases as in English; numbers are
/// read out in German ("21" → "einundzwanzig", "3,5" → "drei komma fünf").
pub fn to_phrases(text: &str) -> Vec<Phrase> {
    let normalized = expand_numbers(text);
    let mut phrases = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut flush = |delim: &str, words: &mut Vec<String>| {
        let mut segs: Vec<Segment> = Vec::new();
        let mut said: Vec<String> = Vec::new();
        for w in words.drain(..) {
            let mut ws = word(&w, said.is_empty());
            let Some(last) = ws.last_mut() else { continue };
            last.word_end = Some(true);
            segs.append(&mut ws);
            said.push(w.chars().filter(|c| is_letter(*c)).map(de_lower).collect());
        }
        if segs.is_empty() {
            return;
        }
        let pause = if delim.contains(['.', '!', '?']) {
            0.35
        } else if !delim.is_empty() {
            0.18
        } else {
            0.3
        };
        phrases.push(Phrase { segments: segs, intonation: Intonation::Statement, pause, words: said });
    };
    for part in split_keeping(&normalized, is_phrase_punct) {
        if !part.is_empty() && part.chars().all(is_phrase_punct) {
            flush(&part, &mut words);
        } else {
            words.extend(part.split(|c: char| !is_letter(c)).filter(|w| w.chars().any(is_letter)).map(str::to_string));
        }
    }
    flush("", &mut words);
    phrases
}

// ---------------------------------------------------------------- numbers
const ONES: [&str; 10] = ["null", "eins", "zwei", "drei", "vier", "fünf", "sechs", "sieben", "acht", "neun"];
const TEENS: [&str; 10] = ["zehn", "elf", "zwölf", "dreizehn", "vierzehn", "fünfzehn", "sechzehn", "siebzehn", "achtzehn", "neunzehn"];
const TENS: [&str; 10] = ["", "", "zwanzig", "dreißig", "vierzig", "fünfzig", "sechzig", "siebzig", "achtzig", "neunzig"];
const SCALES: [(u64, &str); 4] = [(1_000_000_000_000, "Billion"), (1_000_000_000, "Milliarde"), (1_000_000, "Million"), (1_000, "tausend")];

fn below_thousand(n: u64, out: &mut Vec<String>) {
    let (h, t, o) = ((n / 100) as usize, (n / 10 % 10) as usize, (n % 10) as usize);
    if h > 0 {
        if h > 1 {
            out.push(ONES[h].into());
        }
        out.push("hundert".into());
    }
    if t >= 2 {
        if o > 0 {
            out.push(if o == 1 { "ein".into() } else { ONES[o].to_string() });
            out.push("und".into());
        }
        out.push(TENS[t].into());
    } else if t == 1 {
        out.push(TEENS[o].into());
    } else if o > 0 {
        out.push(if o == 1 && h + t > 0 { "ein".into() } else { ONES[o].to_string() });
    }
}

/// Digits → German number words (digit by digit past the billions).
fn number_words(digits: &str) -> String {
    let d = digits.trim_start_matches('0');
    if d.is_empty() {
        return ONES[0].into();
    }
    let Some(mut n) = d.parse::<u64>().ok().filter(|n| *n < 1_000_000_000_000_000) else {
        return digits.bytes().map(|b| ONES[(b - b'0') as usize]).collect::<Vec<_>>().join(" ");
    };
    let mut out: Vec<String> = Vec::new();
    for (scale, name) in SCALES {
        let q = n / scale;
        if q > 0 {
            if scale == 1_000 {
                below_thousand(q, &mut out);
                out.push(name.into());
            } else {
                if q > 1 {
                    below_thousand(q, &mut out);
                }
                out.push(name.into());
            }
            n %= scale;
        }
    }
    below_thousand(n, &mut out);
    out.join("")
}

/// Numbers in text → words. A dot before three digits groups thousands ("1.000"), a comma between
/// digits is the decimal comma ("3,5" → "drei komma fünf").
fn expand_numbers(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    let mut out = String::with_capacity(t.len());
    let mut i = 0;
    while i < c.len() {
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
                out.push_str(" null");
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