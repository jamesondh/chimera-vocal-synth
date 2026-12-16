//! German G2P: letters to sounds, umlauts, vowel length, `ch`, final devoicing, schwa, the
//! unstressed prefixes, numbers and the lyrics front end.
use chimera::phonetics::german::{lyrics_to_syllables, to_phrases, word};
use chimera::phonetics::syllables::{Lang, lyrics_in};
use chimera::phonetics::mandarin::MandarinLexicon;
use chimera::anatomy::human::BodyMix;
use chimera::phonetics::inventory::phoneme;
use chimera::phonetics::planner::is_vowel;
use chimera::phonetics::{Segment, Syllable};

/// Segments as IPA, a stress mark before the stressed vowel, ː after a long one and a space after
/// each word.
fn shown(segs: &[Segment]) -> String {
    segs.iter()
        .map(|s| {
            let long = s.length.is_some() || s.dur.is_some_and(|d| d > 0.2);
            format!("{}{}{}{}", if s.stress == Some(1) { "ˈ" } else { "" }, s.ipa, if long { "ː" } else { "" }, if s.word_end == Some(true) { " " } else { "" })
        })
        .collect::<String>()
        .trim_end()
        .to_string()
}
/// A text as the CLI shows it: phrases joined by " | ".
fn de(text: &str) -> String {
    to_phrases(text).iter().map(|p| shown(&p.segments)).collect::<Vec<_>>().join(" | ")
}
/// One word, not phrase-initial.
fn w(typed: &str) -> String {
    shown(&word(typed))
}

#[test]
fn letters_map_to_sounds() {
    assert_eq!(w("Buch"), "bˈuːx");
    assert_eq!(w("Kind"), "kˈɪnt");
    assert_eq!(w("Zug"), "tsˈuːk");
    assert_eq!(w("Tür"), "tˈyːʁ");
    assert_eq!(w("schön"), "ʃˈøːn");
    assert_eq!(w("Straße"), "ʃtʁˈaːsə");
}

#[test]
fn sp_and_st_start_a_word_with_sh() {
    assert_eq!(w("Schule"), "ʃˈuːlə");
    assert_eq!(w("Stein"), "ʃtˈaɪn");
    assert_eq!(w("Sport"), "ʃpˈɔʁt");
}

#[test]
fn ch_is_velar_after_a_back_vowel_and_palatal_after_a_front_one() {
    assert_eq!(w("Buch"), "bˈuːx");
    assert_eq!(w("Bücher"), "bˈyçɐ");
    assert_eq!(w("König"), "kˈøːnɪç");
    assert_eq!(w("sechs"), "zˈɛks");
}

#[test]
fn vowel_length_follows_the_spelling() {
    // a doubled consonant, ck, tz, ng and a cluster keep the vowel short
    assert_eq!(w("Mutter"), "mˈʊtɐ");
    assert_eq!(w("Brücke"), "bʁˈykə");
    assert_eq!(w("singen"), "zˈɪŋən");
    assert_eq!(w("Wind"), "vˈɪnt");
    // an open syllable, one consonant and a lengthening h keep it long
    assert_eq!(w("Vater"), "fˈaːtɐ");
    assert_eq!(w("lesen"), "lˈeːzən");
    assert_eq!(w("Bahn"), "bˈaːn");
    assert_eq!(w("gut"), "gˈuːt");
}

#[test]
fn umlauts() {
    assert_eq!(w("Häuser"), "hˈɔɪzɐ");
    assert_eq!(w("Löffel"), "lˈœfəl");
    assert_eq!(w("größer"), "gʁˈøːsɐ");
}

#[test]
fn final_devoicing() {
    assert_eq!(w("Rad"), "ʁˈaːt");
    assert_eq!(w("gib"), "gˈiːp");
    assert_eq!(w("Berg"), "bˈɛʁk");
}

#[test]
fn unstressed_syllables() {
    assert_eq!(w("gehen"), "gˈeːən");
    assert_eq!(w("gemacht"), "gəmˈaxt");
    assert_eq!(w("besuchen"), "bəzˈuːxən");
    // das u bleibt hier lang: die Regel sieht den offenen Stamm, das Deutsche kürzt ihn
    assert_eq!(w("studieren"), "ʃtuːdˈiːʁən");
    assert_eq!(w("Bäckerei"), "bɛkəʁˈaɪ");
}

#[test]
fn a_vowel_initial_word_starts_with_a_glottal_stop() {
    assert_eq!(w("Auto"), "ʔˈaʊtɔ");
}

#[test]
fn numbers_are_read_out() {
    // einundZWANzig: der Ton sitzt auf der Zehnerstelle
    assert_eq!(de("21"), "ʔaɪnʊnttsvˈantsɪç");
    assert_eq!(de("3,5"), "dʁˈaɪ kˈɔma fˈynf");
}

#[test]
fn phrases_break_at_punctuation() {
    let p = de("Guten Tag. Wie geht es?");
    assert_eq!(p.matches(" | ").count(), 1, "{p}");
}

#[test]
fn the_router_reads_latin_script_as_german() {
    let syls: Vec<Syllable> = lyrics_in("Der Mond ist aufgegangen", &|_: &str, _: bool| Vec::<Segment>::new(), &MandarinLexicon::new(), Lang::De);
    assert!(!syls.is_empty());
    // every syllable has a nucleus, and the words are kept as written
    assert!(syls.iter().all(|s| !s.nucleus.ipa.is_empty()));
    let text: String = syls.iter().map(|s| s.text.clone()).collect::<Vec<_>>().join(" ");
    assert!(text.contains("Mond"), "{text}");
    // seven syllables: Der Mond ist auf-ge-gang-en
    assert_eq!(syls.len(), 7, "{text}");
    assert_eq!(lyrics_to_syllables("Hallo Welt").len(), 3);
}
#[test]
fn function_words_take_no_pitch_accent() {
    // articles, pronouns and prepositions lean on their neighbour; accenting each of them made a
    // sentence sound like a list
    for f in ["der", "die", "das", "und", "ist", "im", "auf", "dem", "sie"] {
        assert!(
            !word(f).iter().any(|s| s.stress == Some(1)),
            "{f} should carry no stress"
        );
    }
    // content words keep theirs
    for c in ["Mond", "Bücher", "Tisch", "Kind", "Wald"] {
        assert!(
            word(c).iter().any(|s| s.stress == Some(1)),
            "{c} should carry stress"
        );
    }
}

#[test]
fn a_final_er_stays_one_syllable() {
    // "der" [deːɐ̯]: the ɐ is an off-glide of the same note, not a syllable of its own
    let syls = lyrics_to_syllables("der Mond");
    assert_eq!(syls.len(), 2, "{syls:?}");
    assert_eq!(syls[0].text, "der");
    assert_eq!(syls[0].nucleus.ipa, "e");
    assert_eq!(syls[0].coda.last().map(|s| s.ipa.as_str()), Some("ɐ"));
}

/// Sung syllables as `onset nucleus coda[text]`, a stress mark before the stressed ones.
fn sung(text: &str) -> String {
    let ipa = |s: &[Segment]| s.iter().map(|s| s.ipa.as_str()).collect::<String>();
    lyrics_to_syllables(text)
        .iter()
        .map(|s| format!("{}{}{}{}[{}]", if s.nucleus.stress == Some(1) { "ˈ" } else { "" }, ipa(&s.onset), s.nucleus.ipa, ipa(&s.coda), s.text))
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn ieren_is_found_by_its_vowel_not_by_bytes() {
    // counted in bytes, the umlauts ran past the end of the word and panicked
    assert!(sung("ääääääääieren").ends_with("ˈi[ie] ʁən[ren]"));
    // and counted in letters, the ei was two syllables
    assert_eq!(sung("einstudieren"), "ʔaɪn[ein] ʃtu[stu] ˈdi[die] ʁən[ren]");
}

#[test]
fn every_sound_is_one_the_planner_knows() {
    // x was one segment "ks", which has no gesture, so "Axt" was sung [at]
    let words = "Axt Hexe Quelle wachsen sechs Nation Pfütze Tschechisch Dschungel Physik Theater König Bücher Straße Jahr Häuser sieben Zwölf";
    for s in to_phrases(words).iter().flat_map(|p| &p.segments) {
        let known = phoneme(&s.ipa, BodyMix::MALE).is_some() || is_vowel(&s.ipa, BodyMix::MALE) || ["aɪ", "aʊ", "ɔɪ"].contains(&s.ipa.as_str());
        assert!(known, "{}", s.ipa);
    }
    assert_eq!(sung("Axt"), "ˈʔakst[Axt]");
}

#[test]
fn a_note_for_each_syllable_with_its_own_text() {
    assert_eq!(sung("Nation"), "na[Na] ˈtsjon[tion]");
    assert_eq!(sung("Nationen"), "na[Na] ˈtsjo[tio] nən[nen]");
    assert_eq!(sung("sieben"), "ˈzi[sie] bən[ben]");
    assert_eq!(sung("Million"), "mɪ[Mil] ˈljon[lion]");
    assert_eq!(sung("Achse"), "ˈʔak[Ach] sə[se]");
    assert_eq!(sung("Kuchen"), "ˈku[Ku] xən[chen]");
    assert_eq!(sung("Mädchen"), "ˈmɛt[Mäd] çən[chen]");
    assert_eq!(sung("Versteck"), "fəʁ[Ver] ˈʃtɛk[steck]");
    assert_eq!(sung("Wasser"), "ˈva[Was] sɐ[ser]");
    assert_eq!(sung("sehen"), "ˈze[se] ən[hen]");
    // words from the exception list, whose first note was blank
    assert_eq!(sung("gemacht"), "gə[ge] ˈmaxt[macht]");
    assert_eq!(sung("gesehen"), "gə[ge] ˈze[se] ən[hen]");
}

#[test]
fn a_long_paste_is_read_in_linear_time() {
    // each st copied the word before it, and the onset search the whole cluster: 8,000 took 1 s
    let t = std::time::Instant::now();
    lyrics_to_syllables(&format!("a{}e", "st".repeat(50_000)));
    assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
}

#[test]
fn decomposed_umlauts_read_as_composed_ones() {
    assert_eq!(sung("BU\u{308}CHER"), sung("BÜCHER"));
    assert_eq!(de("scho\u{308}n u\u{308}ber"), de("schön über"));
}

#[test]
fn common_words_the_rules_missed() {
    assert_eq!(w("Quelle"), "kvˈɛlə");
    assert_eq!(w("wachsen"), "vˈaksən");
    assert_eq!(w("bezahlt"), "bətsˈaːlt");
    assert_eq!(w("wenn"), "vɛn");
    assert_eq!(w("genau"), "gənˈaʊ");
    // the h starts the stem, and is not the be-'s
    assert_eq!(w("behalten"), "bəhˈaltən");
    // ch is velar right after a back vowel only, and the vowel before it is short unless it is u
    assert_eq!(w("durch"), "dʊʁç");
    assert_eq!(w("sprechen"), "ʃpʁˈɛçən");
    assert_eq!(w("machen"), "mˈaxən");
    assert_eq!(w("euch"), "ɔɪç");
    assert_eq!(sung("sagt"), "ˈzakt[sagt]");
    assert!(lyrics_to_syllables("sagt")[0].nucleus.dur > lyrics_to_syllables("hat")[0].nucleus.dur, "sagt is long");
    // sprach and Sprachen keep the long a the ch rule would shorten (as Sprache does)
    let a = |w: &str| lyrics_to_syllables(w)[0].nucleus.dur;
    assert!(a("sprach") > a("Bach"), "sprach is long");
    assert!(a("Sprachen") > a("machen"), "Sprachen is long");
}

#[test]
fn sp_and_st_after_a_prefix_start_the_stem() {
    for (word, ipa) in [("Beispiel", "bˈaɪʃpiːl"), ("verstehen", "fəʁʃtˈeːən"), ("versteht", "fəʁʃtˈeːt"), ("bestellt", "bəʃtˈɛlt"), ("Gespräch", "gəʃpʁˈɛç"), ("aussteigen", "ʔˈaʊsʃtaɪgən"), ("aufgestanden", "ʔˈaʊfgəʃtandən")] {
        assert_eq!(w(word), ipa);
    }
    // no prefix here, though the letters are the same
    for word in ["gestern", "erste", "erstmals", "Bestzeit", "beste", "einst", "einstweilen", "vorgestern", "Geister", "Fenster"] {
        assert!(!w(word).contains('ʃ'), "{word} {}", w(word));
    }
}

#[test]
fn numbers_past_a_million_are_read_digit_by_digit() {
    assert_eq!(de("2.500"), de("zweitausendfünfhundert"));
    assert_eq!(de("1.000.000"), de("eins null null null null null null"));
}
