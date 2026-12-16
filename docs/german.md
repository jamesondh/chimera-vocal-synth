# German

Speak and Sing read German once you choose it: **DE**, next to "Text is IPA" in Speak and next to
the lyrics in Sing. It is one setting for both tabs, kept on the device with Sing's words. German is
written in Latin letters, so the lyrics router can't tell it from English by script
([language-front-ends.md](language-front-ends.md)); English stays the default. Toned pinyin,
Hangul, Cyrillic and Han characters in the same lyrics still go to their own front ends.

`crates/chimera/src/phonetics/german.rs` reads German orthography by rule, with no dictionary: the
spelling is regular enough that grapheme rules plus a short list of frequent words carry it.

## Writing it

- Type it as you'd write it, umlauts included: `ä ö ü ß` (`ae oe ue ss` are read as their letters).
- In Sing, words split into German syllables (`auf-ge-gang-en`, `Bü-cher`, `Va-ter`). `-` alone holds
  the previous vowel onto the next note, and hyphens split compounds your way (`Straßen-bahn`).
- Numbers are read out in Speak (`14` → `vierzehn`, `21` → `einundzwanzig`, `3,5` → `drei komma fünf`),
  digit by digit from a million up.

## What it does

| | |
|---|---|
| Vowel length | From the spelling, as German writes it: a doubled vowel (`Bahn`, `See`), `ie` (`viel`), a lengthening `h` (`sehen`, `zehn`) and an open syllable with one consonant (`Vater`, `lesen`, `gut`) are long; a doubled consonant, `ck`, `tz`, `ss`, `ng` and most clusters (`Mutter`, `Brücke`, `singen`, `Wind`, `Berg`) are short. An umlaut before `ch` stays short (`Bücher`, `Töchter`) where a plain vowel is long (`Buch`, `Tuch`) |
| Vowels | `a e i o u ä ö ü` short and long, `y` as `y` (`Physik`, `Typ`) |
| Diphthongs | `ei ai` → `aɪ`, `au` → `aʊ`, `eu äu` → `ɔɪ` (`Haus`, `Häuser`, `neun`), `ie` → long `i` (`viel`, `spielen`) |
| `ch` | Velar `x` right after `a o u au` (`Buch`, `Nacht`, `auch`), palatal `ç` everywhere else (`ich`, `durch`, `Bücher`, `Mädchen`); `chs` → `ks` (`sechs`, `wachsen`) |
| `-ig` | Final `-ig` is `ɪç` (`König`, `billig`, `zwanzig`), not `ɪk` |
| `s` | `s` before a vowel is voiced `z` (`sagen`, `lesen`), otherwise `s`; `ß` and `ss` are `s` (`Straße`, `Wasser`); `sp st` at the start of a word, or of the stem after a prefix, are `ʃp ʃt` (`Stein`, `Sport`, `verstehen`, `Beispiel`; not `gestern`) |
| `z v w qu` | `z` → `ts` (`Zeit`, `Zug`), `v` → `f` (`Vater`, `viel`), `w` → `v` (`Wasser`, `wie`), `qu` → `kv` (`Quelle`) |
| Final devoicing | `b d g` at the end of a word or before a consonant are `p t k` (`Rad`, `Kind`, `gib`, `Berg`, `Weg`) |
| `r` | Uvular `ʁ` in the onset (`Rad`, `rot`); a final `-er` is the vowel `ɐ` (`Vater`, `Mutter`, `größer`) |
| Schwa | Unstressed `e` is `ə`: the final `-e`, the `-en -el -em -et -es` of a last syllable, and the prefixes `be- ge- ver- ent- emp- zer- er-` (`gehen`, `gemacht`, `besuchen`, `Bäckerei`) |
| Stress | First syllable of a simplex word, on the stem after `be- ge- ver- ent- emp- zer- er-` (`besuchen`, `verstehen`, `bezahlt`; a two-vowel word needs a full second vowel, so `gehen` and `gestern` keep the first), on `-ieren` (`studieren`), on the last syllable for `-ei -ie -ion -tät -ur -ent -ant -ist -ismus` (`Bäckerei`, `Nation`, `Universität`), on the tens for `-zig -ßig` (`zwanzig`, `einundzwanzig`) |
| Glottal stop | A word that starts with a vowel starts with `ʔ` (`Auto`, `einundzwanzig`) |
| Suffixes | `-chen -lein` are `ç` (`Mädchen`, `Brötchen`), `-tion` is `tsjoːn`, one syllable (`Na-tion`, `Sta-tion`) |

## Not yet

- **The lax [ʏ] is sung as the tense [y].** The inventory has no `ʏ` (short *ü*), so `Brücke`,
  `Bücher`, `fünf` are too tense. Adding it needs its own articulatory targets
  (`chimera calibrate vowels`); `ɔʏ` (the `eu` of `Häuser`) is sung as `ɔɪ`, which the engine has
  from English `boy`.
- **No lexicon.** Rules will mis-stress words the spelling doesn't decide: past participles with a
  two-vowel stem (`gemacht`, `gesagt`) sit in the short word list, other compounds (`Haustür`,
  `Bundesbahn`) get the first-syllable stress until a compound rule lands.
- **Umlaut plurals keep the base vowel short only before `ch`** (`Bücher`); `Städte`, `Hände` rely on
  the short-vowel context anyway, but `Chöre` and `Höfe` would need a lexicon.
- **Loanwords are read as German** (`Computer` → `kɔmˈpuːtɐ`, `Chef` → `çɛf`).
- **The plugin.** It reads Latin script as English in every project; German is in the web app only.
- **Known misreadings:** `chs` is always `ks`, so `machst` and `nächste` are wrong; `-ien` is one
  syllable (`Australien`); `ei` and `eu` are read as diphthongs across a prefix (`geimpft`,
  `beurteilt`); a letter said by its name is skipped (`S-Bahn`).
- **No scramble-test material in German yet.** The reference for the rules is Duden's
  *Das Aussprachewörterbuch* (7th ed., 2015) and Hall (1992), *Modern German Pronunciation*.
- **No acoustic tuning.** The front end only supplies sounds, length and stress; unlike
  [Finnish](finnish.md) it adds no vowel targets of its own.
