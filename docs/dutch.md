# Dutch

Choose **NL** in Speak or Sing. The web app remembers one language for both tabs
together with the lyrics. English stays the default.
The plugin still reads Latin script as English.

Try these examples from the CLI. Listening feedback on individual words is welcome.

```sh
chimera syllables "Witte huizen bij het water" nl
chimera render dutch out/zon "De zon schijnt over het water." female
chimera render dutch out/vorst "Het is −3 graden." male
```

For `chimera render notes`, use `"lang": "nl"` with the lyrics in the melody file.

## Writing it

- Use ë, ï and ü where a syllable starts (`België`, `reünie`) and é or è where you would
  normally write them (`café`, `hè`, `één`). A combining accent works too.
- **An acute marks stress** in Speak. Compare `vóórkomen` and `voorkómen`.
- Apostrophes stay in the word, as in `'t`, `'k`, `'m`, `m'n`, `z'n`, `zo'n` and `auto's`.
- Each sung syllable takes a note (`zit-ten`, `la-chen`, `ge-ge-ven`). A separate `-` or
  `~` holds the previous vowel for another note.
- **Hyphenate a compound if it sounds wrong.** Each part is read as a word. For example,
  `op-eten` gives [ɔp etən] where `opeten` splits as o-pe-ten. Use `zonne-schijn` to keep
  the schwa. The reader can find some boundaries before be-, ge- and ver- on its own
  (`afgebeld`, `onbekend`, `voorgesteld`).
- Speak reads numbers aloud. For example, `23` becomes “drie en twintig”, `1.250,5` becomes
  “duizend twee honderd vijftig komma vijf” and `− 3,05` becomes “min drie komma nul vijf”.

## How it works

The [shared router](language-front-ends.md) sends Latin words to
[`dutch.rs`](../crates/chimera/src/phonetics/dutch.rs). Other scripts keep their readers.
In Sing, `hé`, `hè` and `én` stay Dutch. Valid pinyin with a tone digit or a marked vowel
outside Dutch spelling (`ni3`, `nǐ`, `mā`, `lǜ`) still goes to Mandarin, including after
a hyphen in `hallo-nǐ`. In Speak, Dutch words and numbers keep their pronunciation
next to Han characters.

The reader uses spelling rules and a short list of respellings. It needs no dictionary or
new vowel calibration. The reader marks `ɛi` and `ɑu` with `vowelPair: true` so they take
one note with two vowel targets. Keep the mark when saving syllables as JSON. Without it
a hand-written score keeps its previous reading.

| Feature | Reading |
|---|---|
| Length | A single vowel is long in an open syllable and short in a closed one. Compare maken [makən], makken [mɑkən] and maak [mak]. The spellings ch, ng, x and doubled consonants close the preceding syllable (lachen [lɑxən]). |
| Vowels | a [ɑ a], e [ɛ e], i [ɪ i], o [ɔ o], u [œ y], ie [i], oe [u], eu [ø], uu [y], ij/ei [ɛi], ui [œy], ou/au [ɑu]. |
| Glides | aai, ooi and oei end in [j] (mooi [moj]). The w of nieuw is [w] at the end and [ʋ] in nieuwe. The w of ouw is silent unless a vowel follows. |
| Schwa | Common in endings like -e, -en, -el, -er, -ig [əx] and -lijk [lək], and in the middle of kinderen or telefoon. A stem often keeps its vowel before a final schwa syllable (opgeven, meenemen, opmerken). |
| Prefixes | be-, ge- and ver- usually have a schwa, while her- and ont- keep their vowel. The reader looks for a stem in gegeven, vergeten and verteld, and keeps geven, beter and verder intact. |
| Consonants | g [ɣ], ch [x], sch [sx], -isch [is], w [ʋ], r [ɾ], ng [ŋ], nk [ŋk], sj [ʃ], -tie [tsi], -tion [ʃɔn]. A final h is silent. The reader devoices b, d, g, v and z at syllable ends (hand [hɑnt]) and uses short voice onset times for p, t and k. |
| Stress and intonation | Speak normally stresses the first full vowel after a prefix. Some endings attract stress (-iek, -uur, -teit) or put it just before the ending (-tie, -isch). A question mark asks. Sing follows the notes. |

## Known limits

- **Stress and schwa are approximate.** The reader has exceptions for `telefoon`, `adres` and
  `probleem`. It can still stress the wrong syllable in loanwords, or reduce a vowel where
  it sees a prefix (`generaal`). It reads `regent` and `tekent` like `student`. See
  `RESPELLED` in `dutch.rs` for exceptions.
- **Compounds** such as `zonneschijn` and `pannenkoek` get a full e at the join.
- **Short u** uses [œ], more open than Dutch [ʏ].
- **One pronunciation** combines a voiced g, a tapped r, plain [e o ø] and a retained final
  n with [ʋ] for w and [tsi] for -tie. There is no regional switch or assimilation across words.
- Most French and English loans, including `route` and `team`, follow Dutch spelling rules.
