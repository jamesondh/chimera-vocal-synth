use std::borrow::Cow;

use super::syllables::{is_pinyin_only, FrontEnd};
use super::{Intonation, Phrase, Segment, Syllable};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Bac, // Hà Nội
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Ngang, // không dấu
    Huyen, // `
    Sac,   // ´
    Hoi,   // ̉
    Nga,   // ˜
    Nang,  // .
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViSegment {
    pub ipa: &'static str,
    pub aspirated: Option<bool>,
    pub vot: Option<f32>, // tính bằng giây (ví dụ 0.06–0.09 cho bật hơi)
    pub dur: Option<f32>, // ghi đè thời lượng nếu cần (tính bằng giây)
}

impl ViSegment {
    pub const fn new(ipa: &'static str) -> Self {
        Self {
            ipa,
            aspirated: None,
            vot: None,
            dur: None,
        }
    }

    pub const fn aspirated(ipa: &'static str, vot: f32) -> Self {
        Self {
            ipa,
            aspirated: Some(true),
            vot: Some(vot),
            dur: None,
        }
    }

    pub const fn unaspirated(ipa: &'static str) -> Self {
        Self {
            ipa,
            aspirated: Some(false),
            vot: None,
            dur: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViSyllable {
    pub text: String,
    pub onset: Vec<ViSegment>,
    pub nucleus: ViSegment,
    pub coda: Vec<ViSegment>,
    pub tone: Tone,
    pub nasal_lead: Option<f32>, // mũi hoá phần cuối nguyên âm trước m/n/ng/nh
    pub word_end: bool,
    pub phrase_end: bool,
}

fn is_combining_mark(c: char) -> bool {
    matches!(
        c,
        '\u{0300}'
            | '\u{0301}'
            | '\u{0302}'
            | '\u{0303}'
            | '\u{0306}'
            | '\u{0309}'
            | '\u{031B}'
            | '\u{0323}'
            | '\u{0340}'
            | '\u{0341}'
    )
}

fn compose_quality_after_tone(vowel: char, mark: char) -> Option<char> {
    Some(match (vowel, mark) {
        ('à', '\u{0302}') => 'ầ',
        ('á', '\u{0302}') => 'ấ',
        ('ả', '\u{0302}') => 'ẩ',
        ('ã', '\u{0302}') => 'ẫ',
        ('ạ', '\u{0302}') => 'ậ',
        ('à', '\u{0306}') => 'ằ',
        ('á', '\u{0306}') => 'ắ',
        ('ả', '\u{0306}') => 'ẳ',
        ('ã', '\u{0306}') => 'ẵ',
        ('ạ', '\u{0306}') => 'ặ',
        ('è', '\u{0302}') => 'ề',
        ('é', '\u{0302}') => 'ế',
        ('ẻ', '\u{0302}') => 'ể',
        ('ẽ', '\u{0302}') => 'ễ',
        ('ẹ', '\u{0302}') => 'ệ',
        ('ò', '\u{0302}') => 'ồ',
        ('ó', '\u{0302}') => 'ố',
        ('ỏ', '\u{0302}') => 'ổ',
        ('õ', '\u{0302}') => 'ỗ',
        ('ọ', '\u{0302}') => 'ộ',
        ('ò', '\u{031B}') => 'ờ',
        ('ó', '\u{031B}') => 'ớ',
        ('ỏ', '\u{031B}') => 'ở',
        ('õ', '\u{031B}') => 'ỡ',
        ('ọ', '\u{031B}') => 'ợ',
        ('ù', '\u{031B}') => 'ừ',
        ('ú', '\u{031B}') => 'ứ',
        ('ủ', '\u{031B}') => 'ử',
        ('ũ', '\u{031B}') => 'ữ',
        ('ụ', '\u{031B}') => 'ự',
        _ => return None,
    })
}

/// Composes Vietnamese letters into NFC so the tone parser never sees an orphaned mark.
/// Two decomposed forms reach it: NFD (`e` + U+0302 + U+0323) and partial composition — a
/// precomposed quality vowel (`ê` `ô` `ơ` `ư` `ă` `â`) followed by a separate tone mark
/// (e.g. `Ê` + U+0323). Both become the single precomposed character (`ệ`) that
/// `extract_tone_and_clean` matches; otherwise the tone mark is orphaned and the tone lost.
/// A vowel composes at most one quality mark (circumflex, breve, horn) and one tone mark
/// (grave, acute, hook, tilde, dot), so the order the marks arrive in does not change the
/// result. Expects lowercase (callers lowercase first); Borrowed when there is nothing to
/// compose.
fn normalize_nfc(text: &str) -> Cow<'_, str> {
    if !text.contains([
        '\u{0300}',
        '\u{0301}',
        '\u{0302}',
        '\u{0303}',
        '\u{0306}',
        '\u{0309}',
        '\u{031B}',
        '\u{0323}',
        '\u{0340}',
        '\u{0341}',
    ]) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        if let Some(composed) = chars
            .peek()
            .and_then(|&mark| compose_quality_after_tone(c, mark))
        {
            chars.next();
            out.push(composed);
            continue;
        }

        // Expand a precomposed quality vowel to its base letter and quality mark so a
        // following tone mark composes with it (partial composition).
        let (base, expanded_quality) = match c {
            'ê' => ('e', Some('\u{0302}')),
            'ô' => ('o', Some('\u{0302}')),
            'ơ' => ('o', Some('\u{031B}')),
            'ư' => ('u', Some('\u{031B}')),
            'ă' => ('a', Some('\u{0306}')),
            'â' => ('a', Some('\u{0302}')),
            _ => (c, None),
        };
        if !matches!(base, 'a' | 'e' | 'i' | 'o' | 'u' | 'y') {
            out.push(c);
            continue;
        }

        let mut marks = Vec::new();
        marks.extend(expanded_quality);
        while chars.peek().is_some_and(|&next| is_combining_mark(next)) {
            marks.push(chars.next().unwrap());
        }

        let quality_mark = marks
            .iter()
            .copied()
            .find(|mark| matches!(mark, '\u{0302}' | '\u{0306}' | '\u{031B}'));
        let quality = quality_mark.map(|mark| match mark {
            '\u{0302}' => '^',
            '\u{0306}' => '~',
            _ => '+',
        });
        let vowel = match (base, quality) {
            ('a', Some('^')) => 'â',
            ('a', Some('~')) => 'ă',
            ('e', Some('^')) => 'ê',
            ('o', Some('^')) => 'ô',
            ('o', Some('+')) => 'ơ',
            ('u', Some('+')) => 'ư',
            _ => base,
        };
        let tone_mark = marks.iter().copied().find(|mark| {
            matches!(
                mark,
                '\u{0300}'
                    | '\u{0301}'
                    | '\u{0309}'
                    | '\u{0303}'
                    | '\u{0323}'
                    | '\u{0340}'
                    | '\u{0341}'
            )
        });
        let tone = tone_mark.map(|mark| match mark {
            '\u{0300}' | '\u{0340}' => Tone::Huyen,
            '\u{0301}' | '\u{0341}' => Tone::Sac,
            '\u{0309}' => Tone::Hoi,
            '\u{0303}' => Tone::Nga,
            _ => Tone::Nang,
        });
        let composed = match (vowel, tone) {
            ('a', Some(Tone::Huyen)) => 'à',
            ('a', Some(Tone::Sac)) => 'á',
            ('a', Some(Tone::Hoi)) => 'ả',
            ('a', Some(Tone::Nga)) => 'ã',
            ('a', Some(Tone::Nang)) => 'ạ',
            ('ă', Some(Tone::Huyen)) => 'ằ',
            ('ă', Some(Tone::Sac)) => 'ắ',
            ('ă', Some(Tone::Hoi)) => 'ẳ',
            ('ă', Some(Tone::Nga)) => 'ẵ',
            ('ă', Some(Tone::Nang)) => 'ặ',
            ('â', Some(Tone::Huyen)) => 'ầ',
            ('â', Some(Tone::Sac)) => 'ấ',
            ('â', Some(Tone::Hoi)) => 'ẩ',
            ('â', Some(Tone::Nga)) => 'ẫ',
            ('â', Some(Tone::Nang)) => 'ậ',
            ('e', Some(Tone::Huyen)) => 'è',
            ('e', Some(Tone::Sac)) => 'é',
            ('e', Some(Tone::Hoi)) => 'ẻ',
            ('e', Some(Tone::Nga)) => 'ẽ',
            ('e', Some(Tone::Nang)) => 'ẹ',
            ('ê', Some(Tone::Huyen)) => 'ề',
            ('ê', Some(Tone::Sac)) => 'ế',
            ('ê', Some(Tone::Hoi)) => 'ể',
            ('ê', Some(Tone::Nga)) => 'ễ',
            ('ê', Some(Tone::Nang)) => 'ệ',
            ('i', Some(Tone::Huyen)) => 'ì',
            ('i', Some(Tone::Sac)) => 'í',
            ('i', Some(Tone::Hoi)) => 'ỉ',
            ('i', Some(Tone::Nga)) => 'ĩ',
            ('i', Some(Tone::Nang)) => 'ị',
            ('o', Some(Tone::Huyen)) => 'ò',
            ('o', Some(Tone::Sac)) => 'ó',
            ('o', Some(Tone::Hoi)) => 'ỏ',
            ('o', Some(Tone::Nga)) => 'õ',
            ('o', Some(Tone::Nang)) => 'ọ',
            ('ô', Some(Tone::Huyen)) => 'ồ',
            ('ô', Some(Tone::Sac)) => 'ố',
            ('ô', Some(Tone::Hoi)) => 'ổ',
            ('ô', Some(Tone::Nga)) => 'ỗ',
            ('ô', Some(Tone::Nang)) => 'ộ',
            ('ơ', Some(Tone::Huyen)) => 'ờ',
            ('ơ', Some(Tone::Sac)) => 'ớ',
            ('ơ', Some(Tone::Hoi)) => 'ở',
            ('ơ', Some(Tone::Nga)) => 'ỡ',
            ('ơ', Some(Tone::Nang)) => 'ợ',
            ('u', Some(Tone::Huyen)) => 'ù',
            ('u', Some(Tone::Sac)) => 'ú',
            ('u', Some(Tone::Hoi)) => 'ủ',
            ('u', Some(Tone::Nga)) => 'ũ',
            ('u', Some(Tone::Nang)) => 'ụ',
            ('ư', Some(Tone::Huyen)) => 'ừ',
            ('ư', Some(Tone::Sac)) => 'ứ',
            ('ư', Some(Tone::Hoi)) => 'ử',
            ('ư', Some(Tone::Nga)) => 'ữ',
            ('ư', Some(Tone::Nang)) => 'ự',
            ('y', Some(Tone::Huyen)) => 'ỳ',
            ('y', Some(Tone::Sac)) => 'ý',
            ('y', Some(Tone::Hoi)) => 'ỷ',
            ('y', Some(Tone::Nga)) => 'ỹ',
            ('y', Some(Tone::Nang)) => 'ỵ',
            _ => vowel,
        };
        out.push(composed);
        let quality_used = vowel != base;
        let tone_used = composed != vowel;
        for mark in marks {
            let consumed = (quality_used && Some(mark) == quality_mark)
                || (tone_used && Some(mark) == tone_mark);
            if !consumed {
                out.push(mark);
            }
        }
    }

    Cow::Owned(out)
}

/// Lowercases and NFC-composes Vietnamese text so word recognition and the tone parser see
/// precomposed characters, never orphaned combining marks.
fn compose_vietnamese(text: &str) -> String {
    let lower = text.to_lowercase();
    normalize_nfc(&lower).into_owned()
}

// ==========================================
// 1. TÁCH DẤU THANH ĐIỆU (NFC và NFD)
// ==========================================
pub fn extract_tone_and_clean(raw: &str) -> (String, Tone) {
    let mut tone = Tone::Ngang;
    let mut out = String::with_capacity(raw.len());

    for ch in compose_vietnamese(raw).chars() {
        // Nhóm chữ có dấu thanh -> (chữ giữ dấu mũ/móc, thanh điệu)
        let mapped = match ch {
            // Huyền
            'à' => ('a', Tone::Huyen),
            'ằ' => ('ă', Tone::Huyen),
            'ầ' => ('â', Tone::Huyen),
            'è' => ('e', Tone::Huyen),
            'ề' => ('ê', Tone::Huyen),
            'ì' => ('i', Tone::Huyen),
            'ò' => ('o', Tone::Huyen),
            'ồ' => ('ô', Tone::Huyen),
            'ờ' => ('ơ', Tone::Huyen),
            'ù' => ('u', Tone::Huyen),
            'ừ' => ('ư', Tone::Huyen),
            'ỳ' => ('y', Tone::Huyen),
            // Sắc
            'á' => ('a', Tone::Sac),
            'ắ' => ('ă', Tone::Sac),
            'ấ' => ('â', Tone::Sac),
            'é' => ('e', Tone::Sac),
            'ế' => ('ê', Tone::Sac),
            'í' => ('i', Tone::Sac),
            'ó' => ('o', Tone::Sac),
            'ố' => ('ô', Tone::Sac),
            'ớ' => ('ơ', Tone::Sac),
            'ú' => ('u', Tone::Sac),
            'ứ' => ('ư', Tone::Sac),
            'ý' => ('y', Tone::Sac),
            // Hỏi
            'ả' => ('a', Tone::Hoi),
            'ẳ' => ('ă', Tone::Hoi),
            'ẩ' => ('â', Tone::Hoi),
            'ẻ' => ('e', Tone::Hoi),
            'ể' => ('ê', Tone::Hoi),
            'ỉ' => ('i', Tone::Hoi),
            'ỏ' => ('o', Tone::Hoi),
            'ổ' => ('ô', Tone::Hoi),
            'ở' => ('ơ', Tone::Hoi),
            'ủ' => ('u', Tone::Hoi),
            'ử' => ('ư', Tone::Hoi),
            'ỷ' => ('y', Tone::Hoi),
            // Ngã
            'ã' => ('a', Tone::Nga),
            'ẵ' => ('ă', Tone::Nga),
            'ẫ' => ('â', Tone::Nga),
            'ẽ' => ('e', Tone::Nga),
            'ễ' => ('ê', Tone::Nga),
            'ĩ' => ('i', Tone::Nga),
            'õ' => ('o', Tone::Nga),
            'ỗ' => ('ô', Tone::Nga),
            'ỡ' => ('ơ', Tone::Nga),
            'ũ' => ('u', Tone::Nga),
            'ữ' => ('ư', Tone::Nga),
            'ỹ' => ('y', Tone::Nga),
            // Nặng
            'ạ' => ('a', Tone::Nang),
            'ặ' => ('ă', Tone::Nang),
            'ậ' => ('â', Tone::Nang),
            'ẹ' => ('e', Tone::Nang),
            'ệ' => ('ê', Tone::Nang),
            'ị' => ('i', Tone::Nang),
            'ọ' => ('o', Tone::Nang),
            'ộ' => ('ô', Tone::Nang),
            'ợ' => ('ơ', Tone::Nang),
            'ụ' => ('u', Tone::Nang),
            'ự' => ('ư', Tone::Nang),
            'ỵ' => ('y', Tone::Nang),
            // Không dấu thanh (giữ nguyên)
            other => (other, Tone::Ngang),
        };

        out.push(mapped.0);
        if mapped.1 != Tone::Ngang {
            tone = mapped.1;
        }
    }

    (out, tone)
}

/// Đọc tên chữ cái tiếng Việt khi gõ phụ âm đứng riêng (tránh rơi vào `_ => "a"` thành ba, ca, đa...).
fn spell_standalone_consonant(s: &str) -> Option<&'static str> {
    match s {
        "b" => Some("bê"),
        "c" => Some("xê"),
        "d" => Some("dê"),
        "đ" => Some("đê"),
        "g" => Some("gờ"),
        "h" => Some("hát"),
        "k" => Some("ca"),
        "l" => Some("lờ"),
        "m" => Some("mờ"),
        "n" => Some("nờ"),
        "p" => Some("pê"),
        "q" => Some("quy"),
        "r" => Some("rờ"),
        "s" => Some("ét"),
        "t" => Some("tê"),
        "v" => Some("vê"),
        "x" => Some("ích"),
        _ => None,
    }
}

// ==========================================
// 2. TÁCH & ÁNH XẠ ÂM ĐẦU (ONSET)
// ==========================================
fn split_onset<'a>(s: &'a str, dialect: Dialect) -> (Vec<ViSegment>, &'a str) {
    // "gi" là digraph onset /z/ chỉ trước nguyên âm; trước phụ âm, đứng một mình, hoặc trước ê
    // thì "i" thuộc vần: "gin" -> vần "in", "giê" -> vần "iê", "gì" -> vần "i". Luật này sống ở
    // đây (một nguồn duy nhất) nên mọi nơi tách âm đầu thấy cùng một
    // cách đọc, không lệch nhau.
    if let Some(rest) = s.strip_prefix("gi") {
        let keeps_i = match rest.chars().next() {
            None => true, // "gi" đứng một mình ("gì")
            Some(c) => c == 'ê' || !is_vi_vowel(c),
        };
        let rhyme = if keeps_i { &s[1..] } else { &s[2..] };
        return (vec![map_gi_d(dialect)], rhyme);
    }

    // Khớp từ dài nhất -> ngắn nhất
    let patterns: &[&str] = &[
        "ngh", "ng", "nh", "ch", "gh", "kh", "ph", "qu", "th", "tr", "b", "c", "d", "đ", "g",
        "h", "k", "l", "m", "n", "p", "r", "s", "t", "v", "x",
    ];

    for &pat in patterns {
        if let Some(rest) = s.strip_prefix(pat) {
            let onset = match pat {
                "ngh" | "ng" => vec![ViSegment::new("ŋ")],
                "nh" => vec![ViSegment::new("ɲ")],
                "ch" => vec![ViSegment::unaspirated("tɕ")],
                "tr" => match dialect {
                    Dialect::Bac => vec![ViSegment::unaspirated("tɕ")],
                },
                "gh" | "g" => vec![ViSegment::new("ɣ")],
                "d" => vec![map_gi_d(dialect)],
                "kh" => vec![ViSegment::new("x")],
                "ph" => vec![ViSegment::new("f")],
                "qu" => vec![ViSegment::unaspirated("k"), ViSegment::new("w")],
                "th" => vec![ViSegment::aspirated("t", 0.08)], // bật hơi mạnh
                "t" => vec![ViSegment::unaspirated("t")],
                "c" | "k" => vec![ViSegment::unaspirated("k")],
                "p" => vec![ViSegment::unaspirated("p")],
                "đ" => vec![ViSegment::new("d")],
                "b" => vec![ViSegment::new("b")],
                "h" => vec![ViSegment::new("h")],
                "l" => vec![ViSegment::new("l")],
                "m" => vec![ViSegment::new("m")],
                "n" => vec![ViSegment::new("n")],
                "r" => match dialect {
                    Dialect::Bac => vec![ViSegment::new("z")],
                },
                "s" => match dialect {
                    Dialect::Bac => vec![ViSegment::new("s")],
                },
                "v" => match dialect {
                    Dialect::Bac => vec![ViSegment::new("v")],
                },
                "x" => vec![ViSegment::new("s")],
                _ => vec![],
            };
            return (onset, rest);
        }
    }

    (vec![], s)
}

fn map_gi_d(dialect: Dialect) -> ViSegment {
    match dialect {
        Dialect::Bac => ViSegment::new("z"),
    }
}

// ==========================================
// 3. TÁCH & ÁNH XẠ VẦN (NUCLEUS + CODA)
// ==========================================
/// Vần -> (glide, nguyên âm chính, coda, nasal_lead), hoặc `None` khi vần không tạo được nguyên
/// âm hợp lệ (rỗng, hay cặp chữ không phải vần Việt như "ae"): từ đó không đọc được — không đoán
/// mò "a" như trước.
fn split_rhyme(rhyme: &str) -> Option<(Vec<ViSegment>, ViSegment, Vec<ViSegment>, Option<f32>)> {
    let mut glide = Vec::new();
    let mut r = rhyme;

    // Âm đệm -o-/-u- (ví dụ: hoa, loan, quy -> qu đã tách w ở onset; giữ nguyên "ua" như mua)
    if (r.starts_with('o') || r.starts_with('u')) && r.chars().count() > 1 {
        let mut chars = r.chars();
        let first = chars.next().unwrap();
        let next = chars.next().unwrap();
        let is_glide = matches!(
            (first, next),
            ('o', 'a' | 'ă' | 'e') | ('u', 'â' | 'ê' | 'ơ' | 'y' | 'a')
        );
        if is_glide && r != "ua" {
            glide.push(ViSegment::new("w"));
            r = &r[first.len_utf8()..];
        }
    }

    // Tách âm cuối (coda): (chữ coda, các IPA đoạn, có mũi, stop không bật hơi). "-ch" ra 2 đoạn:
    // offglide /j/ + stop /k/ với release nhẹ (bản ngữ: "bách" = /b a j k˭/); "-c" chỉ /k/.
    // Phụ âm tắc cuối -c -ch -p -t có release ngắn, không bật hơi như stop không bật hơi của Mandarin
    // và tense stop tiếng Hàn (IPA ˭); nasal (m n ng nh) và offglide không phải stop giữ nguyên.
    let coda_patterns: &[(&str, &[&str], bool, bool)] = &[
        ("ch", &["j", "k"], false, true),
        ("ng", &["ŋ"], true, false),
        ("nh", &["ɲ"], true, false),
        ("m", &["m"], true, false),
        ("n", &["n"], true, false),
        ("p", &["p"], false, true),
        ("t", &["t"], false, true),
        ("c", &["k"], false, true),
        ("i", &["j"], false, false),
        ("y", &["j"], false, false),
        ("o", &["w"], false, false),
        ("u", &["w"], false, false),
    ];

    let mut coda = Vec::new();
    let mut nasal_lead = None;
    let mut nucleus_str = r;

    for &(pat, ipas, is_nasal, unaspirated) in coda_patterns {
        if r.len() > pat.len() && r.ends_with(pat) {
            let prefix = &r[..r.len() - pat.len()];
            // Không cắt nhầm nguyên âm đôi mở thành âm cuối
            if !matches!(r, "ia" | "ua" | "ưa" | "iê" | "yê" | "uy" | "uô" | "ươ") {
                nucleus_str = prefix;
                // Stop cuối có release ngắn (˭); offglide (/j/ của "-ch") không phải stop nên giữ nguyên.
                let last = ipas.len() - 1;
                for (i, ipa) in ipas.iter().enumerate() {
                    coda.push(if i == last && unaspirated {
                        ViSegment::unaspirated(ipa)
                    } else {
                        ViSegment::new(ipa)
                    });
                }
                if is_nasal {
                    nasal_lead = Some(0.35);
                }
                break;
            }
        }
    }

    // Ánh xạ nguyên âm chính
    let nucleus_ipa = match nucleus_str {
        "iê" | "yê" | "ia" | "ya" => "iə",
        "ươ" | "ưa" => "ɯə",
        "uô" | "ua" => "uə",
        "a" => "a",
        "ă" => "a",
        "â" => "ə",
        "e" => "ɛ",
        "ê" => "e",
        "i" | "y" => "i",
        "o" => "ɔ",
        "ô" => "o",
        "ơ" => "ɤ",
        "u" => "u",
        "ư" => "ɯ",
        // Vần không ánh xạ được nguyên âm (rỗng, hay cặp chữ không phải vần Việt) -> từ không
        // đọc được; trả None thay vì đoán "a".
        _ => return None,
    };

    let mut nucleus = ViSegment::new(nucleus_ipa);
    if nucleus_str == "ă" || nucleus_str == "â" {
        nucleus.dur = Some(0.08);
    }

    Some((glide, nucleus, coda, nasal_lead))
}

// ==========================================
// 4. ĐƯỜNG CAO ĐỘ 6 THANH ĐIỆU (CHO SPEAK)
// ==========================================
fn tone_pitch_points(tone: Tone) -> Vec<[f64; 2]> {
    match tone {
        Tone::Ngang => vec![[0.0, 0.0], [1.0, 0.0]],
        Tone::Huyen => vec![[0.0, -1.5], [1.0, -3.5]],
        Tone::Sac => vec![[0.0, 0.0], [1.0, 4.5]],
        Tone::Hoi => vec![[0.0, 0.0], [0.5, -4.0], [1.0, -1.0]],
        Tone::Nga => vec![[0.0, 0.0], [0.5, -1.5], [1.0, 5.0]],
        Tone::Nang => vec![[0.0, -2.0], [1.0, -5.5]],
    }
}

// ==========================================
// 5. HÀM CHÍNH: CHUYỂN TỪ -> ÂM TIẾT
// ==========================================
/// Một từ -> một âm tiết, hoặc `None` khi từ không đọc được (vần không ánh xạ được nguyên âm hợp
/// lệ, vd "nh", "ae"). Đây là parser duy nhất cho cả Speak lẫn Sing (`Vietnamese::word` và
/// `word()`), nên hai đường không thể lệch nhau về từ nào đọc được.
pub fn word_to_syllable(
    raw: &str,
    dialect: Dialect,
    word_end: bool,
    phrase_end: bool,
) -> Option<ViSyllable> {
    let (cleaned, tone) = extract_tone_and_clean(raw);
    let (cleaned, tone) = if let Some(spelled) = spell_standalone_consonant(&cleaned) {
        extract_tone_and_clean(spelled)
    } else {
        (cleaned, tone)
    };

    let (mut onset, rhyme) = split_onset(&cleaned, dialect);
    let (glide, nucleus, coda, nasal_lead) = split_rhyme(rhyme)?;

    onset.extend(glide);

    Some(ViSyllable {
        text: raw.to_string(),
        onset,
        nucleus,
        coda,
        tone,
        // SF-6: Sing flat theo Mandarin — note/melody quyết định cao độ, tone chỉ vẽ trong Speak.
        nasal_lead,
        word_end,
        phrase_end,
    })
}

// ==========================================
// 6. ADAPTER NỐI VÀO ENGINE CHIMERA
// ==========================================
/// A Vietnamese segment as the engine's. Stress is left to the caller: only the nucleus carries
/// it — a stressed consonant made the transcription print ˈ before every sound ("ˈsˈiˈn").
fn to_engine_seg(v: &ViSegment) -> Segment {
    Segment {
        ipa: v.ipa.to_string(),
        dur: v.dur.map(|d| d as f64),
        aspirated: v.aspirated,
        vot: v.vot.map(|t| t as f64),
        ..Default::default()
    }
}

fn is_vi_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
        || (c.is_alphabetic()
            && matches!(
            c,
            '\u{00C0}'..='\u{00FF}'
                | '\u{0102}'..='\u{0103}'
                | '\u{0110}'..='\u{0111}'
                | '\u{0128}'..='\u{0129}'
                | '\u{0168}'..='\u{0169}'
                | '\u{01A0}'..='\u{01A1}'
                | '\u{01AF}'..='\u{01B0}'
                | '\u{1EA0}'..='\u{1EF9}'
            ))
}

/// The base vowels a tone-free (cleaned) Vietnamese rhyme can start with; any other Vietnamese
/// letter is a consonant. Used to tell "gi" + vowel (a digraph onset) from "gi" + consonant.
fn is_vi_vowel(c: char) -> bool {
    matches!(c, 'a' | 'ă' | 'â' | 'e' | 'ê' | 'i' | 'o' | 'ô' | 'ơ' | 'u' | 'ư' | 'y')
}

fn is_vi_combining_mark(c: char) -> bool {
    is_combining_mark(c)
}

/// Front-end tiếng Việt cho chế độ hát (Sing / lyrics router).
pub struct Vietnamese;

impl FrontEnd for Vietnamese {
    fn starts(&self, c: char) -> bool {
        is_vi_letter(c)
    }

    fn continues(&self, c: char) -> bool {
        is_vi_letter(c)
            || is_vi_combining_mark(c)
            || c == '-'
            || c == '\''
            || c.is_ascii_digit()
            || is_pinyin_only(c)
    }

    fn claims(&self, word: &str) -> bool {
        // A word carrying a pinyin-only tone mark that is not a Vietnamese letter (ǎ ǐ ǒ ǔ ǖ ǚ ǘ
        // ǜ, ā ē ī ō ū and their capitals) is pinyin's, not Vietnamese's. Vietnamese tone marks
        // (à è ì ò ù and their capitals) ARE Vietnamese letters, so "chào"/"mà" stay claimed here:
        // they are valid pinyin too, and the selected language wins.
        // Known limit: words carrying only the sắc/huyền marks (á é í ó ú / à è ì ò ù) are
        // Vietnamese letters, so Vietnamese still claims them under VI — "dìdi", "xuéxiào",
        // "shàngkè" read as Vietnamese (one syllable each), not two Mandarin syllables. Telling
        // them apart needs a dictionary the router lacks; accepted trade-off (MF-4).
        !word.chars().any(|c| c.is_ascii_digit() || (is_pinyin_only(c) && !is_vi_letter(c)))
    }

    /// Speak filters digits after Vietnamese words ("hệ2"); this front end retries without them
    /// ("hệ2" sings "hệ"), as Spanish does. `claims` keeps declining digit words, so numbered
    /// pinyin ("ni3") is still routed to Pinyin — the retry only fires when no front end claimed
    /// the token at all.
    fn digit_suffix_recovery(&self) -> bool {
        true
    }

    fn word(&self, tok: &str) -> Vec<Syllable> {
        let mut out = Vec::new();
        let parts: Vec<&str> = tok
            .split('-')
            .filter(|p| p.chars().any(is_vi_letter))
            .collect();
        let last = parts.len().saturating_sub(1);

        for (i, part) in parts.into_iter().enumerate() {
            // Từ không đọc được (vần không ánh xạ được nguyên âm) bị skip — cùng một parser với
            // Speak nên hai đường không lệch nhau về từ nào đọc được.
            let s = match word_to_syllable(part, Dialect::Bac, i == last, false) {
                Some(s) => s,
                None => continue,
            };
            // only the nucleus carries the stress (see to_engine_seg)
            let mut nucleus = to_engine_seg(&s.nucleus);
            nucleus.stress = Some(1);
            out.push(Syllable {
                text: s.text,
                onset: s.onset.iter().map(to_engine_seg).collect(),
                nucleus,
                coda: s.coda.iter().map(to_engine_seg).collect(),
                word_end: s.word_end,
                phrase_end: s.phrase_end,
                nasal_lead: s.nasal_lead.map(f64::from),
                ..Default::default()
            });
        }
        out
    }
}

/// Chuyển 1 từ tiếng Việt -> danh sách Segment (cho Wasm / CLI).
pub fn word(typed: &str) -> Vec<Segment> {
    let normalized = compose_vietnamese(typed);
    let clean: String = normalized.chars().filter(|c| is_vi_letter(*c)).collect();
    if clean.is_empty() {
        return Vec::new();
    }

    // Từ không đọc được -> không segment nào (giống Speak skip), không đoán "a".
    let s = match word_to_syllable(&clean, Dialect::Bac, true, false) {
        Some(s) => s,
        None => return Vec::new(),
    };
    let mut segs: Vec<Segment> = Vec::new();
    for seg in &s.onset {
        segs.push(to_engine_seg(seg));
    }
    let nucleus = segs.len();
    segs.push(to_engine_seg(&s.nucleus));
    // only the nucleus carries the stress (see to_engine_seg)
    segs[nucleus].stress = Some(1);
    segs[nucleus].pitch = Some(tone_pitch_points(s.tone));
    for seg in &s.coda {
        segs.push(to_engine_seg(seg));
    }
    if let Some(last) = segs.last_mut() {
        last.word_end = Some(true);
    }
    segs
}

// ==========================================
// ĐỌC SỐ (MF-2) — chuẩn đã chốt: 0–1.000.000 lời đủ (trăm/nghìn/triệu); > 1.000.000 từng chữ
// số; số âm = "âm" + số. 10 = "mười"; 1 hàng đơn vị sau mươi: "một" (nhóm 10–19) / "mốt" (nhóm ≥20);
// 5 sau "mươi" = "lăm", 5 sau "linh" = "năm"; hàng chục = 0 (có hàng trăm trở lên) = "linh".
// ==========================================

const VI_ONES: [&str; 10] = ["không", "một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám", "chín"];
const VI_TENS: [&str; 10] = ["", "mười", "hai mươi", "ba mươi", "bốn mươi", "năm mươi", "sáu mươi", "bảy mươi", "tám mươi", "chín mươi"];

/// Đơn vị sau "mươi": o=1 → "một" (nhóm 10–19) hay "mốt" (nhóm ≥20); o=5 → "lăm"; còn lại VI_ONES[o].
fn vi_unit_after_muoi(o: u64, tens_is_one: bool) -> &'static str {
    if o == 1 {
        return if tens_is_one { "một" } else { "mốt" };
    }
    if o == 5 {
        return "lăm";
    }
    VI_ONES[o as usize]
}

/// Số < 1000 thành lời (chưa có bậc nghìn/triệu).
fn vi_below_thousand(n: u64) -> String {
    if n == 0 {
        return String::new();
    }
    if n < 10 {
        return VI_ONES[n as usize].to_string();
    }
    if n < 100 {
        let t = (n / 10) as usize;
        let o = (n % 10) as usize;
        if t == 1 {
            // 10–19: "mười" + đơn vị (11 = mười một, 15 = mười lăm)
            if o == 0 {
                return "mười".to_string();
            }
            return format!("mười {}", vi_unit_after_muoi(o as u64, true));
        }
        // 20–99: X mươi + đơn vị (21 = hai mươi mốt, 25 = hai mươi lăm)
        if o == 0 {
            return VI_TENS[t].to_string();
        }
        return format!("{} {}", VI_TENS[t], vi_unit_after_muoi(o as u64, false));
    }
    // 100–999: X trăm + phần dư; hàng chục = 0 → "linh" (101 = một trăm linh một, 105 = một trăm linh năm)
    let h = (n / 100) as usize;
    let rem = n % 100;
    let mut out = format!("{} trăm", VI_ONES[h]);
    if rem > 0 {
        if rem < 10 {
            out.push_str(&format!(" linh {}", VI_ONES[rem as usize]));
        } else {
            out.push(' ');
            out.push_str(&vi_below_thousand(rem));
        }
    }
    out
}

/// Số thành lời tiếng Việt theo chuẩn: chia nhóm 3 chữ số từ phải, mỗi nhóm đọc đủ
/// (`vi_below_thousand`) rồi gắn đơn vị bậc của nó; nhóm = 0 bỏ qua. Nhóm không đầu có
/// hàng trăm = 0 đọc "không trăm …" (1.050.000 → "một triệu không trăm năm mươi nghìn";
/// 2.000.000.005 → "hai tỷ không trăm linh năm"). Mọi u64 đọc đủ lời, không còn
/// đọc từng chữ số.
fn number_words(n: u64) -> String {
    if n == 0 {
        return "không".to_string();
    }
    // Bậc của nhóm, đủ cho u64 (nhóm thứ 6 là 10^18): "", nghìn, triệu, tỷ, rồi tổ hợp.
    const UNITS: [&str; 7] = ["", " nghìn", " triệu", " tỷ", " nghìn tỷ", " triệu tỷ", " tỷ tỷ"];
    let mut groups = [0u64; 7];
    let mut count = 0;
    let mut rest = n;
    while rest > 0 {
        groups[count] = rest % 1000;
        rest /= 1000;
        count += 1;
    }
    let mut out = String::new();
    for i in (0..count).rev() {
        let g = groups[i];
        if g == 0 {
            continue;
        }
        // Nhóm đầu đọc bình thường; nhóm sau cách một khoảng trắng, và hàng trăm = 0
        // đọc "không trăm …" (nhóm đầu không bao giờ = 0 vì n > 0).
        let leading = out.is_empty();
        if !leading {
            out.push(' ');
        }
        if !leading && g < 100 {
            out.push_str("không trăm");
            if g < 10 {
                out.push_str(&format!(" linh {}", VI_ONES[g as usize]));
            } else {
                out.push(' ');
                out.push_str(&vi_below_thousand(g));
            }
        } else {
            out.push_str(&vi_below_thousand(g));
        }
        out.push_str(UNITS[i]);
    }
    out
}

fn digit_words(digits: &str) -> String {
    digits
        .chars()
        .filter_map(|c| c.to_digit(10).map(|d| VI_ONES[d as usize]))
        .collect::<Vec<_>>()
        .join(" ")
}

fn ascii_digit(c: char) -> Option<char> {
    if c.is_ascii_digit() {
        Some(c)
    } else {
        char::from_u32(u32::from(c).checked_sub(0xFF10)? + u32::from(b'0'))
            .filter(char::is_ascii_digit)
    }
}

fn horizontal_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}')
}

fn number_words_from_digits(digits: &str) -> String {
    match digits.parse::<u64>() {
        Ok(n) if digits.len() == 1 || !digits.starts_with('0') => number_words(n),
        _ => digit_words(digits),
    }
}

/// Đổi các cụm chữ số trong văn bản thành lời tiếng Việt (tiền lệ Finnish/Turkish/English
/// `expand_numbers`). Dấu chấm nhóm hàng nghìn; dấu phẩy hoặc dấu chấm thập phân đọc "phẩy";
/// giờ `HH:MM` đọc "giờ". Dấu trừ U+2212 có thể đứng cách số bởi khoảng trắng; dấu gạch ngang
/// ASCII (-) phải sát số, nên "Hà Nội - 1000" không đọc "âm".
fn expand_numbers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let sign_digits = if matches!(c, '-' | '\u{2212}')
            && (i == 0 || !(chars[i - 1].is_alphabetic() || ascii_digit(chars[i - 1]).is_some()))
        {
            let mut j = i + 1;
            if c == '\u{2212}' {
                while j < chars.len() && horizontal_space(chars[j]) {
                    j += 1;
                }
            }
            chars.get(j).is_some_and(|&n| ascii_digit(n).is_some()).then_some(j)
        } else {
            None
        };
        if sign_digits.is_some() || ascii_digit(c).is_some() {
            let negative = sign_digits.is_some();
            if let Some(start) = sign_digits {
                i = start;
            }
            let mut digits = String::new();
            while i < chars.len() {
                let Some(digit) = ascii_digit(chars[i]) else { break };
                digits.push(digit);
                i += 1;
            }
            if negative {
                out.push_str(" âm");
            }

            // In Vietnamese notation, a dot followed by a three-digit group separates
            // thousands (`1.234`); other dot groups are decimals.
            while i + 3 < chars.len() && chars[i] == '.' && !digits.starts_with('0') {
                let group: Option<String> = chars[i + 1..i + 4]
                    .iter()
                    .map(|&c| ascii_digit(c))
                    .collect();
                if let Some(group) = group
                    && chars.get(i + 4).is_none_or(|&c| ascii_digit(c).is_none())
                {
                    digits.push_str(&group);
                    i += 4;
                } else {
                    break;
                }
            }

            out.push(' ');
            out.push_str(&number_words_from_digits(&digits));

            // Clock time: `12:30` → "mười hai giờ ba mươi".
            if i + 2 < chars.len()
                && chars[i] == ':'
                && digits.len() <= 2
                && chars[i + 1..i + 3].iter().all(|&c| ascii_digit(c).is_some())
                && chars.get(i + 3).is_none_or(|&c| ascii_digit(c).is_none())
            {
                let minutes: String = chars[i + 1..i + 3]
                    .iter()
                    .map(|&c| ascii_digit(c).unwrap())
                    .collect();
                if minutes.parse::<u8>().is_ok_and(|m| m < 60) {
                    out.push_str(" giờ ");
                    if minutes.starts_with('0') {
                        out.push_str(&digit_words(&minutes));
                    } else {
                        out.push_str(&number_words_from_digits(&minutes));
                    }
                    i += 3;
                }
            } else if i + 1 < chars.len()
                && matches!(chars[i], ',' | '.')
                && ascii_digit(chars[i + 1]).is_some()
            {
                i += 1;
                let mut fraction = String::new();
                while i < chars.len() {
                    let Some(digit) = ascii_digit(chars[i]) else { break };
                    fraction.push(digit);
                    i += 1;
                }
                out.push_str(" phẩy ");
                out.push_str(&digit_words(&fraction));
            }
            out.push(' ');
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// Chuyển 1 đoạn văn tiếng Việt -> (segments, words) cho Speak.
///
/// MF-2: ranh giới từ là dấu câu (ASCII + full-width), số và khoảng trắng — KHÔNG lọc bỏ rồi gộp
/// từ như trước (`chào。bạn` từng bị lọc mất `。` thành một từ `chàobạn`). '-' và '\'' ở lại trong
/// từ (tiền lệ Finnish `words_in`), rồi từ có '-' được tách từng phần (như Finnish `said`), nên
/// `xin-chào` ra 2 âm tiết khớp Sing.
pub fn speak_words(text: &str) -> (Vec<Segment>, Vec<String>) {
    speak_words_with_fallback(text, |_| (Vec::new(), Vec::new()))
}

pub(crate) fn speak_words_with_fallback<F>(
    text: &str,
    mut fallback: F,
) -> (Vec<Segment>, Vec<String>)
where
    F: FnMut(&str) -> (Vec<Segment>, Vec<String>),
{
    // MF-2: đổi các cụm chữ số thành lời tiếng Việt trước khi tách từ (123 → "một trăm hai mươi ba").
    let expanded = expand_numbers(text);
    let mut all_segs = Vec::new();
    let mut words = Vec::new();

    for raw in expanded.split(|c: char| !(is_vi_letter(c) || is_vi_combining_mark(c) || c == '-' || c == '\'')) {
        let token: String = raw.trim_matches(|c| c == '-' || c == '\'').to_string();
        if !token.chars().any(is_vi_letter) {
            continue;
        }
        for part in token.split('-').filter(|p| p.chars().any(is_vi_letter)) {
            let display = part.to_string();
            let normalized = compose_vietnamese(&display);
            let clean: String = normalized.chars().filter(|c| is_vi_letter(*c)).collect();
            if clean.is_empty() {
                continue;
            }
            // MF-2: từ không đọc được (vần không ánh xạ được nguyên âm) → `word()` trả rỗng
            // (clean đã khác rỗng nên rỗng ⟺ không đọc được) → skip, không đoán "a". Cùng một
            // parser `word_to_syllable` với Sing nên hai đường không lệch nhau.
            let segs = word(&clean);
            if !segs.is_empty() {
                all_segs.extend(segs);
                words.push(display);
            } else {
                let (mut fallback_segments, mut fallback_words) = fallback(&display);
                // The fallback reads the word as another language's, which may split it and end a
                // word end per piece ("résumé" → English "r sum"); the written word is one, so
                // only its last segment keeps the word end.
                for seg in fallback_segments.iter_mut().rev().skip(1) {
                    seg.word_end = None;
                }
                all_segs.append(&mut fallback_segments);
                words.append(&mut fallback_words);
            }
        }
    }

    (all_segs, words)
}

/// Tách văn bản tiếng Việt thành các Phrase cho Speak.
pub fn to_phrases(text: &str) -> Vec<Phrase> {
    to_phrases_with_fallback(text, |_| (Vec::new(), Vec::new()))
}

pub(crate) fn to_phrases_with_fallback<F>(text: &str, mut fallback: F) -> Vec<Phrase>
where
    F: FnMut(&str) -> (Vec<Segment>, Vec<String>),
{
    let mut phrases = Vec::new();
    let mut buf = String::new();
    let expanded = expand_numbers(text);

    let flush = |chunk: &str, punct: Option<char>, phrases: &mut Vec<Phrase>, fallback: &mut F| {
        let (segments, words) = speak_words_with_fallback(chunk, |word| fallback(word));
        if segments.is_empty() {
            return;
        }
        let (intonation, pause) = match punct {
            Some('?') | Some('？') => (Intonation::Question, 0.30),
            Some(',') | Some(';') | Some(':') | Some('，') | Some('；') | Some('：') | Some('、') | Some('\u{FF64}') => (Intonation::Flat, 0.18),
            Some('.') | Some('!') | Some('。') | Some('！') | Some('\u{FF61}') => (Intonation::Statement, 0.30),
            _ => (Intonation::Statement, 0.0),
        };
        phrases.push(Phrase {
            segments,
            intonation,
            pause,
            words,
        });
    };

    for ch in expanded.chars() {
        // MF-2: dấu câu ASCII + full-width (，。！？；：、、 và nửa chiều ､ ｡) đều là ranh giới phrase.
        if matches!(ch, '.' | '!' | '?' | ',' | ';' | ':' | '\n' | '。' | '！' | '？' | '，' | '；' | '：' | '、' | '\u{FF64}' | '\u{FF61}') {
            flush(&buf, Some(ch), &mut phrases, &mut fallback);
            buf.clear();
        } else {
            buf.push(ch);
        }
    }
    flush(&buf, None, &mut phrases, &mut fallback);

    phrases
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Một từ hợp lệ phải đọc được; nếu `word_to_syllable` trả `None` thì đây là lỗi test
    /// (fail với message rõ). Các test dưới chỉ dùng từ đọc được.
    fn must_parse(word: &str) -> ViSyllable {
        word_to_syllable(word, Dialect::Bac, true, false).expect("từ hợp lệ phải đọc được")
    }

    #[test]
    fn test_viet_syllable() {
        let s = must_parse("Việt");
        assert_eq!(s.tone, Tone::Nang);
        assert_eq!(s.onset[0].ipa, "v");
        assert_eq!(s.nucleus.ipa, "iə");
        assert_eq!(s.coda[0].ipa, "t");
    }

    #[test]
    fn test_th_aspirated() {
        let s = must_parse("thành");
        assert_eq!(s.onset[0].ipa, "t");
        assert_eq!(s.onset[0].aspirated, Some(true));
        assert_eq!(s.coda[0].ipa, "ɲ");
        assert!(s.nasal_lead.is_some());
    }

    #[test]
    fn test_standalone_b() {
        let s = must_parse("B");
        assert_eq!(s.onset[0].ipa, "b");
        assert_eq!(s.nucleus.ipa, "e");
    }

    #[test]
    fn test_hoa_glide() {
        let s = must_parse("hoa");
        assert_eq!(s.onset[0].ipa, "h");
        assert_eq!(s.onset[1].ipa, "w");
        assert_eq!(s.nucleus.ipa, "a");
    }

    #[test]
    fn decomposed_and_uppercase_vietnamese_are_normalized() {
        let (clean, tone) = extract_tone_and_clean("VIE\u{0323}\u{0302}T");
        assert_eq!(clean, "viêt");
        assert_eq!(tone, Tone::Nang);
        let syllable = Vietnamese.word("VIE\u{0323}\u{0302}T");
        assert_eq!(syllable[0].nucleus.ipa, "iə");
        assert_eq!(syllable[0].text, "VIE\u{0323}\u{0302}T");
    }

    #[test]
    fn deprecated_grave_and_acute_marks_keep_their_tone() {
        for (input, clean, expected) in [
            ("a\u{0340}", "a", Tone::Huyen),
            ("A\u{0341}", "a", Tone::Sac),
            ("e\u{0302}\u{0340}", "ê", Tone::Huyen),
        ] {
            let (got_clean, got_tone) = extract_tone_and_clean(input);
            assert_eq!(got_clean, clean, "{input:?}");
            assert_eq!(got_tone, expected, "{input:?}");
        }
    }

    /// MF-1 repro: partial Unicode composition. A precomposed quality vowel (Ê Ô Ơ Ư Ă Â)
    /// followed by a separate tone mark (e.g. "Ê" + U+0323) must compose into the single
    /// precomposed character the tone parser matches. Before the fix the tone mark was
    /// orphaned: the tone was lost (Ngang) and a stray combining mark leaked into `clean`.
    #[test]
    fn partial_composition_composes_quality_vowel_with_tone_mark() {
        // The reviewer's exact cases. `compose_vietnamese` gives the NFC form (tone kept);
        // `extract_tone_and_clean` pulls the tone out, so `clean` keeps only the quality vowel.
        assert_eq!(compose_vietnamese("VI\u{00CA}\u{0323}T"), "vi\u{1EC7}t"); // việt (ệ U+1EC7)
        assert_eq!(
            extract_tone_and_clean("VI\u{00CA}\u{0323}T"),
            ("vi\u{00EA}t".to_string(), Tone::Nang) // viêt (ê U+00EA), tone Nang
        );
        assert_eq!(
            extract_tone_and_clean("\u{0110}\u{01A0}\u{0309}"),
            ("\u{0111}\u{01A1}".to_string(), Tone::Hoi) // đơ (đ ơ), tone Hoi
        );
        assert_eq!(
            extract_tone_and_clean("V\u{00E2}\u{0303}n"),
            ("v\u{00E2}n".to_string(), Tone::Nga) // vân (â), tone Nga
        );

        // All 30 quality-vowel × tone-mark combinations: `clean` keeps the quality vowel,
        // the tone is extracted, and no combining mark leaks into `clean`.
        let quality = ['\u{00EA}', '\u{00F4}', '\u{01A1}', '\u{01B0}', '\u{0103}', '\u{00E2}'];
        let tones = [
            ('\u{0300}', Tone::Huyen),
            ('\u{0301}', Tone::Sac),
            ('\u{0309}', Tone::Hoi),
            ('\u{0303}', Tone::Nga),
            ('\u{0323}', Tone::Nang),
        ];
        for &q in &quality {
            for &(mark, tone) in &tones {
                let input = format!("{q}{mark}");
                let (clean, got) = extract_tone_and_clean(&input);
                assert_eq!(clean, q.to_string(), "{q:?} + {mark:?} leaked a stray mark: {clean:?}");
                assert_eq!(got, tone, "{q:?} + {mark:?} lost its tone");
            }
        }

    }

    #[test]
    fn reverse_partial_composition_composes_tone_vowel_with_quality_mark() {
        assert_eq!(compose_vietnamese("VI\u{1EB8}\u{0302}T"), "vi\u{1EC7}t");
        assert_eq!(
            extract_tone_and_clean("VI\u{1EB8}\u{0302}T"),
            ("vi\u{00EA}t".to_string(), Tone::Nang)
        );

        assert_eq!(compose_vietnamese("b\u{00E9}\u{0302}p"), "b\u{1EBF}p");
        let (speak, words) = speak_words("b\u{00E9}\u{0302}p");
        let sing = super::word("b\u{00E9}\u{0302}p");
        let speak_ipa: Vec<&str> = speak.iter().map(|segment| segment.ipa.as_str()).collect();
        let sing_ipa: Vec<&str> = sing.iter().map(|segment| segment.ipa.as_str()).collect();
        assert!(!speak.is_empty(), "Speak must parse bé + circumflex + p");
        assert_eq!(speak_ipa, sing_ipa, "Speak and Sing must normalize the same spelling");
        assert_eq!(words, vec!["b\u{00E9}\u{0302}p"]);
    }

    #[test]
    fn tones_and_rising_nuclei_reach_the_engine() {
        let tieng = must_parse("tiếng");
        assert_eq!(tieng.onset[0].ipa, "t");
        assert_eq!(tieng.nucleus.ipa, "iə");
        assert_eq!(tieng.coda[0].ipa, "ŋ");
        assert_eq!(
            super::super::planner::onglide_for_lang("iə", super::super::syllables::Lang::Vi),
            Some("i")
        );
        assert_eq!(
            super::super::planner::held_vowel_for_lang("iə", super::super::syllables::Lang::Vi),
            "ə"
        );
        assert_eq!(
            super::super::durations::inherent_ms_lang("iə", super::super::syllables::Lang::Vi),
            Some((230.0, 120.0))
        );

        let huong = must_parse("hương");
        assert_eq!(huong.nucleus.ipa, "ɯə");

        let (segments, words) = speak_words("Ma mà má mả mã mạ");
        assert_eq!(words, ["Ma", "mà", "má", "mả", "mã", "mạ"]);
        let contours: Vec<_> = segments
            .iter()
            .filter_map(|segment| segment.pitch.as_ref())
            .collect();
        assert_eq!(contours.len(), 6);
        for (i, contour) in contours.iter().enumerate() {
            assert!(contours[i + 1..].iter().all(|other| *other != *contour));
        }
    }

    /// MF-2 repro: Speak phải giữ dấu câu (ASCII + full-width) và '-' là ranh giới từ, không lọc
    /// bỏ rồi gộp từ. "chào。bạn" (chấm full-width) → 2 từ; "xin-chào" → 2 từ (khớp Sing 2 syllable).
    #[test]
    fn speak_keeps_punct_and_hyphen_boundaries() {
        let (_, words) = speak_words("chào。bạn");
        assert_eq!(words, vec!["chào".to_string(), "bạn".to_string()], "Speak phải tách 'chào。bạn' thành 2 từ");

        let (_, words2) = speak_words("xin-chào");
        assert_eq!(words2, vec!["xin".to_string(), "chào".to_string()], "Speak phải tách 'xin-chào' thành 2 từ");
    }

    /// MF-2: ranh giới full-width `，`/`。` và `-` cho Speak; từ Việt hợp lệ (có tone) không
    /// bị ảnh hưởng (không rớt ký tự, không đổi cách đọc).
    #[test]
    fn speak_fullwidth_boundaries_and_valid_words_unaffected() {
        // dấu phẩy full-width là ranh giới từ
        let (_, w) = speak_words("chào，bạn");
        assert_eq!(w, vec!["chào".to_string(), "bạn".to_string()]);

        // dấu chấm full-width nhiều lần + dấu cuối cùng (không tạo từ rỗng)
        let (_, w2) = speak_words("tôi。kể。chuyện。");
        assert_eq!(w2, vec!["tôi".to_string(), "kể".to_string(), "chuyện".to_string()]);

        // từ Việt hợp lệ có tone, tách bằng khoảng trắng — giữ nguyên, không rớt ký tự
        let (_, w3) = speak_words("xin chào các bạn");
        assert_eq!(w3, vec!["xin".to_string(), "chào".to_string(), "các".to_string(), "bạn".to_string()]);
    }

    /// MF-2: từ không parse được (tiếng Anh dưới chip VI) không được đoán mò thành "a".
    /// "hello world" → skip hoàn toàn (không segment, không từ), thay vì ra "h a w | a".
    #[test]
    fn unknown_word_gets_no_a_guess() {
        let (segments, words) = speak_words("hello world");
        assert!(words.is_empty(), "từ không parse được phải bị skip, không đoán 'a': {:?}", words);
        assert!(segments.is_empty(), "không được sinh segment đoán mò cho từ không parse được");
    }

    /// MF-4 repro (issue 9): the fallback reads a word the Vietnamese parser can't as another
    /// language's, which may split the word and end a word end per piece ("résumé" → English
    /// "r sum", two word ends). The written word is one, so only the fallback's last piece keeps
    /// the word end — otherwise the word highlight runs one word behind.
    #[test]
    fn a_fallback_word_ends_once() {
        // The fallback returns two pieces, each ending a word end (as English splits "résumé").
        let fallback = |word: &str| {
            let segs = vec![
                Segment { ipa: "ɹ".into(), word_end: Some(true), ..Default::default() },
                Segment { ipa: "sʌm".into(), word_end: Some(true), ..Default::default() },
            ];
            (segs, vec![word.to_string()])
        };
        let (segments, words) = speak_words_with_fallback("résumé bạn", fallback);
        // Two written words: "résumé" (fallback) and "bạn" (Vietnamese).
        assert_eq!(words, vec!["résumé".to_string(), "bạn".to_string()]);
        // Two word ends, not three: the fallback's first piece no longer ends a word.
        assert_eq!(
            segments.iter().filter(|s| s.word_end == Some(true)).count(),
            2,
            "two written words must carry two word ends: {:?}",
            segments.iter().map(|s| s.word_end).collect::<Vec<_>>()
        );
    }

    /// MF-4 polish (small A): stress belongs to the nucleus, not to every segment. The
    /// transcription printed ˈ before every sound ("ˈsˈiˈn") because to_engine_seg stressed the
    /// onset and coda too.
    #[test]
    fn only_the_nucleus_carries_stress() {
        // Speak: the flat segment list the transcription reads.
        let segs = word("sin");
        let stresses: Vec<Option<u8>> = segs.iter().map(|s| s.stress).collect();
        assert_eq!(stresses, vec![None, Some(1), None], "s (onset), i (nucleus), n (coda)");

        // Sing: the syllable's onset, nucleus and coda.
        let s = Vietnamese.word("sin").into_iter().next().expect("sin reads");
        assert!(s.onset.iter().all(|x| x.stress.is_none()), "onset unstressed");
        assert_eq!(s.nucleus.stress, Some(1), "nucleus stressed");
        assert!(s.coda.iter().all(|x| x.stress.is_none()), "coda unstressed");
    }

    /// MF-2: Sing và Speak cho cùng số âm tiết khi cùng một từ. "xin-chào" → Sing 2 syllable,
    /// Speak 2 từ (mỗi từ 1 âm tiết). Trước đây Speak gộp thành 1 từ "xinchào" (1 âm tiết)
    /// trong khi Sing đã cho 2 — hai đường lệch nhau.
    #[test]
    fn sing_and_speak_agree_on_same_word() {
        use super::super::mandarin::MandarinLexicon;
        use super::super::syllables::{lyrics_in, Lang};

        let zh = MandarinLexicon::new();
        let g2p = |_: &str, _: bool| Vec::<Segment>::new();

        // Sing: "xin-chào" → 2 syllable (FrontEnd Vietnamese tách '-' mỗi phần một âm tiết).
        let sing = lyrics_in("xin-chào", &g2p, &zh, Lang::Vi);
        assert_eq!(sing.len(), 2, "Sing phải cho 2 syllable cho 'xin-chào', got {}", sing.len());

        // Speak: "xin-chào" → 2 từ "xin", "chào" (mỗi từ 1 âm tiết) — khớp Sing.
        let (_, words) = speak_words("xin-chào");
        assert_eq!(words, vec!["xin".to_string(), "chào".to_string()], "Speak phải cho 2 từ 'xin', 'chào' khớp Sing");
    }

    /// MF-2: đọc số theo chuẩn user chốt. Mọi u64 đọc đủ lời theo nhóm 3 chữ số (nghìn/triệu/tỷ);
    /// số âm "âm" + số (qua expand_numbers).
    #[test]
    fn number_words_matches_standard() {
        // 0–999: lời đủ
        assert_eq!(number_words(0), "không");
        assert_eq!(number_words(10), "mười");
        assert_eq!(number_words(11), "mười một");
        assert_eq!(number_words(15), "mười lăm");
        assert_eq!(number_words(21), "hai mươi mốt");
        assert_eq!(number_words(25), "hai mươi lăm");
        assert_eq!(number_words(101), "một trăm linh một");
        assert_eq!(number_words(105), "một trăm linh năm");
        assert_eq!(number_words(1000), "một nghìn");
        // phần dư < 100 dưới bậc nghìn: hàng trăm = 0 → "không trăm" (+ "linh" nếu hàng chục = 0)
        assert_eq!(number_words(1001), "một nghìn không trăm linh một");
        assert_eq!(number_words(1010), "một nghìn không trăm mười");
        assert_eq!(number_words(2065), "hai nghìn không trăm sáu mươi lăm");
        assert_eq!(number_words(1105), "một nghìn một trăm linh năm");
        assert_eq!(number_words(10105), "mười nghìn một trăm linh năm");
        assert_eq!(number_words(100105), "một trăm nghìn một trăm linh năm");
        // triệu: nhóm đầu đọc bình thường, nhóm không đầu hàng trăm = 0 → "không trăm …"
        assert_eq!(number_words(1000000), "một triệu");
        assert_eq!(number_words(1500000), "một triệu năm trăm nghìn");
        assert_eq!(number_words(1050000), "một triệu không trăm năm mươi nghìn");
        assert_eq!(number_words(1503900), "một triệu năm trăm linh ba nghìn chín trăm");
        // tỷ và bậc cao hơn
        assert_eq!(number_words(1000000000), "một tỷ");
        assert_eq!(number_words(1500000000), "một tỷ năm trăm triệu");
        assert_eq!(number_words(2050000000), "hai tỷ không trăm năm mươi triệu");
        assert_eq!(number_words(2000000005), "hai tỷ không trăm linh năm");
        // số âm: expand_numbers thêm "âm" trước số
        assert_eq!(expand_numbers("-10").trim(), "âm mười");
    }

    /// MF-2: số không bị drop im lặng — "123" đọc thành lời "một trăm hai mươi ba".
    #[test]
    fn digits_are_not_dropped() {
        let (_, words) = speak_words("tôi có 123 con mèo");
        assert_eq!(
            words,
            vec!["tôi", "có", "một", "trăm", "hai", "mươi", "ba", "con", "mèo"],
            "'123' phải đọc thành lời 'một trăm hai mươi ba', không drop"
        );
    }

    #[test]
    fn fullwidth_digits_are_read_as_numbers() {
        assert_eq!(
            speak_words("１２３").1,
            vec!["một", "trăm", "hai", "mươi", "ba"]
        );
    }

    #[test]
    fn integers_beyond_u64_are_read_digit_by_digit() {
        assert_eq!(
            speak_words("18446744073709551616").1,
            vec![
                "một", "tám", "bốn", "bốn", "sáu", "bảy", "bốn", "bốn", "không", "bảy", "ba",
                "bảy", "không", "chín", "năm", "năm", "một", "sáu", "một", "sáu",
            ]
        );
    }

    #[test]
    fn decimal_comma_preserves_fractional_zeroes() {
        assert_eq!(
            speak_words("3,05").1,
            vec!["ba", "phẩy", "không", "năm"]
        );
    }

    #[test]
    fn phrases_expand_numbers_before_splitting_punctuation() {
        let phrases = to_phrases("3,05");
        assert_eq!(phrases.len(), 1);
        assert_eq!(phrases[0].words, ["ba", "phẩy", "không", "năm"]);

        let phrases = to_phrases("1.234");
        assert_eq!(phrases.len(), 1);
        assert_eq!(
            phrases[0].words,
            ["một", "nghìn", "hai", "trăm", "ba", "mươi", "bốn"]
        );

        let phrases = to_phrases("12:30");
        assert_eq!(phrases.len(), 1);
        assert_eq!(phrases[0].words, ["mười", "hai", "giờ", "ba", "mươi"]);

        assert_eq!(speak_words("− 3").1, ["âm", "ba"]);
    }

    /// Review 2: the dash in "Hà Nội - 1000 năm" and "2020 - 2024" parts words; it is not a
    /// minus. Only U+2212 stands apart from its digits.
    #[test]
    fn a_dash_between_words_is_not_a_minus() {
        for text in ["Hà Nội - 1000 năm", "2020 - 2024"] {
            assert!(!expand_numbers(text).contains("âm"), "{text}");
        }
        // a true minus still reads "âm": ASCII hugs the number, U+2212 may stand apart
        assert_eq!(expand_numbers("-10").trim(), "âm mười");
        assert_eq!(expand_numbers("− 3").trim(), "âm ba");
    }

    /// Review 3: a leading zero makes a digit string read one digit at a time, and its dot a
    /// decimal point, not a thousands separator.
    #[test]
    fn leading_zero_digits_are_read_one_by_one() {
        assert_eq!(
            speak_words("0912345678").1,
            vec!["không", "chín", "một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám"]
        );
        assert_eq!(speak_words("007").1, vec!["không", "không", "bảy"]);
        assert_eq!(speak_words("0.125").1, vec!["không", "phẩy", "một", "hai", "năm"]);
    }

    /// MF-5 repro: a raw `uə` segment under the English chip. On main the shared table had no
    /// `uə`, so English fell back to 80 ms inherent (78.9 ms planned); the PR's table entry gave
    /// every language 230/120 (226.6 ms). The rising nuclei belong to Vietnamese alone — no other
    /// front end emits them, so they must not leak into the shared table.
    #[test]
    fn rising_nuclei_stay_vietnamese_only() {
        use super::super::durations::{inherent_ms_lang, klatt_durations_lang, SegInfo};
        use super::super::syllables::Lang;

        for ipa in ["iə", "uə", "ɯə"] {
            assert_eq!(inherent_ms_lang(ipa, Lang::Vi), Some((230.0, 120.0)), "{ipa} missing for Vi");
            for lang in [Lang::En, Lang::Tr, Lang::Es, Lang::Fi] {
                assert!(inherent_ms_lang(ipa, lang).is_none(), "{ipa} leaked into the shared table for {lang:?}");
            }
        }

        // The reviewer's rendered case: raw `uə` under English keeps main's fallback duration.
        let segs = vec![Segment { ipa: "uə".into(), ..Default::default() }];
        let info = |_: &Segment| SegInfo { vowel: true, ..Default::default() };
        let en = klatt_durations_lang(&segs, info, Lang::En)[0];
        let vi = klatt_durations_lang(&segs, info, Lang::Vi)[0];
        assert!(en < 0.1, "raw `uə` under English must keep main's ~78.9 ms fallback, got {en:.4}");
        assert!(vi > 0.2, "Vietnamese `uə` keeps its ~226.6 ms rising nucleus, got {vi:.4}");
    }

    /// MF-3 repro: "gìn" sang "z a" — mất nguyên âm `i` và phụ âm cuối `n`. Digraph "gi" khớp
    /// tham lam và "ăn" mất chữ `i`, chừa lại "n" làm vần không nguyên âm → rơi vào fallback "a".
    /// Đúng ra "gìn" = /z/ + i + n: một "gi" bị theo bởi phụ âm phải giữ `i` làm nguyên âm vần.
    /// "gi" + nguyên âm ("gia", "giê") và "gi" đứng một mình ("gì") không đổi.
    #[test]
    fn gi_before_a_consonant_keeps_the_rhyme_vowel() {
        let gin = must_parse("gìn");
        assert_eq!(gin.onset[0].ipa, "z");
        assert_eq!(gin.nucleus.ipa, "i", "gìn lost its rhyme vowel i");
        assert_eq!(gin.coda.len(), 1, "gìn lost its coda n");
        assert_eq!(gin.coda[0].ipa, "n");

        // Regression: "gi" + vowel and "gi" alone keep their readings.
        let gia = must_parse("gia");
        assert_eq!(gia.onset[0].ipa, "z");
        assert_eq!(gia.nucleus.ipa, "a");
        let gi = must_parse("gì");
        assert_eq!(gi.onset[0].ipa, "z");
        assert_eq!(gi.nucleus.ipa, "i");
    }

    /// MF-3 repro: phụ âm tắc cuối tiếng Việt -c -ch -p -t có release ngắn, không bật hơi như stop
    /// không bật hơi của Mandarin và tense stop của tiếng Hàn (IPA ˭). Chúng đang map
    /// bằng `ViSegment::new` → `aspirated: None` → planner cho stop released kèm gesture bật hơi, nên
    /// "bác" và "bách" đều hát ra "k" bật hơi. Phải mang `aspirated: Some(false)` để engine giữ lại
    /// phần release (kiểm qua flag điều khiển gesture, không chỉ qua IPA — cả trước và sau đều là "k").
    #[test]
    fn final_stops_c_ch_p_t_are_unaspirated() {
        // (word, expected coda IPA) covering all four final stops: -c -ch -p -t.
        for (word, ipa) in [("bác", "k"), ("bách", "k"), ("cáp", "p"), ("bát", "t")] {
            let s = must_parse(word);
            let coda = s.coda.last().expect("a final stop");
            assert_eq!(coda.ipa, ipa, "{word}: wrong coda");
            assert_eq!(coda.aspirated, Some(false), "{word}: final stop must be unaspirated (˭)");
        }
    }

    /// MF-3: "-ch" âm cuối ra offglide /j/ + stop có release ngắn /k˭/ (bản ngữ xác nhận: "bách" =
    /// /b a j k˭/, khác "bác" = /b a k˭/ chỉ ở offglide /j/). "-c" chỉ /k˭/, không có /j/.
    #[test]
    fn ch_coda_has_j_offglide_before_unaspirated_k() {
        let bach = must_parse("bách");
        assert_eq!(bach.coda.len(), 2, "bách coda must be j + k, got {} segment(s)", bach.coda.len());
        assert_eq!(bach.coda[0].ipa, "j", "bách offglide must be j");
        assert_eq!(bach.coda[1].ipa, "k", "bách final stop must be k");
        assert_eq!(bach.coda[1].aspirated, Some(false), "bách final k must be unaspirated");

        let bac = must_parse("bác");
        assert_eq!(bac.coda.len(), 1, "bác coda must be just k, no j offglide");
        assert_eq!(bac.coda[0].ipa, "k");
        assert_eq!(bac.coda[0].aspirated, Some(false), "bác final k must be unaspirated");
    }

    /// MF-3 repro: vần "uya" (kiểu "khuya") rơi vào fallback "a" → /xwa/, mất nguyên âm
    /// Rising. Nay "uya" map thành "iə" cạnh "iê"/"yê"/"ia" → "khuya" = /xw iə/ (glide w +
    /// nucleus iə). Người bản ngữ — tác giả commit (caophuc) — xác nhận ~60–80% khớp giọng Bắc.
    #[test]
    fn uya_rhyme_keeps_its_rising_nucleus() {
        let khuya = must_parse("khuya");
        assert_eq!(
            khuya.nucleus.ipa,
            "iə",
            "khuya lost its uya rising nucleus (got {:?})",
            khuya.nucleus.ipa
        );
        // "kh" -> /x/, glide /w/ từ 'uy' nối vào onset: /xw iə/
        let onset: Vec<&str> = khuya.onset.iter().map(|s| s.ipa).collect();
        assert_eq!(onset, vec!["x", "w"], "khuya onset should be x + glide w");
        assert!(khuya.coda.is_empty(), "khuya has no coda");
    }

    #[test]
    fn the_vietnamese_front_end_does_not_claim_other_scripts() {
        assert!(!Vietnamese.starts('Ж'));
        assert!(!Vietnamese.starts('あ'));
        assert!(Vietnamese.starts('đ'));
        assert!(Vietnamese.continues('\u{0301}'));
        assert!(!is_vi_letter('×'));
    }

    /// MF repro: "gìn" — Speak trước đây skip vì cổng `vi_word_is_parseable` gọi `split_onset`
    /// trực tiếp (chưa có luật "gi" trước phụ âm) nên "gin" để vần "n" trông như không đọc được,
    /// trong khi Sing đọc /zin/. Nay luật "gi" sống trong `split_onset` và MỘT parser duy nhất
    /// (`word_to_syllable` trả Option) cho cả Speak lẫn Sing → Speak đọc "gìn" = /z i n/ như Sing.
    #[test]
    fn speak_reads_gin_like_sing() {
        let (segs, words) = speak_words("gìn-giữ");
        assert_eq!(
            words,
            vec!["gìn".to_string(), "giữ".to_string()],
            "Speak phải đọc cả 'gìn' lẫn 'giữ', không skip 'gìn'"
        );
        // "gìn" = /z/ + i + n: nguyên âm vần "i" và coda "n" không mất.
        let gin: Vec<&str> = segs.iter().take(3).map(|s| s.ipa.as_str()).collect();
        assert_eq!(gin, vec!["z", "i", "n"], "gìn phải ra /z i n/");

        // Sing đọc "gìn" cùng một cách: 1 âm tiết /z i n/ — hai đường không lệch.
        use super::super::mandarin::MandarinLexicon;
        use super::super::syllables::{lyrics_in, Lang};
        let g2p = |_: &str, _: bool| Vec::<Segment>::new();
        let zh = MandarinLexicon::new();
        let sing = lyrics_in("gìn", &g2p, &zh, Lang::Vi);
        assert_eq!(sing.len(), 1, "Sing phải có 1 âm tiết cho 'gìn'");
        assert_eq!(sing[0].nucleus.ipa, "i", "Sing 'gìn' mất nguyên âm i");
        assert_eq!(sing[0].coda.len(), 1, "Sing 'gìn' mất coda n");
    }

    /// MF repro: Speak không đoán mò từ không đọc được. "nh" (digraph đứng một mình, không đánh
    /// vần được) và "ae" (cặp chữ không phải vần Việt) trước đây lọt qua cổng và ra /ɲa/ và /a/;
    /// nay `word_to_syllable` trả None → skip, không segment đoán mò.
    #[test]
    fn speak_skips_unreadable_words() {
        let (segs, words) = speak_words("nh");
        assert!(words.is_empty(), "nh không được đoán /ɲa/: {:?}", words);
        assert!(segs.is_empty(), "nh không được sinh segment đoán mò");

        let (segs2, words2) = speak_words("ae");
        assert!(words2.is_empty(), "ae không được đoán /a/: {:?}", words2);
        assert!(segs2.is_empty(), "ae không được sinh segment đoán mò");
    }
}
