//! Speak's text reader: a line split into script runs, each run read by its own reader, as Sing's
//! router (`syllables::lyrics_in`) gives each lyric word its front end.
//!
//! - Han characters are Mandarin, always.
//! - Latin words are the chosen language's (the chip: English, Turkish, Spanish, Finnish, Polish or
//!   Vietnamese), and so are numbers, with the punctuation inside and around them ("1.923,5",
//!   "-3,05", "womens'"). A
//!   sentence whose every Latin word parses as toned pinyin, with two tones written (marks or
//!   numbers: "nǐ hǎo", "nǐhǎo", "Xī’ān", "ni3-hao3") or Han or kana beside it ("hǎo か"), is a
//!   line of pinyin, and those words are Mandarin. Two tones alone count only with the English
//!   chip: with another language picked, Latin text is that language ("Sí, tú." is
//!   Spanish), and pinyin needs Han or kana beside it. One other word ("Māori is spoken", "He3 is
//!   light") keeps them all with the chip, and so does one tone on its own ("Māori.", "élan.",
//!   "He3 42", "Dé", "xièxie"): too little to tell, so English prose stays English.
//! - Text with no Mandarin is read by the chip's own reader, whole, as it always was.
//!
//! In a line with Mandarin, the phrases are Mandarin's (split at Chinese and Latin punctuation),
//! the Mandarin runs read by its front end with their tones (`mandarin::SpokenPhrase`), and the
//! other runs by the chip's word reader; English words keep English speech's timing and stop
//! aspiration (`Segment::english`). A new script plugs in as another kind of run.

use super::english::{EnglishG2P, Phrase, normalize_apostrophes};
use super::mandarin::{MandarinLexicon, Pinyin, SpokenPhrase, is_han, is_phrase_punct, tone_mark};
use super::syllables::{FrontEnd, Lang};
use super::spanish::SpanishG2P;
use super::{Intonation, Segment, finnish, polish, turkish, vietnamese};

/// A stretch of a phrase and the reader it goes to.
#[derive(Debug, PartialEq)]
enum Run {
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

fn is_digit(c: char) -> bool {
    c.is_ascii_digit() || matches!(c as u32, 0xFF10..=0xFF19)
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
        if is_latin(cs[i]) || is_digit(cs[i]) {
            let mut j = i + 1;
            while j < cs.len() && (is_latin(cs[j]) || is_digit(cs[j]) || (matches!(cs[j], '\'' | '-') && cs.get(j + 1).is_some_and(|&c| is_latin(c) || is_digit(c)))) {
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
    cs[a..b].iter().all(|&c| is_digit(c))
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
    let enough = other_script || (lang == Lang::En && words.iter().map(|w| written_tones(w)).sum::<usize>() >= 2);
    enough && !words.is_empty() && words.iter().all(|w| is_pinyin(w))
}

/// Punctuation and symbols (not CJK ones), which go with the run they touch: a Latin word's or
/// number's ("-3,05", "womens'", "(hi)") to the chip's reader, the rest to Mandarin's.
fn is_neutral(c: char) -> bool {
    !(c.is_alphanumeric() || c.is_whitespace() || is_han(c) || matches!(c as u32, 0x3000..=0x303F | 0xFF00..=0xFFEF))
}

/// A phrase's text split into runs (its curly apostrophes already straight); `pinyin_line`: its
/// sentence is a line of pinyin, so its words are Mandarin.
fn runs(text: &str, pinyin_line: bool, lang: Lang) -> Vec<Run> {
    fn push(out: &mut Vec<Run>, latin: bool, piece: &str) {
        match (out.last_mut(), latin) {
            (Some(Run::Latin(t)), true) | (Some(Run::Mandarin(t)), false) => t.push_str(piece),
            _ => out.push(if latin { Run::Latin(piece.into()) } else { Run::Mandarin(piece.into()) }),
        }
    }
    let cs: Vec<char> = text.chars().collect();
    // each char's run: Some(true) the chip's, Some(false) Mandarin's, None not yet decided
    let mut latin: Vec<Option<bool>> = cs.iter().map(|&c| (!is_neutral(c) && !c.is_whitespace()).then_some(false)).collect();
    for t in latin_tokens(&cs) {
        let token: String = cs[t.0..t.1].iter().collect();
        let vietnamese_word =
            lang == Lang::Vi && vietnamese::Vietnamese.claims(&token) && !vietnamese::word(&token).is_empty();
        let l = is_number(&cs, t) || !pinyin_line || vietnamese_word;
        latin[t.0..t.1].fill(Some(l));
    }
    // a stretch of punctuation goes to the chip's reader if a Latin word or number touches it
    let mut i = 0;
    while i < cs.len() {
        if latin[i].is_none() && is_neutral(cs[i]) {
            let mut j = i;
            while j < cs.len() && latin[j].is_none() && is_neutral(cs[j]) {
                j += 1;
            }
            // the words on either side, past any spaces ("你好 − 3,05": the minus is the number's)
            let before = cs[..i].iter().rposition(|c| !c.is_whitespace()).map(|k| latin[k]);
            let after = cs[j..].iter().position(|c| !c.is_whitespace()).map(|k| latin[j + k]);
            let touches = before == Some(Some(true)) || after == Some(Some(true));
            latin[i..j].fill(Some(touches));
            i = j;
        } else {
            i += 1;
        }
    }
    let mut out: Vec<Run> = Vec::new();
    for (c, l) in cs.iter().zip(latin) {
        // a space belongs to the run it's in (it parts words; the readers skip it)
        let l = l.unwrap_or(matches!(out.last(), Some(Run::Latin(_))));
        push(&mut out, l, &c.to_string());
    }
    out
}

/// The punctuation that ends a sentence, the half-width `｡` typed with half-width katakana included
/// (Sing counts it too).
const SENTENCE_END: [char; 8] = ['。', '｡', '！', '？', '.', '!', '?', '\n'];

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
        let in_number = matches!(c, '.' | ',' | ':') && i > 0 && is_digit(cs[i - 1]) && cs.get(i + 1).is_some_and(|&next| is_digit(next));
        if is_phrase_punct(c) && !in_number {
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

/// Latin words and numbers inside a line with Mandarin, read by the chip's reader.
fn latin_words(text: &str, lang: Lang, g2p: &EnglishG2P, es: &SpanishG2P) -> (Vec<Segment>, Vec<String>) {
    match lang {
        Lang::Tr => turkish::speak_words(text),
        Lang::Es => es.speak_words(text),
        Lang::Fi => finnish::speak_words(text),
        Lang::Vi => vietnamese::speak_words_with_fallback(text, |word| english_fallback(word, g2p)),
        Lang::Pl => polish::speak_words(text),
        Lang::En => {
            let (mut segs, said) = g2p.speak_words(text);
            for s in &mut segs {
                s.english = true;
            }
            (segs, said)
        }
    }
}

fn english_fallback(word: &str, g2p: &EnglishG2P) -> (Vec<Segment>, Vec<String>) {
    let (mut segments, said) = g2p.speak_words(word);
    for segment in &mut segments {
        segment.english = true;
    }
    let words = if said.is_empty() { Vec::new() } else { vec![word.to_string()] };
    (segments, words)
}

/// Text → phrases of speech segments, each run by its reader (see the module doc). `lang` is the
/// chip, the reader of Latin words (`es` reads Spanish, with its dialect); `zh` is Mandarin's lexicon
/// (empty: Han characters are skipped, pinyin still read).
pub fn to_phrases(text: &str, lang: Lang, g2p: &EnglishG2P, es: &SpanishG2P, zh: &MandarinLexicon) -> Vec<Phrase> {
    if !is_mandarin_text(text, lang) {
        return match lang {
            Lang::En => g2p.to_phrases(text),
            Lang::Tr => turkish::to_phrases(text),
            Lang::Es => es.to_phrases(text),
            Lang::Fi => finnish::to_phrases(text),
            Lang::Vi => vietnamese::to_phrases_with_fallback(&normalize_apostrophes(text), |word| english_fallback(word, g2p)),
            Lang::Pl => polish::to_phrases(text),
        };
    }
    let mut phrases = Vec::new();
    for (part, delim, pinyin_line) in phrases_of(&normalize_apostrophes(text), lang) {
        let mut phrase = SpokenPhrase::default();
        for run in runs(&part, pinyin_line, lang) {
            match run {
                Run::Latin(t) => {
                    let (segs, said) = latin_words(&t, lang, g2p, es);
                    phrase.other(segs, said);
                }
                Run::Mandarin(t) => phrase.mandarin(&t, g2p, zh),
            }
        }
        let Some((segments, words)) = phrase.finish(lang) else { continue };
        let question = delim.contains(['？', '?']);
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
        runs(text, is_pinyin_line(text, Lang::En), Lang::En)
            .into_iter()
            .map(|r| match r {
                Run::Mandarin(t) => format!("zh:{}", t.trim()),
                Run::Latin(t) => format!("la:{}", t.trim()),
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

    #[test]
    fn readable_vietnamese_words_beside_han_stay_vietnamese() {
        let (g2p, zh, es) = (
            EnglishG2P::default(),
            MandarinLexicon::default(),
            SpanishG2P::new(),
        );
        for text in ["bò 你", "bo\u{0300} 你"] {
            let words: Vec<String> = to_phrases(text, Lang::Vi, &g2p, &es, &zh)
                .into_iter()
                .flat_map(|phrase| phrase.words)
                .collect();
            assert_eq!(words, [text.split_whitespace().next().unwrap()], "{text:?}");
        }
    }

    /// The chip's text in a line with Mandarin, phrase by phrase.
    fn latin_texts(text: &str) -> Vec<String> {
        phrases_of(&normalize_apostrophes(text), Lang::En)
            .into_iter()
            .flat_map(|(p, _, line)| runs(&p, line, Lang::En))
            .filter_map(|r| match r {
                Run::Latin(t) => Some(t.trim().to_string()),
                Run::Mandarin(_) => None,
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
    fn fullwidth_numbers_beside_han_stay_with_the_selected_reader() {
        let (g2p, zh, es) = (EnglishG2P::default(), MandarinLexicon::default(), SpanishG2P::new());
        let words: Vec<String> = to_phrases("你好 １２３", Lang::Vi, &g2p, &es, &zh)
            .into_iter()
            .flat_map(|phrase| phrase.words)
            .collect();
        assert_eq!(words, ["một", "trăm", "hai", "mươi", "ba"]);
    }

    #[test]
    fn unreadable_vietnamese_words_fall_back_to_english() {
        let (g2p, zh, es) = (EnglishG2P::default(), MandarinLexicon::default(), SpanishG2P::new());
        let phrases = to_phrases("xin hello world bạn", Lang::Vi, &g2p, &es, &zh);
        let words: Vec<String> = phrases.iter().flat_map(|phrase| phrase.words.iter().cloned()).collect();
        assert_eq!(words, ["xin", "hello", "world", "bạn"]);
        let segments: Vec<&Segment> = phrases.iter().flat_map(|phrase| &phrase.segments).collect();
        assert!(segments.iter().any(|segment| segment.english));
        assert!(segments.iter().any(|segment| !segment.english));

        let phrases = to_phrases("xin hello 你好 world bạn", Lang::Vi, &g2p, &es, &zh);
        let words: Vec<String> = phrases.into_iter().flat_map(|phrase| phrase.words).collect();
        assert_eq!(words, ["xin", "hello", "world", "bạn"]);
    }

    #[test]
    fn vietnamese_english_fallback_keeps_typed_words() {
        let (g2p, zh, es) = (EnglishG2P::default(), MandarinLexicon::default(), SpanishG2P::new());
        let words: Vec<String> = to_phrases("we're café", Lang::Vi, &g2p, &es, &zh)
            .into_iter()
            .flat_map(|phrase| phrase.words)
            .collect();
        assert_eq!(words, ["we're", "café"]);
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
        for l in [Lang::Es, Lang::Tr, Lang::Fi, Lang::Pl] {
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
        let words: Vec<String> = to_phrases("Sí, tú.", Lang::Es, &g2p, &es, &zh).into_iter().flat_map(|p| p.words).collect();
        let alone: Vec<String> = es.to_phrases("Sí, tú.").into_iter().flat_map(|p| p.words).collect();
        assert_eq!(words, alone);
    }

    /// Review 1: beside Han, toned pinyin is Mandarin even with the Vietnamese chip — "hǎo" parses
    /// as the Vietnamese word "hao", but 你 beside it makes the line pinyin's.
    #[test]
    fn toned_pinyin_beside_han_is_mandarin_under_the_vietnamese_chip() {
        let vi_kinds = |text: &str| {
            runs(text, is_pinyin_line(text, Lang::Vi), Lang::Vi)
                .into_iter()
                .map(|r| match r {
                    Run::Mandarin(t) => format!("zh:{}", t.trim()),
                    Run::Latin(t) => format!("la:{}", t.trim()),
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(vi_kinds("nǐ hǎo 你"), ["zh:nǐ hǎo 你"]);
        assert_eq!(vi_kinds("ni3 hao3 你"), ["zh:ni3 hao3 你"]);
    }

    /// Review 4: the curly apostrophe is straightened before the Vietnamese fallback reader, so
    /// "can't" stays one word instead of splitting at the apostrophe.
    #[test]
    fn a_curly_apostrophe_keeps_one_word() {
        let (g2p, zh, es) = (EnglishG2P::default(), MandarinLexicon::default(), SpanishG2P::new());
        let words: Vec<String> = to_phrases("can\u{2019}t", Lang::Vi, &g2p, &es, &zh)
            .into_iter()
            .flat_map(|phrase| phrase.words)
            .collect();
        assert_eq!(words, ["can't"]);
    }

    /// Review 5: "好 mưa" — mưa's nucleus (ɯə) is a vowel only under the Vietnamese chip, so it
    /// ends the phrase and 好 keeps the plain third tone, not the phrase-final rise.
    #[test]
    fn a_third_tone_before_a_vietnamese_word_is_not_phrase_final() {
        let (g2p, es) = (EnglishG2P::default(), SpanishG2P::new());
        let mut zh = MandarinLexicon::new();
        zh.load("好\thao3");
        let phrases = to_phrases("好 mưa", Lang::Vi, &g2p, &es, &zh);
        let pitched: Vec<&Segment> = phrases
            .iter()
            .flat_map(|p| &p.segments)
            .filter(|s| s.pitch.is_some())
            .collect();
        // 好's nucleus is the first toned segment; mưa's nucleus follows with its own tone
        assert_eq!(pitched.len(), 2, "好's and mưa's nuclei carry their tones");
        assert_eq!(
            pitched[0].pitch,
            Some(super::super::mandarin::tone_pitch(3, None, false)),
            "好 keeps the plain third tone; mưa ends the phrase"
        );
    }
}
