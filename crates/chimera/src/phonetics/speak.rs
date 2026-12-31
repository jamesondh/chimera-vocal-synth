//! Speak's text reader: a line split into script runs, each run read by its own reader, as Sing's
//! router (`syllables::lyrics_in`) gives each lyric word its front end.
//!
//! - Han characters are Mandarin, always.
//! - Latin words are the chosen language's (the chip: English, Turkish, Spanish or Finnish), and so are
//!   numbers, with the punctuation inside and around them ("1.923,5", "-3,05", "womens'"). A
//!   sentence whose every Latin word parses as toned pinyin, with two tones written (marks or
//!   numbers: "nǐ hǎo", "nǐhǎo", "Xī’ān", "ni3-hao3") or Han or kana beside it ("hǎo か"), is a
//!   line of pinyin, and those words are Mandarin. Two tones alone count only with the English
//!   chip: with Spanish, Turkish or Finnish picked, Latin text is that language ("Sí, tú." is
//!   Spanish), and pinyin needs Han or kana beside it. One other word ("Māori is spoken", "He3 is
//!   light") keeps them all with the chip, and so does one tone on its own ("Māori.", "élan.",
//!   "He3 42", "Dé", "xièxie"): too little to tell, so English prose stays English.
//! - Text with no Mandarin is read by the chip's own reader, whole, as it always was.
//!
//! In a line with Mandarin, the phrases are Mandarin's (split at Chinese and Latin punctuation),
//! the Mandarin runs read by its front end with their tones (`mandarin::SpokenPhrase`), and the
//! other runs by the chip's word reader; English words keep English speech's timing and stop
//! aspiration (`Segment::english`). A new script plugs in as another kind of run.

use super::arabic::{self, ArabicDialect};
use super::english::{EnglishG2P, Phrase, normalize_apostrophes};
use super::mandarin::{MandarinLexicon, Pinyin, SpokenPhrase, is_han, is_phrase_punct, tone_mark};
use super::syllables::{FrontEnd, Lang};
use super::spanish::SpanishG2P;
use super::{Intonation, Segment, finnish, turkish};

/// A stretch of a phrase and the reader it goes to.
#[derive(Debug, PartialEq)]
enum Run {
    /// Arabic words and marks, read by the Arabic front end
    Arabic(String),
    /// Han characters, the pinyin of a line of pinyin, and the other scripts Sing's router reads
    Mandarin(String),
    /// Latin words and numbers, for the chip's reader
    Latin(String),
}

/// A letter of the Latin script, as typed (with its accents and tone marks, precomposed or
/// combining).
fn is_latin(c: char) -> bool {
    (c.is_alphabetic() && matches!(c as u32, 0x41..=0x24F | 0x1E00..=0x1EFF)) || matches!(c as u32, 0x300..=0x36F)
}

/// Whether a word of a line of pinyin is Mandarin: each hyphenated part (`ni3-hao3`) is toned pinyin,
/// as Sing's router splits and claims it.
fn is_pinyin(word: &str) -> bool {
    let mut parts = word.split('-').filter(|p| !p.is_empty()).peekable();
    parts.peek().is_some() && parts.all(|p| Pinyin.claims(p))
}

/// A text's Latin tokens, as char ranges: words (letters, with digits, apostrophes and hyphens
/// inside) and numbers.
fn latin_tokens(cs: &[char]) -> Vec<(usize, usize)> {
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        if is_latin(cs[i]) || cs[i].is_ascii_digit() {
            let mut j = i + 1;
            while j < cs.len() && (is_latin(cs[j]) || cs[j].is_ascii_digit() || (matches!(cs[j], '\'' | '-') && cs.get(j + 1).is_some_and(|&c| is_latin(c) || c.is_ascii_digit()))) {
                j += 1;
            }
            tokens.push((i, j));
            i = j;
        } else {
            i += 1;
        }
    }
    tokens
}

fn is_number(cs: &[char], (a, b): (usize, usize)) -> bool {
    cs[a..b].iter().all(char::is_ascii_digit)
}

/// The tones written in a word: tone marks (precomposed, upper or lower case, or combining) and tone
/// numbers (0 and 5 for the neutral tone, as the parser takes them).
fn written_tones(word: &str) -> usize {
    word.chars()
        .filter(|&c| c.to_lowercase().any(|l| tone_mark(l).is_some()) || matches!(c, '\u{300}' | '\u{301}' | '\u{304}' | '\u{30C}' | '0'..='5'))
        .count()
}

/// Kana, the other script that makes a toned word beside it pinyin (with Han): letters only, not
/// the punctuation in its blocks (the middle dot `・`, `゠`) or the standalone voicing marks.
fn is_kana(c: char) -> bool {
    c.is_alphabetic() && matches!(c as u32, 0x3040..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9D)
}

/// Whether a sentence is a line of pinyin: every Latin word is toned pinyin, and it has a letter of
/// another script (Han, kana) beside it, or, with the English chip, two tones written. One
/// toned-looking word on its own ("Māori.", "He3 42", "Dé") is too little to tell; with another
/// chip, Latin text is that language's (Spanish's acute accents are pinyin's second tone).
fn is_pinyin_line(text: &str, lang: Lang) -> bool {
    let cs: Vec<char> = text.chars().collect();
    let words: Vec<String> = latin_tokens(&cs).into_iter().filter(|&t| !is_number(&cs, t)).map(|(a, b)| cs[a..b].iter().collect()).collect();
    let other_script = cs.iter().any(|&c| is_han(c) || is_kana(c));
    let enough = other_script || (matches!(lang, Lang::En | Lang::Ar) && words.iter().map(|w| written_tones(w)).sum::<usize>() >= 2);
    enough && !words.is_empty() && words.iter().all(|w| is_pinyin(w))
}

/// Punctuation and symbols (not CJK ones), which go with the run they touch: a Latin word's or
/// number's ("-3,05", "womens'", "(hi)") to the chip's reader, the rest to Mandarin's.
fn is_neutral(c: char) -> bool {
    !(c.is_alphanumeric() || c.is_whitespace() || is_han(c) || matches!(c as u32, 0x3000..=0x303F | 0xFF00..=0xFFEF))
}

/// A phrase's text split into runs (its curly apostrophes already straight); `pinyin_line`: its
/// sentence is a line of pinyin, so its words are Mandarin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route { Arabic, Mandarin, Latin }

/// A phrase split into Arabic, Mandarin and selected-language runs. Arabic letters are recognized
/// by the same predicate as the Arabic reader, including borrowed letters and presentation forms.
fn runs(text: &str, pinyin_line: bool) -> Vec<Run> {
    fn push(out: &mut Vec<Run>, route: Route, piece: &str) {
        match (out.last_mut(), route) {
            (Some(Run::Arabic(t)), Route::Arabic)
            | (Some(Run::Mandarin(t)), Route::Mandarin)
            | (Some(Run::Latin(t)), Route::Latin) => t.push_str(piece),
            (_, Route::Arabic) => out.push(Run::Arabic(piece.into())),
            (_, Route::Mandarin) => out.push(Run::Mandarin(piece.into())),
            (_, Route::Latin) => out.push(Run::Latin(piece.into())),
        }
    }
    let cs: Vec<char> = text.chars().collect();
    let mut route: Vec<Option<Route>> = Vec::with_capacity(cs.len());
    let mut in_arabic_word = false;
    for &c in &cs {
        if arabic::is_letter(c) {
            in_arabic_word = true;
            route.push(Some(Route::Arabic));
        } else if in_arabic_word && arabic::is_word_character(c) {
            route.push(Some(Route::Arabic));
        } else {
            in_arabic_word = false;
            route.push(if !is_neutral(c) && !c.is_whitespace() { Some(Route::Mandarin) } else { None });
        }
    }
    for (a, b) in latin_tokens(&cs) {
        let reader = if is_number(&cs, (a, b)) || !pinyin_line { Route::Latin } else { Route::Mandarin };
        route[a..b].fill(Some(reader));
        if reader == Route::Latin && is_number(&cs, (a, b)) {
            if let Some(sign) = (0..a).rev().find(|&i| !cs[i].is_whitespace()) {
                let after_arabic = cs[..sign].iter().rfind(|c| !c.is_whitespace()).is_some_and(|&c| arabic::is_word_character(c));
                if after_arabic && matches!(cs[sign], '-' | '+' | '\u{2212}') {
                    route[sign] = Some(Route::Latin);
                }
            }
        }
    }
    let mut i = 0;
    while i < cs.len() {
        if route[i].is_none() && is_neutral(cs[i]) {
            let mut j = i;
            while j < cs.len() && route[j].is_none() && is_neutral(cs[j]) { j += 1; }
            let before = cs[..i].iter().rposition(|c| !c.is_whitespace()).and_then(|k| route[k]);
            let after = cs[j..].iter().position(|c| !c.is_whitespace()).and_then(|k| route[j+k]);
            let touched = before.filter(|r| matches!(r, Route::Latin | Route::Arabic)).or_else(|| after.filter(|r| matches!(r, Route::Latin | Route::Arabic))).unwrap_or(Route::Mandarin);
            route[i..j].fill(Some(touched));
            i = j;
        } else { i += 1; }
    }
    let mut out = Vec::new();
    for (i, c) in cs.iter().enumerate() {
        let r = route[i].unwrap_or_else(|| match out.last() {
            Some(Run::Latin(_)) => Route::Latin,
            Some(Run::Arabic(_)) => Route::Arabic,
            _ => Route::Mandarin,
        });
        push(&mut out, r, &c.to_string());
    }
    out
}

/// The punctuation that ends a sentence, the half-width `｡` typed with half-width katakana included
/// (Sing counts it too).
const SENTENCE_END: [char; 9] = ['\u{3002}', '\u{FF61}', '\u{FF01}', '\u{FF1F}', '.', '!', '?', '\n', '\u{061F}'];

/// A text's phrases, the punctuation ending each (a run of punctuation ends its phrase as one: 你好！？
/// and 你好？！ are both questions), and whether its sentence is a line of pinyin. A sentence ends
/// at 。｡！？.!? or a new line; its commas only part its phrases ("Māori, élan and He3." is English).
fn phrases_of(text: &str, lang: Lang) -> Vec<(String, String, bool)> {
    let mut parts: Vec<(String, String)> = Vec::new();
    let mut part = String::new();
    let mut delim = String::new();
    let cs: Vec<char> = text.chars().collect();
    for (i, &c) in cs.iter().enumerate() {
        // a number's point or comma ("1.923,5", "3,05", "12:30") is part of the number
        let in_number = matches!(c, '.' | ',' | ':') && i > 0 && cs[i - 1].is_ascii_digit() && cs.get(i + 1).is_some_and(char::is_ascii_digit);
        if (is_phrase_punct(c) || matches!(c, '\u{060C}' | '\u{061B}' | '\u{061F}')) && !in_number {
            delim.push(c);
        } else {
            if !delim.is_empty() {
                parts.push((std::mem::take(&mut part), std::mem::take(&mut delim)));
            }
            part.push(c);
        }
    }
    parts.push((part, delim));
    let mut out = Vec::new();
    let mut sentence: Vec<(String, String)> = Vec::new();
    let n = parts.len();
    for (k, (part, delim)) in parts.into_iter().enumerate() {
        let ends = k + 1 == n || delim.contains(SENTENCE_END);
        sentence.push((part, delim));
        if ends {
            let line = is_pinyin_line(&sentence.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>().join(" "), lang);
            out.extend(sentence.drain(..).map(|(p, d)| (p, d, line)));
        }
    }
    out
}

/// Whether Speak reads Mandarin in `text` with `lang` the chip: Han characters, or a line of pinyin.
pub fn is_mandarin_text(text: &str, lang: Lang) -> bool {
    text.chars().any(is_han) || phrases_of(&normalize_apostrophes(text), lang).iter().any(|(_, _, line)| *line)
}

/// Latin words inside a phrase that also contains another script, read by the chip's word reader.
fn latin_words(text: &str, lang: Lang, g2p: &EnglishG2P, es: &SpanishG2P) -> (Vec<Segment>, Vec<String>) {
    match lang {
        Lang::Tr => turkish::speak_words(text),
        Lang::Es => es.speak_words(text),
        Lang::Fi => finnish::speak_words(text),
        Lang::En | Lang::Ar => {
            let (mut segs, said) = g2p.speak_words(text);
            for s in &mut segs { s.english = true; }
            (segs, said)
        }
    }
}
/// Text → phrases of speech segments, each run by its reader (see the module doc). `lang` is the
/// chip, the reader of Latin words (`es` reads Spanish, with its dialect); `zh` is Mandarin's lexicon
/// (empty: Han characters are skipped, pinyin still read).
fn normalize_digits(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let is_digit = |c: char| c.is_ascii_digit() || matches!(c, '\u{0660}'..='\u{0669}' | '\u{06F0}'..='\u{06F9}');
    chars.iter().enumerate().filter_map(|(i, &c)| {
        if c == '\u{066C}' && i > 0 && i + 1 < chars.len() && is_digit(chars[i - 1]) && is_digit(chars[i + 1]) { return None; }
        Some(match c {
            '\u{0660}'..='\u{0669}' => char::from_u32(c as u32 - 0x0660 + u32::from(b'0')).unwrap(),
            '\u{06F0}'..='\u{06F9}' => char::from_u32(c as u32 - 0x06F0 + u32::from(b'0')).unwrap(),
            '\u{066B}' => ',',
            '\u{061F}' => '?',
            _ => c,
        })
    }).collect()
}

pub fn to_phrases(text: &str, lang: Lang, g2p: &EnglishG2P, es: &SpanishG2P, zh: &MandarinLexicon) -> Vec<Phrase> {
    to_phrases_with_arabic_dialect(text, lang, g2p, es, zh, ArabicDialect::default())
}

pub fn to_phrases_with_arabic_dialect(text: &str, lang: Lang, g2p: &EnglishG2P, es: &SpanishG2P, zh: &MandarinLexicon, arabic_dialect: ArabicDialect) -> Vec<Phrase> {
    let text = normalize_digits(text);
    let has_arabic = arabic::has_readable_word(&text);
    let has_mandarin = is_mandarin_text(&text, lang);
    if !has_mandarin && !has_arabic {
        return match lang {
            Lang::En | Lang::Ar => g2p.to_phrases(&text),
            Lang::Tr => turkish::to_phrases(&text),
            Lang::Es => es.to_phrases(&text),
            Lang::Fi => finnish::to_phrases(&text),
        };
    }
    let mut phrases = Vec::new();
    for (part, delim, pinyin_line) in phrases_of(&normalize_apostrophes(&text), lang) {
        let mut phrase = SpokenPhrase::default();
        for run in runs(&part, pinyin_line) {
            match run {
                Run::Arabic(t) => {
                    for p in arabic::text_to_phrases_with_lang(&t, g2p, arabic_dialect, lang) {
                        phrase.other(p.segments, p.words);
                    }
                }
                Run::Latin(t) => {
                    let (segs, said) = latin_words(&t, lang, g2p, es);
                    phrase.other(segs, said);
                }
                Run::Mandarin(t) => phrase.mandarin(&t, g2p, zh),
            }
        }
        let Some((segments, words)) = phrase.finish() else { continue };
        let question = delim.chars().any(|c| matches!(c, '\u{FF1F}' | '?' | '\u{061F}'));
        let pause = if delim.is_empty() || delim.contains(SENTENCE_END) { 0.35 } else { 0.18 };
        let intonation = if question { Intonation::Question } else { Intonation::Statement };
        phrases.push(Phrase { segments, intonation, pause, words });
    }
    phrases
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<String> {
        runs(text, is_pinyin_line(text, Lang::En))
            .into_iter()
            .map(|r| match r {
                Run::Mandarin(t) => format!("zh:{}", t.trim()),
                Run::Latin(t) => format!("la:{}", t.trim()),
                Run::Arabic(t) => format!("ar:{}", t.trim()),
            })
            .collect()
    }

    #[test]
    fn a_line_of_pinyin_is_mandarin() {
        assert_eq!(kinds("nǐ hǎo"), ["zh:nǐ hǎo"]);
        assert_eq!(kinds("Xī'ān"), ["zh:Xī'ān"]);
        assert_eq!(kinds("ni3-hao3 42"), ["zh:ni3-hao3", "la:42"]);
    }

    #[test]
    fn english_prose_keeps_its_toned_looking_words() {
        assert_eq!(kinds("Māori is spoken"), ["la:Māori is spoken"]);
        assert_eq!(kinds("He3 is light"), ["la:He3 is light"]);
        assert_eq!(kinds("with élan"), ["la:with élan"]);
        assert!(!is_mandarin_text("Māori, élan and He3.", Lang::En));
    }

    #[test]
    fn han_routes_and_other_latin_words_stay_with_the_chip() {
        assert_eq!(kinds("merhaba 你好 nasılsın"), ["la:merhaba", "zh:你好", "la:nasılsın"]);
        assert_eq!(kinds("hyvää 你好 päivää"), ["la:hyvää", "zh:你好", "la:päivää"]);
        assert!(is_mandarin_text("hyvää 你好 päivää", Lang::Fi));
    }

    /// The chip's text in a line with Mandarin, phrase by phrase.
    fn latin_texts(text: &str) -> Vec<String> {
        phrases_of(&normalize_apostrophes(text), Lang::En)
            .into_iter()
            .flat_map(|(p, _, line)| runs(&p, line))
            .filter_map(|r| match r {
                Run::Latin(t) => Some(t.trim().to_string()),
                Run::Mandarin(_) | Run::Arabic(_) => None,
            })
            .collect()
    }

    #[test]
    fn latin_beside_han_keeps_its_punctuation() {
        assert_eq!(latin_texts("你好 1.923,5"), ["1.923,5"]);
        assert_eq!(latin_texts("你好 -3,05"), ["-3,05"]);
        assert_eq!(latin_texts("你好，womens’ coats."), ["womens' coats"]);
        assert_eq!(latin_texts("你好 12:30。"), ["12:30"]);
        assert_eq!(latin_texts("你好(hi)再见"), ["(hi)"]);
        // a number's point and comma don't end its phrase
        assert_eq!(phrases_of("你好 1.923,5", Lang::En).len(), 1);
    }

    #[test]
    fn latin_beside_han_reads_as_it_does_alone() {
        // no lexicon: the Han is skipped, so the words said are the chip's alone
        let (g2p, zh) = (EnglishG2P::default(), MandarinLexicon::default());
        let words = |t: &str, l: Lang| -> Vec<String> { to_phrases(t, l, &g2p, &SpanishG2P::new(), &zh).into_iter().flat_map(|p| p.words).collect() };
        for (han, alone, l) in [
            ("你好 1.923,5", "1.923,5", Lang::Tr),
            ("你好 -3,05", "-3,05", Lang::Fi),
            ("你好 − 3,05", "− 3,05", Lang::Fi),
            ("你好，womens’ coats.", "womens’ coats.", Lang::En),
            ("你好 ¿qué tal?", "¿qué tal?", Lang::Es),
        ] {
            assert_eq!(words(han, l), words(alone, l), "{han}");
        }
    }

    #[test]
    fn a_lone_toned_looking_word_is_not_pinyin() {
        // another script beside a toned word counts only if it is Han or kana
        for w in ["Māori.", "élan.", "He3.", "He3 42", "Dé", "ā", "Māori", "élan", "He3", "hǎo?", "xièxie", "He3 мир", "hǎo مرحبا", "He3・", "hǎo ・"] {
            assert!(!is_mandarin_text(w, Lang::En), "{w}");
        }
        for w in ["nǐ hǎo.", "nǐhǎo", "Xī’ān.", "ni3-hao3 42", "xiè xie5", "hǎo か?", "NǏ HǍO", "ni3 ma0"] {
            assert!(is_mandarin_text(w, Lang::En), "{w}");
        }
    }

    #[test]
    fn the_half_width_full_stop_ends_a_sentence() {
        // "Sí｡ か" is a Spanish sentence and then a kana one, as "Sí。 か" is: the kana is not beside "Sí"
        for t in ["Sí｡ か", "Sí。 か"] {
            let phrases = phrases_of(t, Lang::Es);
            assert_eq!(phrases.len(), 2, "{t}");
            assert!(!phrases[0].2, "{t}");
        }
        // and it is a full stop's pause, the half-width comma a comma's
        let (g2p, zh, es) = (EnglishG2P::default(), MandarinLexicon::default(), SpanishG2P::new());
        let pauses = |t: &str| -> Vec<f64> { to_phrases(t, Lang::En, &g2p, &es, &zh).iter().map(|p| p.pause).collect() };
        assert_eq!(pauses("ni3｡ hao3"), pauses("ni3。 hao3"));
        assert_eq!(pauses("ni3､ hao3"), pauses("ni3、 hao3"));
    }

    #[test]
    fn with_another_chip_latin_text_is_that_language() {
        // Spanish's acute accents are pinyin's second tone: "Sí, tú." is Spanish with the ES chip
        for l in [Lang::Es, Lang::Tr, Lang::Fi] {
            for w in ["Sí, tú.", "Sí, sé.", "nǐ hǎo", "ni3 hao3"] {
                assert!(!is_mandarin_text(w, l), "{w} {l:?}");
            }
            // pinyin beside Han or kana is still pinyin
            assert!(is_mandarin_text("nǐ hǎo 你好", l), "{l:?}");
            assert!(is_mandarin_text("hǎo か", l), "{l:?}");
        }
        assert!(is_mandarin_text("nǐ hǎo", Lang::En));
        // the Spanish reader gets the whole sentence, as without the router
        let (g2p, zh, es) = (EnglishG2P::default(), MandarinLexicon::default(), SpanishG2P::new());
        let words: Vec<String> = to_phrases("S\u{00ED}, t\u{00FA}.", Lang::Es, &g2p, &es, &zh).into_iter().flat_map(|p| p.words).collect();
        let alone: Vec<String> = es.to_phrases("Sí, tú.").into_iter().flat_map(|p| p.words).collect();
        assert_eq!(words, alone);
    }

    #[test]
    fn arabic_marks_and_tatweel_stay_in_one_speak_word() {
        let (g2p, es, zh) = (EnglishG2P::default(), SpanishG2P::new(), MandarinLexicon::default());
        for word in ["\u{0642}\u{0650}\u{0637}\u{064e}\u{0651}\u{0629}", "\u{0642}\u{0650}\u{0637}\u{0651}\u{064e}\u{0629}", "\u{0628}\u{0640}\u{064e}\u{062a}\u{064e}"] {
            let got = to_phrases(word, Lang::Ar, &g2p, &es, &zh);
            let expected = arabic::text_to_phrases_with_lang(word, &g2p, ArabicDialect::Msa, Lang::Ar);
            assert_eq!(got.iter().flat_map(|p| p.words.iter()).collect::<Vec<_>>(), expected.iter().flat_map(|p| p.words.iter()).collect::<Vec<_>>(), "{word}");
            assert_eq!(got.iter().flat_map(|p| p.segments.iter().map(|s| s.ipa.as_str())).collect::<Vec<_>>(), expected.iter().flat_map(|p| p.segments.iter().map(|s| s.ipa.as_str())).collect::<Vec<_>>(), "{word}");
        }
        let qit = to_phrases("\u{0642}\u{0650}\u{0637}\u{064e}\u{0651}\u{0629}", Lang::Ar, &g2p, &es, &zh);
        let doubled = qit[0].segments.iter().find(|s| s.ipa == "t\u{02E4}").expect("the emphatic ??? is present");
        assert!(doubled.dur.unwrap_or_default() >= 0.24, "shadda keeps the geminate duration: {:?}", doubled.dur);
    }

    #[test]
    fn the_arabic_reader_and_speak_share_word_continuations() {
        let (g2p, es, zh) = (EnglishG2P::default(), SpanishG2P::new(), MandarinLexicon::default());
        let words = [
            "\u{0642}\u{0650}\u{0637}\u{064e}\u{200D}\u{0651}\u{0629}",
            "\u{0628}\u{FE76}\u{062A}\u{064e}",
        ];
        assert!(arabic::is_word_character('\u{200D}'));
        assert!(arabic::is_word_character('\u{FE76}'));
        for word in words {
            let routed = to_phrases(word, Lang::Ar, &g2p, &es, &zh);
            let direct = arabic::text_to_phrases_with_lang(word, &g2p, ArabicDialect::Msa, Lang::Ar);
            assert_eq!(routed[0].segments, direct[0].segments, "{word}");
            assert_eq!(routed[0].words, direct[0].words, "{word}");
        }
        assert!(arabic::has_readable_word("hello \u{0642}\u{0650}\u{0644}"));
        assert!(!arabic::has_readable_word("hello \u{FC60}"));
    }

    #[test]
    fn arabic_runs_stay_inside_the_phrase_and_keep_phrase_level_routing() {
        let (g2p, es, zh) = (EnglishG2P::default(), SpanishG2P::new(), MandarinLexicon::default());
        let ar = "\u{0643}\u{064e}\u{062a}\u{064e}\u{0628}\u{064e}";

        let question = to_phrases(&format!("Did you say {ar} today?"), Lang::En, &g2p, &es, &zh);
        assert_eq!(question.len(), 1);
        assert_eq!(question[0].intonation, Intonation::Question);
        assert!(question[0].words.iter().any(|w| w == ar));

        let pinyin = to_phrases(&format!("ni3 {ar} hao3"), Lang::En, &g2p, &es, &zh);
        assert_eq!(pinyin.len(), 1);
        assert!(pinyin[0].words.iter().any(|w| w == "ni3"));
        assert!(pinyin[0].words.iter().any(|w| w == ar));
        assert!(pinyin[0].words.iter().any(|w| w == "hao3"));

        let spaced_question = to_phrases(&format!("{ar} ?"), Lang::En, &g2p, &es, &zh);
        assert_eq!(spaced_question.len(), 1);
        assert_eq!(spaced_question[0].intonation, Intonation::Question);

        let finnish_question = to_phrases(&format!("{ar} 12\u{061F}"), Lang::Fi, &g2p, &es, &zh);
        assert_eq!(finnish_question.len(), 1);
        assert_eq!(finnish_question[0].intonation, Intonation::Question);

        let minus = to_phrases(&format!("{ar}-3"), Lang::Fi, &g2p, &es, &zh);
        let expected_minus = finnish::to_phrases("-3");
        assert_eq!(minus.len(), 1);
        assert!(minus[0].words.ends_with(&expected_minus[0].words));

        let spaces = " ".repeat(32_000);
        let many_spaces = to_phrases(&format!("{ar}{spaces}{ar}"), Lang::Ar, &g2p, &es, &zh);
        assert_eq!(many_spaces.len(), 1);
        assert_eq!(many_spaces[0].words, [ar, ar]);
    }

    #[test]
    fn arabic_question_and_digits_survive_the_speak_router() {
        let (g2p, es, zh) = (EnglishG2P::default(), SpanishG2P::new(), MandarinLexicon::default());
        let question = to_phrases("\u{0643}\u{064e}\u{062a}\u{064e}\u{0628}\u{064e}\u{061F}", Lang::Ar, &g2p, &es, &zh);
        assert_eq!(question[0].intonation, Intonation::Question);
        assert_eq!(question[0].pause, 0.35);
        for digits in ["\u{0661}\u{0662}", "\u{06F1}\u{06F2}", "1\u{0662}"] {
            let got = to_phrases(&format!("\u{0643}\u{064e}\u{062a}\u{064e}\u{0628}\u{064e} {digits}"), Lang::Ar, &g2p, &es, &zh);
            let plain = to_phrases("\u{0643}\u{064e}\u{062a}\u{064e}\u{0628}\u{064e} 12", Lang::Ar, &g2p, &es, &zh);
            assert_eq!(got[0].words, plain[0].words, "{digits}");
            assert_eq!(got[0].segments.iter().map(|s| s.ipa.as_str()).collect::<Vec<_>>(), plain[0].segments.iter().map(|s| s.ipa.as_str()).collect::<Vec<_>>(), "{digits}");
        }
        let arabic_decimal = to_phrases("\u{0663}\u{066B}\u{0660}\u{0665}", Lang::Fi, &g2p, &es, &zh);
        assert_eq!(arabic_decimal, finnish::to_phrases("3,05"));
        let thousands = to_phrases("\u{0661}\u{066C}\u{0662}\u{0663}\u{0664}", Lang::Fi, &g2p, &es, &zh);
        assert_eq!(thousands, finnish::to_phrases("1234"));
        let digit_question = to_phrases("\u{0661}\u{0662}\u{061F}", Lang::Fi, &g2p, &es, &zh);
        assert_eq!(digit_question, finnish::to_phrases("12?"));

        assert_eq!(normalize_digits("hello\u{066C}world"), "hello\u{066C}world");
    }

    #[test]
    fn non_arabic_han_phrases_keep_question_newline_comma_and_number_routing() {
        let (g2p, es, zh) = (EnglishG2P::default(), SpanishG2P::new(), MandarinLexicon::default());
        let question = to_phrases("(hi)? \u{4F60}\u{597D}", Lang::Fi, &g2p, &es, &zh);
        assert_eq!(question[0].intonation, Intonation::Question);
        assert_eq!(question[0].pause, 0.35);
        assert!(question[0].words.iter().any(|w| w == "hi"));

        let newline = to_phrases("\u{4F60}\u{597D}\n\u{043C}\u{0438}\u{0440}", Lang::En, &g2p, &es, &zh);
        assert_eq!(newline.len(), 1);
        assert_eq!(newline[0].pause, 0.35);
        assert!(newline[0].words.iter().any(|w| w == "мир"));

        let comma = to_phrases("hello, \u{4F60}\u{597D}", Lang::En, &g2p, &es, &zh);
        assert_eq!(comma.len(), 1);
        assert_eq!(comma[0].pause, 0.18);
        assert_eq!(comma[0].intonation, Intonation::Statement);
        assert_eq!(comma[0].words, ["hello"]);

        let signed = to_phrases("\u{4F60}\u{597D} - -3", Lang::Fi, &g2p, &es, &zh);
        assert_eq!(signed.len(), 1);
        assert_eq!(signed[0].pause, 0.35);
        assert_eq!(signed[0].intonation, Intonation::Statement);
        assert!(signed.iter().flat_map(|p| p.words.iter()).any(|w| w == "miinus"));
    }

    #[test]
    fn arabic_chip_keeps_toned_pinyin_and_arabic_question_ends_its_sentence() {
        let (g2p, es, zh) = (EnglishG2P::default(), SpanishG2P::new(), MandarinLexicon::default());
        let en = to_phrases("n\u{01D0} h\u{01CE}o", Lang::En, &g2p, &es, &zh);
        let ar = to_phrases("n\u{01D0} h\u{01CE}o", Lang::Ar, &g2p, &es, &zh);
        assert_eq!(ar[0].segments, en[0].segments);
        let mixed = to_phrases("n\u{01D0} h\u{01CE}o\u{061F} hello", Lang::En, &g2p, &es, &zh);
        assert_eq!(mixed.len(), 2);
        assert_eq!(mixed[0].intonation, Intonation::Question);
        assert_eq!(mixed[0].pause, 0.35);
        assert!(mixed[1].words.iter().any(|w| w == "hello"));
    }

    #[test]
    fn arabic_is_a_run_and_other_words_keep_the_selected_reader() {
        let got = runs("hello \u{0645}\u{064e}\u{0631}\u{0652}\u{062d}\u{064e}\u{0628}\u{064b}\u{0627} world", false);
        assert_eq!(got, [
            Run::Latin("hello ".into()),
            Run::Arabic("\u{0645}\u{064e}\u{0631}\u{0652}\u{062d}\u{064e}\u{0628}\u{064b}\u{0627} ".into()),
            Run::Latin("world".into()),
        ]);
        let (g2p, es, zh) = (EnglishG2P::default(), SpanishG2P::new(), MandarinLexicon::default());
        let tr = to_phrases("\u{00E7}ok g\u{00FC}zel \u{0643}\u{064e}\u{062a}\u{064e}\u{0628}\u{064e}", Lang::Tr, &g2p, &es, &zh);
        let expected = turkish::to_phrases("\u{00E7}ok g\u{00FC}zel");
        assert_eq!(tr[0].segments.iter().take(expected[0].segments.len()).map(|s| s.ipa.as_str()).collect::<Vec<_>>(), expected[0].segments.iter().map(|s| s.ipa.as_str()).collect::<Vec<_>>());
        assert!(tr.iter().flat_map(|p| p.words.iter()).any(|w| w == "\u{0643}\u{064e}\u{062a}\u{064e}\u{0628}\u{064e}"));
        assert!(!runs("hello \u{FD3F}", false).iter().any(|r| matches!(r, Run::Arabic(_))));
        assert!(runs("\u{067E}\u{064f}\u{067E}\u{0652} \u{06AF}\u{064f}\u{06AF}\u{064f}", false).iter().any(|r| matches!(r, Run::Arabic(_))));
    }

}
