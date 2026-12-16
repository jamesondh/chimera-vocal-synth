use chimera::phonetics::{english::EnglishG2P, syllables::lyrics_to_syllables};

fn ipa(text: &str) -> String {
    EnglishG2P::new()
        .to_phrases(text)
        .iter()
        .flat_map(|p| &p.segments)
        .map(|s| s.ipa.as_str())
        .collect()
}

#[test]
fn hebrew_points_override_guesses_and_keep_mark_order_independent() {
    assert_eq!(ipa("שלום עולם"), "ʃalomʔolam");
    assert_eq!(ipa("שָׁלוֹם"), ipa("שָׁלוֹם"));
    assert_eq!(ipa("שָׂר שָׁר"), "saʁʃaʁ");
    assert_eq!(ipa("בַּיִת בָּבָה כַּף פֶּה"), "bajitbavakafpe");
    assert_eq!(ipa("רוּחַ"), "ʁuaχ");
    assert_eq!(ipa("הוּא"), "hu");
    let g = EnglishG2P::new();
    for word in ["רוּחַ", "סֵפֶר", "מֶלֶךְ"] {
        assert_eq!(lyrics_to_syllables(word, &g)[0].nucleus.stress, Some(1));
    }
    assert_eq!(lyrics_to_syllables("סָפַר", &g)[1].nucleus.stress, Some(1));
    assert_eq!(ipa("שִׁיר עִבְרִית"), "ʃiʁʔivʁit");
    assert_eq!(ipa("ג׳ָז צ׳ִיפּ"), "dʒaztʃip");
    assert_eq!(ipa("מֶלֶךְ"), "meleχ");
}

#[test]
fn arabic_vowel_carriers_gemination_and_article() {
    assert_eq!(ipa("السَّلَامُ عَلَيْكُمْ"), "ʔasalamuʕalajkum");
    assert_eq!(ipa("مرحبا بالعالم"), "marħababilʕalam");
    assert_eq!(ipa("وَالشَّمْس"), "waʃams");
    assert_eq!(ipa("الشمس القمر"), "ʔaʃamsʔalqamar");
    assert_eq!(ipa("مَرْحَبًا"), "marħaban");
    assert_eq!(ipa("مَرْحَباً"), ipa("مَرْحَبًا"));
    assert_eq!(ipa("عَيْن بَيْت يَوْم"), "ʕajnbajtjawm");
    assert_eq!(ipa("قَلْب قَالَ قِيلَ يَقُولُ"), "qalbqalaqilajaqulu");
    assert_eq!(ipa("مَدْرَسَة مَدْرَسَةٌ"), "madrasamadrasatun");
    assert_eq!(ipa("صَامَ"), "sɑma");
    let g = EnglishG2P::new();
    let s = lyrics_to_syllables("السَّلَام", &g);
    assert_eq!(s.len(), 3);
    assert!(s[1].onset[0].dur.is_some());
    assert!(s[2].nucleus.length.unwrap() > 1.0);
    assert_eq!(s[2].nucleus.stress, Some(1));
    assert_eq!(g.to_phrases("سَّ")[0].segments, g.to_phrases("سَّ")[0].segments);
}

#[test]
fn note_labels_keep_the_original_spelling_even_when_vowels_were_supplied() {
    let g = EnglishG2P::new();
    let examples = "שלום העולם עולם תודה רבה בוקר טוב לילה אהבה אני אוהב אותך ישראל עברית שיר מה שלומך בית מים חיים חג שמח
        مرحبا بالعالم مرحباً أهلا سلام السلام عليكم وعليكم العالم عالم يا شكرا صباح الخير كيف حالك أنا أحبك العربية الله الشمس القمر كتاب بيت";
    for w in examples.split_whitespace() {
        let notes = lyrics_to_syllables(w, &g);
        assert_eq!(notes.iter().map(|s| s.text.as_str()).collect::<String>(), w);
        assert!(notes.iter().all(|s| !s.text.is_empty()));
        assert_eq!(
            notes.iter().filter(|s| s.nucleus.stress == Some(1)).count(),
            1
        );
    }
}

#[test]
fn qamats_qatan_in_the_four_questions() {
    assert_eq!(ipa("מִכָּל מִכָּל מִכׇּל מכל"), "mikolmikolmikolmikol");
    assert_eq!(ipa("כָּל בְּכָל שֶׁבְּכָל"), "kolbeχolʃebχol");
    assert_eq!(ipa("חָכְמָה"), "χoχma");
    assert_eq!(ipa("מָחָר קָם קַל"), "maχaʁkamkal");
    let notes = lyrics_to_syllables("מִכָּל", &EnglishG2P::new());
    assert_eq!(notes[1].nucleus.ipa, "o");
    assert_eq!(notes[1].text, "כָּל");
}
