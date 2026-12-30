//! Dutch G2P: vowel length by syllable, schwa, prefixes, final devoicing, stress, numbers,
//! phrases, and the lyrics front end.
use chimera::anatomy::human::BodyMix;
use chimera::phonetics::dutch::{lyrics_to_syllables, to_phrases, word};
use chimera::phonetics::mandarin::MandarinLexicon;
use chimera::phonetics::planner::{is_vowel, vowel_pair};
use chimera::phonetics::sing::{SongOptions, SungNote, plan_song};
use chimera::phonetics::syllables::{Lang, lyrics_in};
use chimera::phonetics::{Intonation, Segment};

/// Segments as IPA, a stress mark before the stressed vowel and a space after each word.
fn shown(segs: &[Segment]) -> String {
    segs.iter().map(|s| format!("{}{}{}", if s.stress == Some(1) { "ˈ" } else { "" }, s.ipa, if s.word_end == Some(true) { " " } else { "" })).collect::<String>().trim_end().to_string()
}
fn nl(text: &str) -> String {
    to_phrases(text).iter().map(|p| shown(&p.segments)).collect::<Vec<_>>().join(" | ")
}
fn w(typed: &str) -> String {
    shown(&word(typed))
}
/// A lyric's syllables as their texts, joined by "-".
fn split(text: &str) -> String {
    lyrics_to_syllables(text).iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join("-")
}

#[test]
fn a_single_vowel_is_long_in_an_open_syllable_and_short_in_a_closed_one() {
    assert_eq!(w("maken"), "mˈakən");
    assert_eq!(w("makken"), "mˈɑkən");
    assert_eq!(w("maak"), "mˈak");
    assert_eq!(w("boten"), "bˈotən");
    assert_eq!(w("botten"), "bˈɔtən");
    assert_eq!(w("muren"), "mˈyɾən");
    assert_eq!(w("dus"), "dˈœs");
    // ch, ng and x close the syllable before them
    assert_eq!(w("lachen"), "lˈɑxən");
    assert_eq!(w("zingen"), "zˈɪŋən");
    // a stop and a liquid start a syllable together; an s stays behind
    assert_eq!(w("zebra"), "zˈebɾa");
    assert_eq!(w("kosten"), "kˈɔstən");
}

#[test]
fn vowel_groups_and_glides() {
    assert_eq!(w("boek"), "bˈuk");
    assert_eq!(w("deur"), "dˈøɾ");
    assert_eq!(w("huis"), "hˈœys");
    assert_eq!(w("ijs"), "ˈɛis");
    assert_eq!(w("klein"), "klˈɛin");
    assert_eq!(w("koud"), "kˈɑut");
    // the w of ouw is silent unless a vowel follows; the u of ieuw and eeuw is only written
    assert_eq!(w("vrouw"), "vɾˈɑu");
    assert_eq!(w("vrouwen"), "vɾˈɑuʋən");
    assert_eq!(w("nieuw"), "nˈiw");
    assert_eq!(w("leeuwen"), "lˈeʋən");
    assert_eq!(w("mooi"), "mˈoj");
    assert_eq!(w("draaien"), "dɾˈajən");
    assert_eq!(w("duw"), "dˈyw");
    // a diaeresis starts a syllable, an acute keeps the vowel long
    assert_eq!(w("België"), "bˈɛlɣiə");
    assert_eq!(w("café"), "kafˈe");
    assert_eq!(w("IJsland"), "ˈɛislɑnt");
    assert_eq!(w("museum"), "mysˈeœm");
}

#[test]
fn consonants() {
    assert_eq!(w("school"), "sxˈol");
    assert_eq!(w("schrijven"), "sxɾˈɛivən");
    assert_eq!(w("fantastisch"), "fɑntˈɑstis");
    assert_eq!(w("fantastische"), "fɑntˈɑstisə");
    assert_eq!(w("denken"), "dˈɛŋkən");
    assert_eq!(w("politie"), "polˈitsi");
    assert_eq!(w("huisje"), "hˈœyʃə");
    assert_eq!(w("thee"), "tˈe");
    assert_eq!(w("taxi"), "tˈɑksi");
    // voiced obstruents devoice at the end of a syllable
    assert_eq!(w("hand"), "hˈɑnt");
    assert_eq!(w("heb"), "hˈɛp");
    assert_eq!(w("weg"), "ʋˈɛx");
    assert_eq!(w("wordt"), "ʋˈɔɾt");
    assert_eq!(w("handen"), "hˈɑndən");
}

#[test]
fn stops_are_unaspirated() {
    let t = &word("tak")[0];
    assert_eq!((t.aspirated, t.vot, t.short_ramp), (Some(true), Some(0.012), Some(true)));
    assert_eq!(word("dak")[0].vot, None);
}

#[test]
fn which_e_is_a_schwa() {
    assert_eq!(w("de"), "də");
    assert_eq!(w("tafel"), "tˈafəl");
    assert_eq!(w("kinderen"), "kˈɪndəɾən");
    assert_eq!(w("lopend"), "lˈopənt");
    assert_eq!(w("student"), "stydˈɛnt");
    assert_eq!(w("wereld"), "ʋˈeɾəlt");
    assert_eq!(w("alles"), "ˈɑləs");
    assert_eq!(w("september"), "sɛptˈɛmbəɾ");
    assert_eq!(w("vogeltje"), "vˈoɣəltjə");
    // -ig and -lijk
    assert_eq!(w("gelukkig"), "ɣəlˈœkəx");
    assert_eq!(w("moeilijk"), "mˈujlək");
    assert_eq!(w("big"), "bˈɪx");
    assert_eq!(w("lijk"), "lˈɛik");
}

#[test]
fn a_prefix_is_a_schwa_and_the_rest_is_a_word() {
    assert_eq!(w("gegeven"), "ɣəɣˈevən");
    assert_eq!(w("vergeten"), "vəɾɣˈetən");
    assert_eq!(w("bestaan"), "bəstˈan");
    assert_eq!(w("begin"), "bəɣˈɪn");
    assert_eq!(w("gelijk"), "ɣəlˈɛik");
    assert_eq!(w("ontmoeten"), "ɔntmˈutən");
    // no prefix where the rest would be one schwa syllable, a doubled consonant or no onset
    assert_eq!(w("geven"), "ɣˈevən");
    assert_eq!(w("beter"), "bˈetəɾ");
    assert_eq!(w("verder"), "vˈɛɾdəɾ");
    assert_eq!(w("bezig"), "bˈezəx");
    assert_eq!(w("beste"), "bˈɛstə");
    assert_eq!(w("bellen"), "bˈɛlən");
    assert_eq!(w("geen"), "ɣˈen");
    assert_eq!(w("geld"), "ɣˈɛlt");
}

#[test]
fn respelled_words_and_clitics() {
    assert_eq!(w("het"), "hət");
    assert_eq!(w("een"), "ən");
    assert_eq!(w("'t"), "ət");
    assert_eq!(w("m'n"), "mən");
    assert_eq!(w("bekend"), "bəkˈɛnt");
    assert_eq!(w("misschien"), "mɪsxˈin");
    assert_eq!(w("auto's"), "ˈɑutos");
    // a clitic has a full vowel and no stress
    assert_eq!(w("en"), "ɛn");
}

#[test]
fn stress_moves_to_a_suffix_that_takes_it() {
    assert_eq!(w("muziek"), "myzˈik");
    assert_eq!(w("natuur"), "natˈyɾ");
    assert_eq!(w("papier"), "papˈiɾ");
    assert_eq!(w("vakantie"), "vakˈɑntsi");
}

#[test]
fn common_loans_keep_their_stress_in_the_plural() {
    assert_eq!(w("telefoon"), "teləfˈon");
    assert_eq!(w("telefoons"), "teləfˈons");
    assert_eq!(w("adres"), "adɾˈɛs");
    assert_eq!(w("adressen"), "adɾˈɛsən");
    assert_eq!(w("probleem"), "pɾoblˈem");
    assert_eq!(w("problemen"), "pɾoblˈemən");
    assert_eq!(split("Telefoon adres probleem"), "Te-le-foon-a-dres-pro-bleem");
}

fn vowel(s: &Segment) -> bool {
    if s.vowel_pair {
        return vowel_pair(&s.ipa, true).is_some_and(|pair| pair.iter().all(|v| is_vowel(v, BodyMix::MALE)));
    }
    is_vowel(&s.ipa, BodyMix::MALE)
}

#[test]
fn every_sound_is_in_the_inventory() {
    let text = "De kleine vrouw zingt een mooi nieuw lied over de zee, het huis en de koude nacht. Gelukkig lachen jij en ik bijzonder vrolijk; misschien gaat de deur open! Het meisje met de sjaal tsjilpt nu bij de muur, en de jongen is bang voor de zware bui: hè, wat een pech, juf.";
    for p in to_phrases(text) {
        for s in &p.segments {
            assert!(vowel(s) || chimera::phonetics::inventory::phoneme(&s.ipa, BodyMix::MALE).is_some(), "{}", s.ipa);
        }
    }
}

#[test]
fn phrases_questions_and_numbers() {
    let p = to_phrases("Hallo, hoe gaat het?");
    assert_eq!(p.len(), 2);
    assert_eq!(p[0].intonation, Intonation::Statement);
    assert_eq!(p[1].intonation, Intonation::Question);
    assert_eq!(p[1].words, ["hoe", "gaat", "het"]);
    assert_eq!(nl("23"), "dɾˈi ɛn tʋˈɪntəx");
    assert_eq!(nl("100"), "hˈɔndəɾt");
    assert_eq!(nl("1.250,5"), "dˈœyzənt tʋˈe hˈɔndəɾt vˈɛiftəx kˈɔma vˈɛif");
    assert_eq!(nl("17"), "zˈevəntin");
    assert_eq!(nl("0"), "nˈœl");
}

#[test]
fn a_minus_can_be_spaced_but_not_across_a_line() {
    for text in ["-3,05", "−3,05", "− 3,05", "-\t3,05", "−\u{00a0}3,05"] {
        assert_eq!(to_phrases(text)[0].words, ["min", "drie", "komma", "nul", "vijf"], "{text:?}");
    }
    assert_eq!(to_phrases("2-3")[0].words, ["twee", "drie"]);
    assert_eq!(to_phrases("A-3")[0].words, ["a", "drie"]);
    assert_eq!(to_phrases("temperatuur−3")[0].words, ["temperatuur", "min", "drie"]);
    assert_eq!(to_phrases("−\n3")[0].words, ["drie"]);
}

#[test]
fn dutch_inside_a_mandarin_phrase_sounds_as_it_does_alone() {
    use chimera::phonetics::speak;
    let mut zh = MandarinLexicon::new();
    zh.load("好\thao3\n");
    let mixed = speak::to_phrases("好 M’n telefoon − 3,05?", Lang::Nl, &Default::default(), &Default::default(), &zh);
    assert_eq!(mixed.len(), 1);
    assert_eq!(mixed[0].words, ["好", "m'n", "telefoon", "min", "drie", "komma", "nul", "vijf"]);
    assert_eq!(mixed[0].intonation, Intonation::Question);
    assert!(mixed[0].segments.ends_with(&to_phrases("M'n telefoon min drie komma nul vijf?")[0].segments));
}

#[test]
fn lyrics_split_where_dutch_spelling_splits_them() {
    assert_eq!(split("zitten lachen zingen"), "zit-ten-la-chen-zin-gen");
    assert_eq!(split("gegeven kinderen"), "ge-ge-ven-kin-de-ren");
    assert_eq!(split("Vader Jacob, slaapt gij nog"), "Va-der-Ja-cob-slaapt-gij-nog");
    // a hyphen says where a compound's parts are
    assert_eq!(split("op-eten"), "op-e-ten");
    assert_eq!(lyrics_to_syllables("op-eten")[1].nucleus.ipa, "e");
    let syl = lyrics_to_syllables("Vader Jacob, slaapt gij nog");
    assert!(syl[3].word_end && syl[3].phrase_end);
    assert!(syl.iter().all(|s| s.nucleus.length.is_none() && s.onset.iter().chain(&s.coda).all(|c| c.dur.is_none())));
    // ij, ui and ou move through more of the note than English's diphthongs
    assert_eq!(lyrics_to_syllables("gij")[0].offglide_share, Some(0.3));
    assert_eq!(lyrics_to_syllables("nog")[0].offglide_share, None);
}

#[test]
fn a_notes_text_is_cut_from_what_was_typed() {
    // an apostrophe stays in the text, and a respelled word keeps its own spelling
    assert_eq!(split("auto's"), "au-to's");
    assert_eq!(split("zo'n"), "zo'n");
    assert_eq!(split("'t is m'n"), "'t-is-m'n");
    assert_eq!(split("bekend misschien"), "be-kend-miss-chien");
    // -tion is one syllable, with [ʃ]
    assert_eq!(split("station nationaal"), "sta-tion-na-tio-naal");
    assert_eq!(w("station"), "staʃˈɔn");
    assert_eq!(w("nationaal"), "naʃonˈal");
    // not after an s: the t is a t
    assert_eq!(w("bastion"), "bɑstiˈɔn");
    // and a c before a letter is not a cedilla
    assert_eq!(split("café"), "ca-fé");
}

#[test]
fn decomposed_accents_read_like_composed_ones() {
    // e + U+0308, e + U+0301, as text copied from some sources has them
    assert_eq!(lyrics_to_syllables("Belgie\u{0308} cafe\u{0301} e\u{0301}e\u{0301}n"), lyrics_to_syllables("België café één"));
    assert_eq!(word("cafe\u{0301}"), word("café"));
    assert_eq!(word("Belgie\u{0308}"), word("België"));
    assert_eq!(nl("ree\u{0308}n"), nl("reeën"));
    assert_eq!(w("reeën"), "ɾˈeən");
}

#[test]
fn a_verbs_stem_keeps_its_vowel() {
    // after a prefix, a one-syllable stem is no schwa syllable
    assert_eq!(w("vertel"), "vəɾtˈɛl");
    assert_eq!(w("verteld"), "vəɾtˈɛlt");
    assert_eq!(w("gebeld"), "ɣəbˈɛlt");
    assert_eq!(w("bekend"), "bəkˈɛnt");
    assert_eq!(w("hersteld"), "hɛɾstˈɛlt");
    // while these have no prefix
    assert_eq!(w("gevel"), "ɣˈevəl");
    assert_eq!(w("verven"), "vˈɛɾvən");
    assert_eq!(w("herder"), "hˈɛɾdəɾ");
    // a first part before the prefix is a word of its own
    assert_eq!(w("onbekend"), "ˈɔnbəkɛnt");
    assert_eq!(w("afgebeld"), "ˈɑfɣəbɛlt");
    assert_eq!(w("voorgesteld"), "vˈoɾɣəstɛlt");
    // the syllable before a last schwa syllable is the stem's, unless r, l or n follows it
    assert_eq!(w("opgeven"), "ˈɔpɣevən");
    assert_eq!(w("meenemen"), "mˈenemən");
    assert_eq!(w("opgegeten"), "ˈɔpɣəɣetən");
    assert_eq!(w("opmerken"), "ˈɔpmɛɾkən");
    assert_eq!(w("momenten"), "momˈɛntən");
    assert_eq!(w("kinderen"), "kˈɪndəɾən");
    assert_eq!(w("tekenen"), "tˈekənən");
    assert_eq!(w("wandelde"), "ʋˈɑndəldə");
    assert_eq!(w("lekkerste"), "lˈɛkəɾstə");
    // a verb's -t after -er, -el, -em
    assert_eq!(w("luistert"), "lˈœystəɾt");
    assert_eq!(w("wandelt"), "ʋˈɑndəlt");
    assert_eq!(w("ademt"), "ˈadəmt");
    assert_eq!(w("eindigt"), "ˈɛindəxt");
    assert_eq!(w("moeilijkste"), "mˈujləkstə");
}

#[test]
fn letter_groups_end_where_a_part_of_the_word_ends() {
    assert_eq!(w("ophouden"), "ˈɔphɑudən");
    assert_eq!(w("uithalen"), "ˈœythalən");
    assert_eq!(w("vasthouden"), "vˈɑsthɑudən");
    assert_eq!(w("thuis"), "tˈœys");
    assert_eq!(w("ingang"), "ˈɪnɣɑŋ");
    assert_eq!(w("aangaan"), "ˈanɣan");
    assert_eq!(w("zingen"), "zˈɪŋən");
    // sj after a single vowel letter: the vowel is short
    assert_eq!(w("kusje"), "kˈœʃə");
    assert_eq!(w("baasje"), "bˈaʃə");
    // a last h isn't said
    assert_eq!(w("joh"), "jˈɔ");
    assert_eq!(w("oh"), "ˈo");
}

#[test]
fn an_acute_is_dutch_and_says_the_stress() {
    // pinyin writes an acute too: in a Dutch lyric these are Dutch words
    let sung = |t: &str| lyrics_to_syllables(t).iter().map(|s| format!("{}{}", s.onset.iter().map(|c| c.ipa.as_str()).collect::<String>(), s.nucleus.ipa)).collect::<Vec<_>>().join(" ");
    assert_eq!(sung("hé hè dé nú"), "he hɛ de ny");
    assert_eq!(lyrics_to_syllables("én").len(), 1);
    // a tone digit, a macron or a caron is still pinyin
    assert_eq!(sung("ni3 hao3"), sung("nǐ hǎo"));
    assert_eq!(lyrics_to_syllables("hao3")[0].tone, Some(3));
    // Pinyin's marked ü is never Dutch, even when the tone is an acute or grave.
    let tones = lyrics_to_syllables("hé ni3 lǘ lǜ").iter().map(|s| s.tone).collect::<Vec<_>>();
    assert_eq!(tones, [None, Some(3), Some(2), Some(4)]);
    assert_eq!(split("Hallo2"), "Hal-lo");
    assert_eq!(w("vóórkomen"), "vˈoɾkomən");
    assert_eq!(w("voorkómen"), "voɾkˈomən");
    assert_eq!(w("vandaag"), "vɑndˈax");
    assert_eq!(w("collega"), "kɔlˈeɣa");
    // a respelled word's plural
    assert_eq!(w("hotels"), "hotˈɛls");
    assert_eq!(w("eens"), "ˈens");
    // the clitics without a vowel letter have a note
    assert_eq!(split("geef 'm 'r"), "geef-'m-'r");
}

#[test]
fn pinyin_after_a_dutch_hyphen_keeps_its_whole_syllable() {
    for (joined, separate) in [("hallo-nǐ", "hallo nǐ"), ("hé-hao3", "hé hao3"), ("hé-hǎo", "hé hǎo")] {
        let expected = lyrics_to_syllables(separate);
        assert_eq!(expected.last().unwrap().tone, Some(3));
        assert_eq!(lyrics_to_syllables(joined), expected, "{joined}");
    }

    // Inside Dutch, a hyphen splits the spelling without ending the word. A lone one holds it.
    let syl = lyrics_to_syllables("op-eten zonne-schijn -,");
    let labels: Vec<_> = syl.iter().map(|s| (s.text.as_str(), s.word_end)).collect();
    assert_eq!(labels, [("op", false), ("e", false), ("ten", true), ("zon", false), ("ne", false), ("schijn", true), ("~", true)]);
    assert_eq!(syl[6].melisma, Some(true));
    assert!(syl[6].phrase_end);
    // Two attached dashes must not turn into a standalone hold.
    assert_eq!(lyrics_to_syllables("hé --nǐ"), lyrics_to_syllables("hé nǐ"));
}

#[test]
fn a_word_of_any_length_reads_in_a_loop() {
    // a prefix read the rest as a word, once per prefix: 22 000 of them overflowed the stack
    let long = format!("{}a", "ge".repeat(30_000));
    assert!(!lyrics_to_syllables(&long).is_empty());
    assert!(!word(&"b".repeat(60_000)).is_empty());
    assert!(!word(&"e".repeat(60_000)).is_empty());
}

/// A small generator of odd input: no crate, the same words every run.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

#[test]
fn any_input_reads_without_a_panic_and_every_note_can_be_sung() {
    let alphabet: Vec<char> = "aeiouyaeiouijschngtkbdprlmnwvzxqfhcëïöüéèêáóĳIJEÉ'’-~ .,?!019\u{0308}\u{0301}\u{00a0}ß中é".chars().collect();
    let mut rng = Lcg(7);
    let known = |ipa: &str| is_vowel(ipa, BodyMix::MALE) || chimera::phonetics::inventory::phoneme(ipa, BodyMix::MALE).is_some();
    for _ in 0..4000 {
        let len = rng.next(14);
        let text: String = (0..len).map(|_| alphabet[rng.next(alphabet.len())]).collect();
        for s in lyrics_to_syllables(&text) {
            assert!(!s.text.is_empty(), "{text:?}: a note without text");
            assert!(vowel(&s.nucleus), "{text:?}: nucleus {:?}", s.nucleus.ipa);
            for c in s.onset.iter().chain(&s.coda) {
                assert!(known(&c.ipa) && !is_vowel(&c.ipa, BodyMix::MALE), "{text:?}: consonant {:?}", c.ipa);
            }
        }
        for p in to_phrases(&text) {
            assert_eq!(p.words.len(), p.segments.iter().filter(|s| s.word_end == Some(true)).count(), "{text:?}");
            assert!(p.segments.iter().all(|s| vowel(s) || known(&s.ipa)), "{text:?}");
        }
    }
    // a word's notes spell the word, whatever it is
    for typed in ["gegeven", "Vlaanderen", "auto's", "m'n", "misschien", "IJsland", "ĳs", "bekend", "nationaal", "zee-egel", "ÉÉN", "x", "'s", "''", "-", "aaaaaaaaaaaaaaaaaaaaaaaaeeeeeeeeeeeeeeeeieren"] {
        let said: String = lyrics_to_syllables(typed).iter().map(|s| s.text.as_str()).filter(|t| *t != "~").collect();
        let letters = |s: &str| s.chars().filter(|c| *c != '-').collect::<String>();
        assert!(said.is_empty() || letters(&said) == letters(typed), "{typed:?} → {said:?}");
    }
}

#[test]
fn held_notes_in_lyrics() {
    let syl = lyrics_to_syllables("lie- - ve, kom");
    assert_eq!(syl.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["lie", "~", "ve", "kom"]);
    assert_eq!(syl[1].melisma, Some(true));
    assert_eq!(syl[1].nucleus.ipa, "i");
}

#[test]
fn latin_script_is_dutch_only_when_chosen() {
    let no_dict = |_: &str, _: bool| Vec::<Segment>::new();
    let read = |lang| lyrics_in("schijnt", &no_dict, &MandarinLexicon::new(), lang);
    assert_eq!(read(Lang::Nl).iter().map(|s| s.nucleus.ipa.as_str()).collect::<Vec<_>>(), ["ɛi"]);
    // English without its dictionary reads nothing; Dutch needs none
    assert!(read(Lang::En).is_empty());
    // other scripts still go to their own front ends
    let mixed = lyrics_to_syllables("kom 빵야 дом");
    assert_eq!(mixed.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["kom", "빵", "야", "дом"]);
    assert_eq!(serde_json::to_string(&Lang::Nl).unwrap(), "\"nl\"");
}

#[test]
fn dutch_lyrics_plan_as_a_song() {
    let syl = lyrics_to_syllables("Vader Jacob, slaapt gij nog?");
    let notes: Vec<SungNote> = syl.iter().enumerate().map(|(i, s)| SungNote { midi: 60.0 + i as f64, beats: 1.0, syl: s.clone() }).collect();
    let bpm = 90.0;
    let plan = plan_song(&notes, &SongOptions { body: BodyMix::FEMALE, bpm, t0: 0.35, vibrato: 35.0 });
    assert!(plan.end > 0.35 + notes.len() as f64 * 60.0 / bpm - 0.2, "{}", plan.end);
    assert!(plan.segments.iter().any(|s| s.ipa == "ɣ"));
}
