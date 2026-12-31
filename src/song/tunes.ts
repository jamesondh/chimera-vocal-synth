/**
 * Sing's tunes, named for how they sound: melodies anyone's words are fitted to (fit.ts). All are
 * written for this instrument except Twinkle (traditional). Each phrase is one line of lyrics; a song longer than the tune goes round again.
 * Notes are [midi, beats], at the female voice's pitch; `octave` shifts the other bodies, as the
 * demo songs do. Phrases end on a long note: the breath before the next line comes out of it.
 * After the moods come the engine's other demo songs (contributed ones among them), by name and
 * with their own words; the menu lists them under their language (TUNE_MENU).
 */
import { DEMO_SONGS, type Lang } from "../wasm/engine.ts";

/**
 * The language a demo song is in: one of the Latin-script languages EN/TR/ES/FI chooses between, or a
 * script with a front end of its own.
 */
export type SongLang = Lang | "zh" | "ja" | "ko" | "ru";

/**
 * Each demo song's language, declared: its letters can't say (Latin script can't tell English,
 * Turkish and Finnish apart, and a Finnish line needn't have an ä). A song added to the engine's
 * catalog gets a line here; a test fails until it has one.
 */
export const SONG_LANG: Readonly<Record<string, SongLang>> = {
  "Sawt Safir \u2014 Rhythmic Recitation": "ar",
  "Daisy Bell": "en",
  "Ночной ветер": "ru",
  "さくら さくら": "ja",
  "送别": "zh",
};

/** the languages EN/TR/ES/FI chooses between (a Lang added to the engine must be added here too) */
const LATIN: Record<Exclude<Lang, "ar">, true> = { en: true, tr: true, es: true, fi: true };

/** whether a song's language is one EN/TR/ES/FI chooses (picking the song sets it) */
export const isLatin = (l: SongLang | undefined): l is Lang => l !== undefined && Object.hasOwn(LATIN, l);

export interface Tune {
  id: string;
  name: string;
  bpm: number;
  octave: { male: number; female: number; child: number };
  phrases: [number, number][][];
  /** a demo song's own words: choosing it puts them in the lyrics, and Sing sings them a syllable to a note */
  lyrics?: string;
  /** a demo song's language (a mood has none: it takes words in any) */
  lang?: SongLang;
}

export const SAWT_SAFIR_AL_BULBUL_ID = "sawt-safir-al-bulbul";

// Text from al-Itlīdī's collection; wording and vowel marks are adapted for this demo.
export const SAWT_SAFIR_AL_BULBUL_LYRICS = [
  "صَوْتُ صَفِيرِ الْبُلْبُلِ",
  "هَيَّجَ قَلْبِيَ الثَّمِلَ",
  "الْمَاءُ وَالزَّهْرُ مَعًا",
  "مَعَ زَهْرِ لَحْظِ الْمُقَلِ",
  "وَأَنْتَ يَا سَيِّدَ لِي",
  "وَسَيِّدِي وَمَوْلَى لِي",
  "فَكَمْ فَكَمْ تَيَّمَنِي",
  "غُزَيِّلٌ عَقِيقَلِي",
  "قَطَّفْتُهُ مِنْ وَجْنَةٍ",
  "مِنْ لَثْمِ وَرْدِ الْخَجَلِ",
  "فَقَالَ لَا لَا لَا لَا لَا",
  "وَقَدْ غَدَا مُهَرْوِلِي",
  "وَالْخَوْدُ مَالَتْ طَرَبًا",
  "مِنْ فِعْلِ هَذَا الرَّجُلِ",
  "فَوَلْوَلَتْ وَوَلْوَلَتْ",
  "وَلِي وَلِي يَا وَيْلِي",
  "فَقُلْتُ لَا تُوَلْوِلِي",
  "وَبَيْنِي اللُّؤْلُؤُ لِي",
  "قَالَتْ لَهُ حِينَ كَذَا",
  "اِنْهَضْ وَجِدَّ بِالنَّقْلِ",
  "وَفِتْيَةٍ سَقَوْنَنِي",
  "قَهْوَةً كَالْعَسَلِ لِي",
  "شَمِمْتُهَا بِأَنْفِي",
  "أَزْكَى مِنَ الْقَرَنْفُلِ",
  "فِي وَسَطِ بُسْتَانٍ حُلِي",
  "بِالزَّهْرِ وَالسُّرُورِ لِي",
  "وَالْعُودُ دَنْدَنَ دَنَا لِي",
  "وَالطَّبْلُ طَبْطَبَ طَبْ لِي",
  "طَبْ طَبْطَبْ طَبْ طَبْطَبْ",
  "طَبْ طَبْطَبْ طَبْطَبْ طَبْ لِي",
  "وَالسَّقْفُ سَقْ سَقْ سَقْ لِي",
  "وَالرَّقْصُ قَدْ طَابَ إِلَيَّ",
  "شَوَى شَوَى وَشَاهِشْ",
  "عَلَى وَرَقِ سَفَرْجَلِ",
  "وَغَرَّدَ الْقُمْرِيُّ يَصِيحُ",
  "مَلَلٌ فِي مَلَلِ",
  "وَلَوْ تَرَانِي رَاكِبًا",
  "عَلَى حِمَارٍ أَهْزَلِ",
  "يَمْشِي عَلَى ثَلَاثَةٍ",
  "كَمَشْيَةِ الْعَرَنْجَلِ",
  "وَالنَّاسُ تَرْجُمُ جَمَلِي",
  "فِي السُّوقِ بِالْقَلْقَلِ",
  "وَالْكُلُّ كَعْكَعَ كَعْكَعَ",
  "خَلْفِي وَمِنْ حَوْلِي",
  "لَكِنْ مَشَيْتُ هَارِبًا",
  "مِنْ خَشْيَةِ الْعَقَنْقَلِ",
  "إِلَى لِقَاءِ مَلِكٍ",
  "مُعَظَّمٍ مُبَجَّلِ",
  "يَأْمُرُ لِي بِخِلْعَةٍ",
  "حَمْرَاءَ كَالدَّمِ دَمْلِي",
  "أَجُرُّ فِيهَا مَاشِيًا",
  "مُبَغْدَدًا لِلذَّيْلِ",
  "أَنَا الْأَدِيبُ الْأَلْمَعِيُّ مِنْ",
  "حَيِّ أَرْضِ الْمَوْصِلِ",
  "نَظَمْتُ قِطَعًا زُخْرِفَتْ",
  "أَيَعْجَزُ عَنْهَا الْأَدَبُ لِي",
  "أَقُولُ فِي مَطْلَعِهَا",
  "صَوْتُ صَفِيرِ الْبُلْبُلِ",
].join("\n");

/** the demo songs the moods take their melodies from */
const borrowed = new Set<string>();

/** a demo song's melody (the engine's catalog, shared with `chimera render song`) cut into phrases of `sizes` notes */
function fromDemo(id: string, name: string, demo: string, sizes: number[]): Tune {
  const d = DEMO_SONGS.find((s) => s.name === demo)!;
  borrowed.add(demo);
  let at = 0;
  const phrases = sizes.map((n) => d.notes.slice(at, (at += n)).map(([m, b]): [number, number] => [m, b]));
  return { id, name, bpm: d.bpm, octave: d.octave, phrases };
}

const MOODS: Tune[] = [
  // "Made of air", the instrument's own: minor, unhurried
  fromDemo("dreamy", "Dreamy", "Made of air", [9, 10]),
  {
    // major, bright, climbing
    id: "joyful",
    name: "Joyful",
    bpm: 104,
    octave: { male: -1, female: 0, child: 0 },
    phrases: [
      [[64, 1], [64, 1], [67, 1], [69, 1], [67, 1.5], [64, 0.5], [62, 2]],
      [[60, 1], [62, 1], [64, 1], [67, 1], [64, 1.5], [62, 0.5], [60, 2]],
      [[69, 1], [69, 1], [72, 1], [69, 1], [67, 1.5], [64, 0.5], [67, 2]],
      [[65, 1], [64, 1], [62, 1], [64, 1], [62, 1], [59, 1], [60, 2]],
    ],
  },
  {
    // minor, slow, falling back home
    id: "somber",
    name: "Somber",
    bpm: 76,
    octave: { male: -1, female: 0, child: 0 },
    phrases: [
      [[57, 1], [60, 1], [64, 1.5], [62, 0.5], [60, 1], [59, 1], [57, 2]],
      [[57, 1], [60, 1], [64, 1], [67, 1], [65, 1.5], [64, 0.5], [64, 2]],
      [[65, 1], [64, 1], [62, 1], [60, 1], [62, 1.5], [60, 0.5], [59, 2]],
      [[57, 1], [59, 1], [60, 1], [62, 1], [64, 1], [59, 1], [57, 2]],
    ],
  },
  {
    // quick, short notes, room for many words
    id: "playful",
    name: "Playful",
    bpm: 120,
    octave: { male: -1, female: 0, child: 0 },
    phrases: [
      [[67, 0.5], [67, 0.5], [64, 0.5], [67, 0.5], [69, 1], [67, 1], [64, 0.5], [62, 0.5], [60, 1], [62, 2]],
      [[60, 0.5], [60, 0.5], [62, 0.5], [64, 0.5], [67, 1], [64, 1], [62, 0.5], [60, 0.5], [62, 1], [64, 2]],
      [[67, 0.5], [67, 0.5], [69, 0.5], [71, 0.5], [72, 1], [71, 1], [69, 0.5], [67, 0.5], [64, 1], [67, 2]],
      [[69, 0.5], [67, 0.5], [64, 0.5], [62, 0.5], [60, 1], [62, 1], [64, 0.5], [62, 0.5], [60, 1], [60, 2]],
    ],
  },
  {
    // a slow waltz, long notes
    id: "gentle",
    name: "Gentle",
    bpm: 96,
    octave: { male: -1, female: 0, child: 0 },
    phrases: [
      [[65, 2], [69, 1], [72, 2], [69, 1], [67, 2], [65, 1], [67, 3]],
      [[65, 2], [69, 1], [72, 2], [74, 1], [72, 2], [69, 1], [67, 3]],
      [[70, 2], [69, 1], [67, 2], [65, 1], [64, 2], [65, 1], [67, 3]],
      [[65, 2], [69, 1], [67, 2], [64, 1], [62, 2], [64, 1], [65, 3]],
    ],
  },
  fromDemo("twinkle", "Twinkle, twinkle", "Twinkle, twinkle", [7, 7]),
];


/** every other demo song as written: one phrase, its own words (a song added to the engine's catalog shows up here) */
const SONGS: Tune[] = [...DEMO_SONGS.filter((d) => !borrowed.has(d.name)).map((d) => ({
  id: `song:${d.name}`,
  name: d.name,
  bpm: d.bpm,
  octave: d.octave,
  phrases: [d.notes.map(([m, b]): [number, number] => [m, b])],
  lyrics: d.lyrics,
  lang: SONG_LANG[d.name],
})), {
    id: SAWT_SAFIR_AL_BULBUL_ID,
    name: "Sawt Safir — Rhythmic Recitation",
    bpm: 108,
    octave: { male: -1, female: 0, child: 0 },
    phrases: [
      [[67, 0.5], [67, 0.5], [69, 0.5], [67, 0.5], [71, 0.5], [69, 0.5], [67, 0.5], [65, 1.5]],
      [[65, 0.5], [67, 0.5], [69, 0.5], [71, 0.5], [69, 0.5], [67, 0.5], [65, 0.5], [62, 1.5]],
      [[69, 0.5], [69, 0.5], [71, 0.5], [69, 0.5], [72, 0.5], [71, 0.5], [69, 0.5], [67, 1.5]],
      [[67, 0.5], [69, 0.5], [71, 0.5], [72, 0.5], [71, 0.5], [69, 0.5], [67, 0.5], [65, 1.5]],
    ],
    lyrics: SAWT_SAFIR_AL_BULBUL_LYRICS,
    lang: "ar",
  }];

export const TUNES: readonly Tune[] = [...MOODS, ...SONGS];

/** each language's name in the menu's headings, in the order the headings come */
const LANG_NAMES: Record<SongLang, string> = {
  en: "English",
  tr: "Turkish",
  es: "Spanish",
  fi: "Finnish",
  ar: "Arabic",
  zh: "Mandarin",
  ja: "Japanese",
  ko: "Korean",
  ru: "Russian",
};

/** The Tune menu: the moods, then the songs under their language's heading. */
export const TUNE_MENU: readonly { tune: Tune; group: string }[] = [
  ...MOODS.map((tune) => ({ tune, group: "Tunes, any words" })),
  ...(Object.keys(LANG_NAMES) as SongLang[]).flatMap((l) => SONGS.filter((t) => t.lang === l).map((tune) => ({ tune, group: `Songs in ${LANG_NAMES[l]}` }))),
];
