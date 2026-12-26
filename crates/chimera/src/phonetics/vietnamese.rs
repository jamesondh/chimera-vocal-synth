use super::syllables::FrontEnd;
use super::{Bend, Edge, Intonation, Phrase, Segment, Syllable};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Bac, // Hà Nội
    Nam, // Miền Nam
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
pub struct PitchBend {
    /// "start", "middle", hoặc "end"
    pub at: &'static str,
    /// Độ lệch cao độ tính bằng bán cung (semitones) so với nốt/pitch nền
    pub semitones: f32,
    /// Phần thời lượng của âm tiết mà điểm bẻ pitch tác động
    pub len: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViSyllable {
    pub text: String,
    pub onset: Vec<ViSegment>,
    pub nucleus: ViSegment,
    pub coda: Vec<ViSegment>,
    pub tone: Tone,
    pub pitch: Vec<PitchBend>,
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
    )
}

fn compose_vietnamese(text: &str) -> String {
    let lower = text.to_lowercase();
    let mut chars = lower.chars().peekable();
    let mut out = String::with_capacity(text.len());

    while let Some(c) = chars.next() {
        if !matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y') {
            out.push(c);
            continue;
        }

        let mut marks = Vec::new();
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
        let vowel = match (c, quality) {
            ('a', Some('^')) => 'â',
            ('a', Some('~')) => 'ă',
            ('e', Some('^')) => 'ê',
            ('o', Some('^')) => 'ô',
            ('o', Some('+')) => 'ơ',
            ('u', Some('+')) => 'ư',
            _ => c,
        };
        let tone_mark = marks.iter().copied().find(|mark| {
            matches!(
                mark,
                '\u{0300}' | '\u{0301}' | '\u{0309}' | '\u{0303}' | '\u{0323}'
            )
        });
        let tone = tone_mark.map(|mark| match mark {
            '\u{0300}' => Tone::Huyen,
            '\u{0301}' => Tone::Sac,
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
        let quality_used = vowel != c;
        let tone_used = composed != vowel;
        for mark in marks {
            let consumed = (quality_used && Some(mark) == quality_mark)
                || (tone_used && Some(mark) == tone_mark);
            if !consumed {
                out.push(mark);
            }
        }
    }

    out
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
    // Khớp từ dài nhất -> ngắn nhất
    let patterns: &[&str] = &[
        "ngh", "ng", "nh", "ch", "gh", "gi", "kh", "ph", "qu", "th", "tr", "b", "c", "d", "đ", "g",
        "h", "k", "l", "m", "n", "p", "r", "s", "t", "v", "x",
    ];

    for &pat in patterns {
        if let Some(rest) = s.strip_prefix(pat) {
            // Ngoại lệ: "gì" sau khi bỏ dấu còn "gi" -> giữ lại "i" làm vần
            if pat == "gi" && rest.is_empty() {
                return (vec![map_gi_d(dialect)], "i");
            }
            let onset = match pat {
                "ngh" | "ng" => vec![ViSegment::new("ŋ")],
                "nh" => vec![ViSegment::new("ɲ")],
                "ch" => vec![ViSegment::unaspirated("tɕ")],
                "tr" => match dialect {
                    Dialect::Bac => vec![ViSegment::unaspirated("tɕ")],
                    Dialect::Nam => vec![ViSegment::unaspirated("ʈ")],
                },
                "gh" | "g" => vec![ViSegment::new("ɣ")],
                "gi" | "d" => vec![map_gi_d(dialect)],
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
                    Dialect::Nam => vec![ViSegment::new("r")],
                },
                "s" => match dialect {
                    Dialect::Bac => vec![ViSegment::new("s")],
                    Dialect::Nam => vec![ViSegment::new("ʂ")],
                },
                "v" => match dialect {
                    Dialect::Bac => vec![ViSegment::new("v")],
                    Dialect::Nam => vec![ViSegment::new("j")],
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
        Dialect::Nam => ViSegment::new("j"),
    }
}

// ==========================================
// 3. TÁCH & ÁNH XẠ VẦN (NUCLEUS + CODA)
// ==========================================
fn split_rhyme(rhyme: &str) -> (Vec<ViSegment>, ViSegment, Vec<ViSegment>, Option<f32>) {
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

    // Tách âm cuối (coda)
    let coda_patterns: &[(&str, &str, bool)] = &[
        ("ch", "k", false),
        ("ng", "ŋ", true),
        ("nh", "ɲ", true),
        ("m", "m", true),
        ("n", "n", true),
        ("p", "p", false),
        ("t", "t", false),
        ("c", "k", false),
        ("i", "j", false),
        ("y", "j", false),
        ("o", "w", false),
        ("u", "w", false),
    ];

    let mut coda = Vec::new();
    let mut nasal_lead = None;
    let mut nucleus_str = r;

    for &(pat, ipa, is_nasal) in coda_patterns {
        if r.len() > pat.len() && r.ends_with(pat) {
            let prefix = &r[..r.len() - pat.len()];
            // Không cắt nhầm nguyên âm đôi mở thành âm cuối
            if !matches!(r, "ia" | "ua" | "ưa" | "iê" | "yê" | "uô" | "ươ") {
                nucleus_str = prefix;
                coda.push(ViSegment::new(ipa));
                if is_nasal {
                    nasal_lead = Some(0.35);
                }
                break;
            }
        }
    }

    // Ánh xạ nguyên âm chính
    let nucleus_ipa = match nucleus_str {
        "iê" | "yê" | "ia" => "iə",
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
        _ => "a",
    };

    let mut nucleus = ViSegment::new(nucleus_ipa);
    if nucleus_str == "ă" || nucleus_str == "â" {
        nucleus.dur = Some(0.08);
    }

    (glide, nucleus, coda, nasal_lead)
}

// ==========================================
// 4. BẢNG ĐƯỜNG CONG 6 THANH ĐIỆU (CHO SPEAK VÀ SING)
// ==========================================
pub fn tone_to_pitch_bends(tone: Tone) -> Vec<PitchBend> {
    match tone {
        Tone::Ngang => vec![],
        Tone::Huyen => vec![
            PitchBend {
                at: "start",
                semitones: -1.5,
                len: 0.4,
            },
            PitchBend {
                at: "end",
                semitones: -3.5,
                len: 0.5,
            },
        ],
        Tone::Sac => vec![
            PitchBend {
                at: "start",
                semitones: 0.0,
                len: 0.2,
            },
            PitchBend {
                at: "end",
                semitones: 4.5,
                len: 0.45,
            },
        ],
        Tone::Hoi => vec![
            PitchBend {
                at: "start",
                semitones: 0.0,
                len: 0.2,
            },
            PitchBend {
                at: "middle",
                semitones: -4.0,
                len: 0.5,
            },
            PitchBend {
                at: "end",
                semitones: -1.0,
                len: 0.3,
            },
        ],
        Tone::Nga => vec![
            PitchBend {
                at: "start",
                semitones: 0.0,
                len: 0.2,
            },
            PitchBend {
                at: "middle",
                semitones: -1.5,
                len: 0.25,
            },
            PitchBend {
                at: "end",
                semitones: 5.0,
                len: 0.35,
            },
        ],
        Tone::Nang => vec![
            PitchBend {
                at: "start",
                semitones: -2.0,
                len: 0.2,
            },
            PitchBend {
                at: "end",
                semitones: -5.5,
                len: 0.3,
            },
        ],
    }
}

fn tone_pitch_points(tone: Tone) -> Vec<[f64; 2]> {
    let bends = tone_to_pitch_bends(tone);
    if bends.is_empty() {
        return vec![[0.0, 0.0], [1.0, 0.0]];
    }
    bends
        .iter()
        .map(|bend| {
            let at = match bend.at {
                "start" => 0.0,
                "middle" => 0.5,
                "end" => 1.0,
                _ => unreachable!("tone bend positions are defined locally"),
            };
            [at, f64::from(bend.semitones)]
        })
        .collect()
}

// ==========================================
// 5. HÀM CHÍNH: CHUYỂN TỪ -> ÂM TIẾT
// ==========================================
pub fn word_to_syllable(
    raw: &str,
    dialect: Dialect,
    word_end: bool,
    phrase_end: bool,
) -> ViSyllable {
    let (cleaned, tone) = extract_tone_and_clean(raw);
    let (cleaned, tone) = if let Some(spelled) = spell_standalone_consonant(&cleaned) {
        extract_tone_and_clean(spelled)
    } else {
        (cleaned, tone)
    };

    let (mut onset, rhyme) = if let Some(rest) = cleaned.strip_prefix("gi")
        && rest.starts_with('ê')
    {
        (vec![map_gi_d(dialect)], &cleaned[1..])
    } else {
        split_onset(&cleaned, dialect)
    };
    let (glide, nucleus, coda, nasal_lead) = split_rhyme(rhyme);

    onset.extend(glide);

    ViSyllable {
        text: raw.to_string(),
        onset,
        nucleus,
        coda,
        tone,
        pitch: tone_to_pitch_bends(tone),
        nasal_lead,
        word_end,
        phrase_end,
    }
}

// ==========================================
// 6. ADAPTER NỐI VÀO ENGINE CHIMERA
// ==========================================
fn to_engine_seg(v: &ViSegment) -> Segment {
    Segment {
        ipa: v.ipa.to_string(),
        dur: v.dur.map(|d| d as f64),
        stress: Some(1),
        aspirated: v.aspirated,
        vot: v.vot.map(|t| t as f64),
        ..Default::default()
    }
}

fn is_vi_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
        || matches!(
            c,
            '\u{00C0}'..='\u{00FF}'
                | '\u{0102}'..='\u{0103}'
                | '\u{0110}'..='\u{0111}'
                | '\u{0128}'..='\u{0129}'
                | '\u{0168}'..='\u{0169}'
                | '\u{01A0}'..='\u{01A1}'
                | '\u{01AF}'..='\u{01B0}'
                | '\u{1EA0}'..='\u{1EF9}'
        )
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
        is_vi_letter(c) || is_vi_combining_mark(c) || c == '-' || c == '\''
    }

    fn word(&self, tok: &str) -> Vec<Syllable> {
        let mut out = Vec::new();
        let parts: Vec<&str> = tok
            .split('-')
            .filter(|p| p.chars().any(is_vi_letter))
            .collect();
        let last = parts.len().saturating_sub(1);

        for (i, part) in parts.into_iter().enumerate() {
            let s = word_to_syllable(part, Dialect::Bac, i == last, false);
            out.push(Syllable {
                text: s.text,
                onset: s.onset.iter().map(to_engine_seg).collect(),
                nucleus: to_engine_seg(&s.nucleus),
                coda: s.coda.iter().map(to_engine_seg).collect(),
                word_end: s.word_end,
                phrase_end: s.phrase_end,
                nasal_lead: s.nasal_lead.map(f64::from),
                pitch: s
                    .pitch
                    .iter()
                    .map(|bend| Bend {
                        at: match bend.at {
                            "start" => Edge::Start,
                            "middle" => Edge::Middle,
                            "end" => Edge::End,
                            _ => unreachable!("tone bend positions are defined locally"),
                        },
                        len: f64::from(bend.len),
                        max: f64::from(bend.len),
                        st: f64::from(bend.semitones),
                    })
                    .collect(),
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

    let s = word_to_syllable(&clean, Dialect::Bac, true, false);
    let mut segs: Vec<Segment> = Vec::new();
    for seg in &s.onset {
        segs.push(to_engine_seg(seg));
    }
    let nucleus = segs.len();
    segs.push(to_engine_seg(&s.nucleus));
    segs[nucleus].pitch = Some(tone_pitch_points(s.tone));
    for seg in &s.coda {
        segs.push(to_engine_seg(seg));
    }
    if let Some(last) = segs.last_mut() {
        last.word_end = Some(true);
    }
    segs
}

/// Chuyển 1 đoạn văn tiếng Việt -> (segments, words) cho Speak.
pub fn speak_words(text: &str) -> (Vec<Segment>, Vec<String>) {
    let mut all_segs = Vec::new();
    let mut words = Vec::new();

    for raw in text.split_whitespace() {
        let display: String = raw
            .chars()
            .filter(|&c| is_vi_letter(c) || is_vi_combining_mark(c))
            .collect();
        let normalized = compose_vietnamese(&display);
        let clean: String = normalized.chars().filter(|c| is_vi_letter(*c)).collect();
        if clean.is_empty() {
            continue;
        }
        let segs = word(&clean);
        if !segs.is_empty() {
            all_segs.extend(segs);
            words.push(display);
        }
    }

    (all_segs, words)
}

/// Tách văn bản tiếng Việt thành các Phrase cho Speak.
pub fn to_phrases(text: &str) -> Vec<Phrase> {
    let mut phrases = Vec::new();
    let mut buf = String::new();

    let flush = |chunk: &str, punct: Option<char>, phrases: &mut Vec<Phrase>| {
        let (segments, words) = speak_words(chunk);
        if segments.is_empty() {
            return;
        }
        let (intonation, pause) = match punct {
            Some('?') => (Intonation::Question, 0.30),
            Some(',') | Some(';') | Some(':') => (Intonation::Flat, 0.18),
            Some('.') | Some('!') => (Intonation::Statement, 0.30),
            _ => (Intonation::Statement, 0.0),
        };
        phrases.push(Phrase {
            segments,
            intonation,
            pause,
            words,
        });
    };

    for ch in text.chars() {
        if matches!(ch, '.' | '!' | '?' | ',' | ';' | ':' | '\n') {
            flush(&buf, Some(ch), &mut phrases);
            buf.clear();
        } else {
            buf.push(ch);
        }
    }
    flush(&buf, None, &mut phrases);

    phrases
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_viet_syllable() {
        let s = word_to_syllable("Việt", Dialect::Bac, true, false);
        assert_eq!(s.tone, Tone::Nang);
        assert_eq!(s.onset[0].ipa, "v");
        assert_eq!(s.nucleus.ipa, "iə");
        assert_eq!(s.coda[0].ipa, "t");
    }

    #[test]
    fn test_th_aspirated() {
        let s = word_to_syllable("thành", Dialect::Bac, true, false);
        assert_eq!(s.onset[0].ipa, "t");
        assert_eq!(s.onset[0].aspirated, Some(true));
        assert_eq!(s.coda[0].ipa, "ɲ");
        assert!(s.nasal_lead.is_some());
    }

    #[test]
    fn test_standalone_b() {
        let s = word_to_syllable("B", Dialect::Bac, true, false);
        assert_eq!(s.onset[0].ipa, "b");
        assert_eq!(s.nucleus.ipa, "e");
    }

    #[test]
    fn test_hoa_glide() {
        let s = word_to_syllable("hoa", Dialect::Bac, true, false);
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
    fn tones_and_rising_nuclei_reach_the_engine() {
        let tieng = word_to_syllable("tiếng", Dialect::Bac, true, false);
        assert_eq!(tieng.onset[0].ipa, "t");
        assert_eq!(tieng.nucleus.ipa, "iə");
        assert_eq!(tieng.coda[0].ipa, "ŋ");
        assert_eq!(super::super::planner::onglide("iə"), Some("i"));
        assert_eq!(super::super::planner::held_vowel("iə"), "ə");
        assert_eq!(
            super::super::durations::inherent_ms_lang("iə", super::super::syllables::Lang::Vi),
            Some((230.0, 120.0))
        );

        let huong = word_to_syllable("hương", Dialect::Bac, true, false);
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

    #[test]
    fn the_vietnamese_front_end_does_not_claim_other_scripts() {
        assert!(!Vietnamese.starts('Ж'));
        assert!(!Vietnamese.starts('あ'));
        assert!(Vietnamese.starts('đ'));
        assert!(Vietnamese.continues('\u{0301}'));
    }
}
