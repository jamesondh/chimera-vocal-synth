//! Modern Hebrew and Standard Arabic. Keep each letter with its combining marks so
//! mark order doesn't matter and note labels retain the spelling the singer typed.
use super::english::{Phrase, is_phrase_punct, split_keeping};
use super::syllables::FrontEnd;
use super::{Intonation, Segment, Syllable};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Script {
    Hebrew,
    Arabic,
    Roman,
}
use Script::*;

impl FrontEnd for Script {
    fn starts(&self, c: char) -> bool {
        match self {
            Hebrew => matches!(c, 'א'..='ת'),
            Arabic => matches!(c,'ء'..='غ'|'ف'..='ي'|'ٱ'),
            Roman => c == '@',
        }
    }
    fn continues(&self, c: char) -> bool {
        match self {
            Hebrew => {
                self.starts(c)
                    || matches!(c,'\u{591}'..='\u{5bd}'|'\u{5bf}'..='\u{5c2}'|'\u{5c4}'|'\u{5c5}'|'\u{5c7}'|'׳'|'\'')
            }
            Arabic => self.starts(c) || matches!(c, 'ـ' | '\u{64b}'..='\u{65f}' | '\u{670}'),
            Roman => c.is_ascii_alphabetic() || "/'ʿʾḥṣḍṭẓāīū".contains(c),
        }
    }
    fn claims(&self, w: &str) -> bool {
        *self != Roman
            || (w.starts_with("@he/") || w.starts_with("@ar/"))
                && !w[4..].contains('/')
                && w[4..]
                    .to_ascii_lowercase()
                    .contains(['a', 'i', 'u', 'e', 'o', 'ā', 'ī', 'ū'])
    }
    fn word(&self, w: &str) -> Vec<Syllable> {
        self.word_after(w, None)
    }
    fn word_after(&self, w: &str, prev: Option<&str>) -> Vec<Syllable> {
        if *self == Roman {
            return roman(&w[4..], w.starts_with("@ar/"));
        }
        let original = letters(*self, w);
        let reading = point(w);
        let mut units = if reading == w {
            original
        } else {
            let mut pointed = letters(*self, reading);
            debug_assert_eq!(pointed.len(), original.len());
            for (p, o) in pointed.iter_mut().zip(original) {
                p.text = o.text;
            }
            pointed
        };
        match self {
            Hebrew => hebrew(&mut units),
            Arabic => arabic(&mut units, prev.is_some()),
            Roman => unreachable!(),
        }
        syllables(units, *self == Arabic, reading)
    }
}

// Only supply missing points for an exact match. An explicit reading always wins.
fn point(w: &str) -> &str {
    match w {
        "העולם" => "הָעוֹלָם",
        "כל" => "כָּל",
        "מכל" => "מִכָּל",
        "בכל" => "בְּכָל",
        "לכל" => "לְכָל",
        "שלום" => "שָׁלוֹם",
        "עולם" => "עוֹלָם",
        "תודה" => "תּוֹדָה",
        "רבה" => "רַבָּה",
        "בוקר" => "בּוֹקֶר",
        "טוב" => "טוֹב",
        "לילה" => "לַיְלָה",
        "אהבה" => "אַהֲבָה",
        "אני" => "אֲנִי",
        "אוהב" => "אוֹהֵב",
        "אותך" => "אוֹתְךָ",
        "ישראל" => "יִשְׂרָאֵל",
        "עברית" => "עִבְרִית",
        "שיר" => "שִׁיר",
        "מה" => "מַה",
        "שלומך" => "שְׁלוֹמְךָ",
        "בית" => "בַּיִת",
        "מים" => "מַיִם",
        "חיים" => "חַיִּים",
        "חג" => "חַג",
        "שמח" => "שָׂמֵחַ",
        "بالعالم" => "بِالْعَالَم",
        "مرحبا" => "مَرْحَبَا",
        "مرحباً" | "مرحبًا" => "مَرْحَبًا",
        "أهلا" | "أهلاً" | "أهلًا" => "أَهْلًا",
        "سلام" => "سَلَام",
        "السلام" => "اَلسَّلَام",
        "عليكم" => "عَلَيْكُمْ",
        "وعليكم" => "وَعَلَيْكُمْ",
        "العالم" => "اَلْعَالَم",
        "عالم" => "عَالَم",
        "يا" => "يَا",
        "شكرا" | "شكرًا" | "شكراً" => "شُكْرًا",
        "صباح" => "صَبَاح",
        "الخير" => "اَلْخَيْر",
        "كيف" => "كَيْف",
        "حالك" => "حَالُكَ",
        "أنا" => "أَنَا",
        "أحبك" => "أُحِبُّكَ",
        "العربية" => "اَلْعَرَبِيَّة",
        "الله" => "اَللّٰه",
        "الشمس" => "اَلشَّمْس",
        "القمر" => "اَلْقَمَر",
        "كتاب" => "كِتَاب",
        "بيت" => "بَيْت",
        _ => w,
    }
}

#[derive(Default)]
struct Unit<'a> {
    text: &'a str,
    base: char,
    marks: &'a str,
    c: &'static str,
    v: &'static str,
    long: bool,
    double: bool,
    tail: &'static str,
}
fn letters(script: Script, w: &str) -> Vec<Unit<'_>> {
    let mut out = vec![];
    let mut iter = w
        .char_indices()
        .filter(|&(_, c)| script.starts(c))
        .peekable();
    while let Some((i, base)) = iter.next() {
        let text = &w[i..iter.peek().map_or(w.len(), |p| p.0)];
        out.push(Unit {
            text,
            base,
            marks: &text[base.len_utf8()..],
            ..Default::default()
        });
    }
    out
}

fn hebrew(us: &mut [Unit]) {
    let bare = !us.iter().any(|u| {
        u.marks
            .contains(['\u{5b0}', 'ֱ', 'ֲ', 'ֳ', 'ִ', 'ֵ', 'ֶ', 'ַ', 'ָ', 'ֹ', 'ֺ', 'ֻ', 'ׇ'])
            || u.base == 'ו' && u.marks.contains('ּ')
    });
    let n = us.len();
    // Ordinary qamats also spells /o/ in kol and its prefixed forms.
    // Match base letters so the order of dagesh and vowel marks is immaterial.
    let spelling: String = us.iter().map(|u| u.base).collect();
    let kol = matches!(
        spelling.as_str(),
        "כל" | "מכל"
            | "בכל"
            | "לכל"
            | "וכל"
            | "שכל"
            | "הכל"
            | "שבכל"
            | "ובכל"
            | "ומכל"
            | "ולכל"
            | "שמכל"
            | "שלכל"
    ) && us[n - 1].marks.is_empty();
    for i in 0..n {
        let last = i + 1 == n;
        let prev = if i == 0 { "" } else { us[i - 1].v };
        let u = &mut us[i];
        let m = u.marks;
        let hard = m.contains('ּ') || bare && i == 0 && !m.contains('ֿ');
        u.v = m
            .chars()
            .find_map(|c| match c {
                'ִ' => Some("i"),
                'ֵ' | 'ֶ' | 'ֱ' => Some("e"),
                'ָ' if kol && i + 2 == n => Some("o"),
                'ָ' if i == 0 && matches!(spelling.as_str(), "חכמה" | "חכמת" | "מרדכי") => {
                    Some("o")
                }
                'ַ' | 'ָ' | 'ֲ' => Some("a"),
                'ֹ' | 'ֺ' | 'ֳ' | 'ׇ' => Some("o"),
                'ֻ' => Some("u"),
                'ְ' if i == 0 && "בלמנר".contains(u.base) => Some("e"),
                _ => None,
            })
            .unwrap_or("");
        u.c = match u.base {
            'א' | 'ע' if i > 0 && u.v.is_empty() && !bare => "",
            'א' | 'ע' => "ʔ",
            'ב' if hard => "b",
            'ב' => "v",
            'ג' if m.contains(['׳', '\'']) => "dʒ",
            'ג' => "g",
            'ד' => "d",
            'ה' if last && !m.contains('ּ') && u.v.is_empty() => "",
            'ה' => "h",
            'ו' if u.v == "o" || m.contains('ּ') && u.v.is_empty() || bare && i > 0 => {
                if u.v.is_empty() {
                    u.v = if bare { "o" } else { "u" };
                }
                ""
            }
            'ו' => "v",
            'ז' if m.contains(['׳', '\'']) => "ʒ",
            'ז' => "z",
            'כ' | 'ך' if hard => "k",
            'ח' | 'כ' | 'ך' => "χ",
            'ט' | 'ת' => "t",
            'י' if u.v.is_empty() && matches!(prev, "i" | "e") => "",
            'י' if bare && i > 0 => {
                u.v = "i";
                ""
            }
            'י' => "j",
            'ל' => "l",
            'מ' | 'ם' => "m",
            'נ' | 'ן' => "n",
            'ס' => "s",
            'פ' | 'ף' if hard => "p",
            'פ' | 'ף' => "f",
            'צ' | 'ץ' if m.contains(['׳', '\'']) => "tʃ",
            'צ' | 'ץ' => "ts",
            'ק' => "k",
            'ר' => "ʁ",
            'ש' if m.contains('ׂ') => "s",
            'ש' => "ʃ",
            _ => "",
        };
        // Furtive patah is heard before the final guttural.
        if last && i > 0 && matches!(u.base, 'ח' | 'ע' | 'ה') && m.contains('ַ') {
            u.tail = u.c;
            u.c = "";
        }
    }
    if bare {
        guess(us);
    }
}

fn arabic(us: &mut [Unit], connected: bool) {
    let bare = !us
        .iter()
        .any(|u| u.marks.chars().any(|c| matches!(c, 'ً'..='ِ' | 'ْ' | 'ٰ')));
    let n = us.len();
    let prefix = usize::from(
        n > 3
            && matches!(us[0].base, 'ب' | 'و' | 'ف' | 'ك')
            && us[1].base == 'ا'
            && us[2].base == 'ل',
    );
    let article =
        n > prefix + 2 && matches!(us[prefix].base, 'ا' | 'ٱ') && us[prefix + 1].base == 'ل';
    let sun = article && "تثدذرزسشصضطظلن".contains(us[prefix + 2].base);
    for i in 0..n {
        let (before, rest) = us.split_at_mut(i);
        let u = &mut rest[0];
        let m = u.marks;
        u.double = m.contains('ّ') || sun && i == prefix + 2;
        u.v = m
            .chars()
            .find_map(|c| match c {
                'َ' | 'ً' | 'ٰ' => Some("a"),
                'ِ' | 'ٍ' => Some("i"),
                'ُ' | 'ٌ' => Some("u"),
                _ => None,
            })
            .unwrap_or("");
        u.long = m.contains('ٰ');
        if m.contains(['ً', 'ٌ', 'ٍ']) {
            u.tail = "n";
        }
        // Explicit hamzat al-wasl drops out in connected lyrics, but sounds after a pause.
        if connected && article && i == 0 && u.base == 'ٱ' && m.is_empty() {
            continue;
        }
        if i == prefix + 1 && sun {
            continue;
        }
        // In بِالـ the article's alif has no vowel of its own.
        if prefix == 1 && i == 1 {
            if before[0].v.is_empty() {
                before[0].v = if before[0].base == 'ب' { "i" } else { "a" };
            }
            continue;
        }
        if let Some(prev) = before.last_mut() {
            if u.base == 'ا' && (prev.tail == "n" || m.contains('ً')) {
                prev.v = "a";
                prev.tail = "n";
                u.v = "";
                u.tail = "";
                continue;
            }
            if u.v.is_empty() && !u.double && !m.contains(['ْ', 'ٔ', 'ٕ', 'ٓ']) {
                let carrier = match u.base {
                    'ا' | 'ى' => "a",
                    'و' => "u",
                    'ي' => "i",
                    _ => "",
                };
                if !carrier.is_empty()
                    && (prev.v == carrier
                        || prev.v == "ɑ" && carrier == "a"
                        || prev.v.is_empty() && matches!(u.base, 'ا' | 'ى')
                        || bare && !prev.c.is_empty() && prev.v.is_empty())
                {
                    if prev.v.is_empty() {
                        prev.v = carrier;
                    }
                    prev.long = true;
                    continue;
                }
            }
        }
        u.c = match u.base {
            'آ' => {
                u.v = "a";
                u.long = true;
                "ʔ"
            }
            'ا' if m.contains('ٓ') => {
                u.v = "a";
                u.long = true;
                "ʔ"
            }
            'ا' | 'ٱ' if i == 0 => {
                if u.v.is_empty() {
                    u.v = if m.contains('ٕ') { "i" } else { "a" }
                };
                "ʔ"
            }
            'أ' | 'ؤ' | 'ئ' | 'إ' | 'ء' | 'ا' => "ʔ",
            'ب' => "b",
            'ت' | 'ط' => "t",
            'ث' => "θ",
            'ج' => "dʒ",
            'ح' => "ħ",
            'خ' => "x",
            'د' | 'ض' => "d",
            'ذ' | 'ظ' => "ð",
            'ر' => "r",
            'ز' => "z",
            'س' | 'ص' => "s",
            'ش' => "ʃ",
            'ع' => "ʕ",
            'غ' => "ɣ",
            'ف' => "f",
            'ق' => "q",
            'ك' => "k",
            'ل' => "l",
            'م' => "m",
            'ن' => "n",
            'ه' => "h",
            'و' | 'ي' if m.contains('ٔ') => "ʔ",
            'و' => "w",
            'ي' => "j",
            'ة' if i + 1 == n && u.v.is_empty() => {
                if let Some(p) = before.last_mut() {
                    if p.v.is_empty() {
                        p.v = "a"
                    }
                };
                ""
            }
            'ة' => "t",
            _ => "",
        };
        if matches!(u.base, 'ص' | 'ض' | 'ط' | 'ظ') && u.v == "a" {
            u.v = "ɑ"
        }
    }
    if bare {
        guess(&mut us[if article { prefix + 2 } else { 0 }..]);
    }
}

// With no points, break long clusters conservatively. A guess is not a dictionary.
fn guess(us: &mut [Unit]) {
    for i in 0..us.len() {
        if us[i].v.is_empty()
            && !us[i].c.is_empty()
            && (i + 2 < us.len() && !us[i + 1].c.is_empty() && !us[i + 2].c.is_empty()
                || i == 0 && !us.iter().any(|u| !u.v.is_empty()))
        {
            us[i].v = "a";
        }
    }
}

fn roman(w: &str, ar: bool) -> Vec<Syllable> {
    let mut units: Vec<Unit> = vec![];
    let lower = w.to_ascii_lowercase();
    let mut rest = lower.as_str();
    while let Some(ch) = rest.chars().next() {
        let mut size = ch.len_utf8();
        let mut u = Unit::default();
        if let Some((pair, ipa)) = [
            ("sh", "ʃ"),
            ("kh", if ar { "x" } else { "χ" }),
            ("gh", "ɣ"),
            ("th", "θ"),
            ("dh", "ð"),
            ("ts", "ts"),
            ("ch", "tʃ"),
        ]
        .into_iter()
        .find(|(p, _)| rest.starts_with(p))
        {
            size = pair.len();
            u.c = ipa;
        } else {
            match ch {
                'a' | 'ā' => u.v = "a",
                'e' => u.v = "e",
                'i' | 'ī' => u.v = "i",
                'o' => u.v = "o",
                'u' | 'ū' => u.v = "u",
                _ => {
                    u.c = match ch {
                        'b' => "b",
                        'd' | 'ḍ' => "d",
                        'f' => "f",
                        'g' => "g",
                        'h' => "h",
                        'ḥ' => {
                            if ar {
                                "ħ"
                            } else {
                                "χ"
                            }
                        }
                        'j' => "dʒ",
                        'k' => "k",
                        'l' => "l",
                        'm' => "m",
                        'n' => "n",
                        'p' => "p",
                        'q' => "q",
                        'r' => {
                            if ar {
                                "r"
                            } else {
                                "ʁ"
                            }
                        }
                        's' | 'ṣ' => "s",
                        't' | 'ṭ' => "t",
                        'v' => "v",
                        'w' => "w",
                        'y' => "j",
                        'z' => "z",
                        'ẓ' => "ð",
                        'ʿ' if ar => "ʕ",
                        'ʿ' | 'ʾ' | '\'' => "ʔ",
                        _ => "",
                    }
                }
            }
        }
        u.long = matches!(ch, 'ā' | 'ī' | 'ū');
        if ar && rest[size..].starts_with(&rest[..size]) {
            u.double = !u.c.is_empty();
            u.long = !u.v.is_empty();
            size *= 2;
        }
        let offset = w.len() - rest.len();
        u.text = &w[offset..offset + size];
        rest = &rest[size..];
        units.push(u);
    }
    syllables(units, ar, w)
}

fn syllables(units: Vec<Unit>, ar: bool, reading: &str) -> Vec<Syllable> {
    let furtive = !ar && units.last().is_some_and(|u| !u.tail.is_empty());
    let mut out: Vec<Syllable> = vec![];
    // Between vowels, the final consonant starts the next syllable. Carry
    // its byte offset too, so silent letters remain with the preceding vowel.
    let mut pending = vec![];
    let mut text = String::new();
    let mut cut = 0;
    for u in units {
        if !u.c.is_empty() {
            cut = text.len();
            let mut c = Segment::new(u.c);
            if matches!(u.c, "p" | "t" | "k" | "q" | "ts" | "tʃ") {
                c.aspirated = Some(false);
            }
            if u.double {
                c.dur = Some(0.16);
            }
            pending.push(c);
        }
        text.push_str(u.text);
        if u.v.is_empty() {
            continue;
        }
        if let Some(prev) = out.last_mut() {
            let keep = pending.len().saturating_sub(1);
            prev.coda.extend(pending.drain(..keep));
            if !pending.is_empty() {
                prev.text.push_str(&text[..cut]);
                text.drain(..cut);
            }
        }
        let mut nucleus = Segment::new(u.v);
        if u.long {
            nucleus.length = Some(1.8);
        }
        let mut s = Syllable {
            text: std::mem::take(&mut text),
            onset: std::mem::take(&mut pending),
            nucleus,
            ..Default::default()
        };
        if !u.tail.is_empty() {
            s.coda.push(Segment::new(u.tail));
        }
        out.push(s);
    }
    let n = out.len();
    let Some(last) = out.last_mut() else {
        return out;
    };
    last.text.push_str(&text);
    last.coda.extend(pending);
    // Arabic final superheavy, then heavy penult, otherwise antepenult.
    // Count a doubled onset as closing the preceding syllable.
    let stress = if ar && n > 1 && last.coda.len() + usize::from(last.nucleus.length.is_some()) < 2
    {
        let pen = &out[n - 2];
        if pen.nucleus.length.is_some()
            || !pen.coda.is_empty()
            || out[n - 1].onset.iter().any(|c| c.dur.is_some())
        {
            n - 2
        } else {
            n.saturating_sub(3)
        }
    } else if !ar
        && n > 1
        && (furtive || matches!(reading, "בּוֹקֶר" | "מַיִם" | "בַּיִת" | "לַיְלָה" | "סֵפֶר" | "מֶלֶךְ"))
    {
        n - 2
    } else {
        n - 1
    };
    for (i, s) in out.iter_mut().enumerate() {
        s.nucleus.stress = Some(u8::from(i == stress));
    }
    out
}

pub(crate) fn punctuation(c: char) -> bool {
    matches!(c, '،' | '؛' | '؟' | '۔' | '׃')
}

// Keep each run of Latin speech in its own front end so English allophones
// never rewrite a Hebrew /l/ or an Arabic /t/.
pub(crate) fn speech(text: &str, latin: impl Fn(&str) -> Vec<Phrase>) -> Vec<Phrase> {
    if !text.contains(|c| Hebrew.starts(c) || Arabic.starts(c) || punctuation(c))
        && !text.contains("@he/")
        && !text.contains("@ar/")
    {
        return latin(text);
    }
    let mut result = vec![];
    let parts = split_keeping(text, |c| is_phrase_punct(c) || punctuation(c) || c == '\n');
    for pair in parts.chunks(2) {
        let delim = pair.get(1).map_or("", String::as_str);
        let mut p = Phrase {
            segments: vec![],
            words: vec![],
            intonation: if delim.contains(['?', '؟']) {
                Intonation::Question
            } else {
                Intonation::Statement
            },
            pause: if delim.is_empty() {
                0.3
            } else if delim.contains(['.', '!', '?', '؟', '۔', '׃']) {
                0.35
            } else {
                0.18
            },
        };
        let mut rest = pair[0].as_str();
        let mut start = 0;
        while let Some((i, c)) = rest[start..]
            .char_indices()
            .find(|&(_, c)| Hebrew.starts(c) || Arabic.starts(c) || Roman.starts(c))
        {
            let i = i + start;
            let script = if Hebrew.starts(c) {
                Hebrew
            } else if Arabic.starts(c) {
                Arabic
            } else {
                Roman
            };
            let end = i + c.len_utf8();
            let end = rest[end..]
                .find(|c| !script.continues(c))
                .map_or(rest.len(), |j| end + j);
            let word = &rest[i..end];
            if !script.claims(word) {
                start = end;
                continue;
            }
            append_latin(&mut p, latin(&rest[..i]));
            let first = p.segments.len();
            for s in script.word(word) {
                p.segments.extend(s.onset);
                p.segments.push(s.nucleus);
                p.segments.extend(s.coda);
            }
            if let Some(last) = p.segments[first..].last_mut() {
                last.word_end = Some(true);
                p.words
                    .push(if script == Roman { &word[4..] } else { word }.to_string());
            }
            rest = &rest[end..];
            start = 0;
        }
        append_latin(&mut p, latin(rest));
        if !p.segments.is_empty() {
            result.push(p);
        }
    }
    result
}
fn append_latin(p: &mut Phrase, runs: Vec<Phrase>) {
    for run in runs {
        p.words.extend(run.words);
        p.segments.extend(run.segments);
    }
}
