/**
 * Sing's tunes, named for how they sound: melodies anyone's words are fitted to (fit.ts). All are
 * written for this instrument except Twinkle (traditional). Each phrase is one line of lyrics; a song longer than the tune goes round again.
 * Notes are [midi, beats], at the female voice's pitch; `octave` shifts the other bodies, as the
 * demo songs do. Phrases end on a long note: the breath before the next line comes out of it.
 * After the moods come the engine's other demo songs (contributed ones among them), by name and
 * with their own words.
 */
import { DEMO_SONGS, type Lang } from "../wasm/engine.ts";

export interface Tune {
  id: string;
  name: string;
  bpm: number;
  octave: { male: number; female: number; child: number };
  phrases: [number, number][][];
  /** a demo song's own words: choosing it puts them in the lyrics, and Sing sings them a syllable to a note */
  lyrics?: string;
  lang?: Lang;
}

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
const SONGS: Tune[] = DEMO_SONGS.filter((d) => !borrowed.has(d.name)).map((d) => ({
  id: `song:${d.name}`,
  name: d.name,
  bpm: d.bpm,
  octave: d.octave,
  phrases: [d.notes.map(([m, b]): [number, number] => [m, b])],
  lyrics: d.lyrics,
}));

// A standalone ~ carries the preceding vowel onto the next note.
// Store each repeated section once, then lay out the performance in singing order.
const adirVerse: [number, number][] = [
  [60, 1], [62, 1], [62, 2], [60, 1], [62, 1], [62, 2], [64, 1], [65, 1],
  [67, 1], [65, 0.5], [64, 0.5], [64, 2], [62, 2], [60, 1], [65, 1], [65, 1],
  [64, 0.5], [62, 0.5], [60, 1], [69, 1], [65, 1.5], [60, 0.5], [60, 1], [57, 1],
  [58, 1], [62, 1], [60, 1.5], [58, 0.5], [57, 2], [60, 1.5], [60, 0.5], [57, 2],
  [60, 1.5], [60, 0.5], [65, 1.5], [60, 0.5], [60, 1], [65, 1], [67, 1], [65, 1],
  [65, 1], [64, 1], [65, 2],
];
const maozClosing: [number, number][] = [
  [64, 1.5], [65, 0.5], [67, 1.5], [64, 0.5], [62, 1.5], [64, 0.5], [65, 1.5], [65, 0.5],
  [64, 1], [62, 1], [60, 1], [65, 1], [64, 1], [62, 1], [60, 2],
];
const avinuOpening: [number, number][] = [
  [64, 0.5], [68, 0.5], [68, 0.5], [68, 0.5], [69, 0.5], [68, 0.5], [65, 0.5], [64, 2.5],
  [64, 0.5], [68, 0.5], [68, 0.5], [68, 0.5], [69, 0.5], [68, 0.5], [65, 0.5], [64, 2.5],
  [64, 0.5], [68, 0.5], [68, 0.5], [69, 0.5], [68, 0.5], [65, 0.5], [68, 0.5], [68, 0.5],
  [69, 0.5], [68, 0.5], [65, 0.5], [64, 0.5], [68, 0.5], [69, 0.5], [68, 0.5], [65, 0.5],
  [64, 0.5], [62, 0.5], [64, 2.5],
];
const avinuResponse: [number, number][] = [
  [64, 0.5], [69, 1.5], [67, 0.5], [69, 1.5], [67, 0.5], [65, 2.5], [65, 0.5], [67, 0.5],
  [67, 0.5], [65, 0.5], [67, 1], [65, 0.5], [68, 2], [64, 0.5], [69, 1], [67, 0.5],
  [69, 1], [67, 0.5], [67, 0.5], [69, 0.5], [69, 0.5], [68, 0.5], [65, 1], [64, 0.5],
];
const dayenuVerseAndChorus: [number, number][] = [
  [64, 0.5], [67, 0.5], [67, 0.5], [67, 0.5], [67, 0.5], [69, 0.5], [67, 0.5], [65, 0.5],
  [64, 0.5], [67, 0.5], [67, 0.5], [67, 0.5], [67, 0.5], [69, 0.5], [67, 0.5], [65, 0.5],
  [64, 0.5], [67, 0.5], [62, 0.5], [65, 0.5], [64, 0.5], [67, 0.5], [62, 0.5], [65, 0.5],
  [64, 1], [62, 1], [60, 2], [64, 1], [64, 1], [67, 0.5], [65, 1], [62, 0.5],
  [65, 1], [65, 1], [69, 0.5], [67, 1], [64, 0.5], [67, 1], [67, 1], [72, 1],
  [71, 0.5], [71, 0.5], [69, 0.5], [71, 0.5], [72, 2],
];
const gadyaRefrain: [number, number][] = [
  [66, 1], [67, 1], [69, 0.5], [74, 0.5], [71, 0.5], [67, 0.5], [66, 1], [64, 1],
  [62, 1.5],
];
const gadyaPurchase: [number, number][] = [
  [62, 0.5], [64, 0.5], [66, 1], [66, 1], [67, 1], [67, 1], [69, 0.5], [71, 0.5],
  [69, 0.5], [67, 0.5], [66, 1], [62, 1],
];
const gadyaAnimal: [number, number][] = [
  [62, 0.5], [64, 0.5], [66, 1], [66, 1], [67, 1], [67, 1], [69, 0.5], [71, 0.5],
  [69, 0.5], [67, 0.5], [66, 1], [62, 1],
];

const HOLIDAY_SONGS: Tune[] = [
  {
    // https://pjlibrary.org/getmedia/2b8475bc-a478-4503-9c5b-a11eda7fc576/Adir-Hu-FINAL
    id: "passover-adir-hu",
    name: "Adir Hu (Passover)",
    lang: "he",
    bpm: 110,
    lyrics: [
      "אַדִּיר הוּא, אַדִּיר הוּא, יִבְנֶה בֵיתוֹ בְּקָרוֹב. בִּמְהֵרָה ~ ~, בִּמְהֵרָה, בְּיָמֵינוּ בְּקָרוֹב ~.",
      "אֵל בְּנֵה, אֵל בְּנֵה, בְּנֵה בֵיתְךָ בְּקָרוֹב ~.",
      "בָּחוּר הוּא, גָּדוֹל הוּא, יִבְנֶה בֵיתוֹ בְּקָרוֹב. בִּמְהֵרָה ~ ~, בִּמְהֵרָה, בְּיָמֵינוּ בְּקָרוֹב ~.",
      "אֵל בְּנֵה, אֵל בְּנֵה, בְּנֵה בֵיתְךָ בְּקָרוֹב ~.",
    ].join("\n"),
    octave: { male: -1, female: 0, child: 0 },
    phrases: [[
      ...adirVerse,
      ...adirVerse,
    ]],
  },
  {
    // https://hymnary.org/tune/maoz_tsur_hebrew
    id: "hanukkah-maoz-tzur",
    name: "Ma’oz Tzur (Hanukkah)",
    lang: "he",
    bpm: 108,
    lyrics: [
      "מָעוֹז צוּר יְשׁוּעָתִי ~, לְךָ נָאֶה לְשַׁבֵּחַ. תִּכּוֹן בֵּית תְּפִלָּתִי ~, וְשָׁם תּוֹדָה נְזַבֵּחַ ~.",
      "לְעֵת תָּכִין מַטְבֵּחַ, מִצָּר הַמְנַבֵּחַ ~ ~.",
      "אָז אֶגְמוֹר בְּשִׁיר מִזְמוֹר, חֲנֻכַּת הַמִּזְבֵּחַ ~.",
      "אָז אֶגְמוֹר בְּשִׁיר מִזְמוֹר, חֲנֻכַּת הַמִּזְבֵּחַ ~.",
    ].join("\n"),
    octave: { male: -1, female: 0, child: 0 },
    phrases: [[
      [60, 1], [55, 1], [60, 1], [65, 1], [64, 1], [62, 1], [60, 2], [67, 1],
      [69, 1], [62, 1], [64, 0.5], [65, 0.5], [64, 1], [62, 1], [60, 2], [60, 1],
      [55, 1], [60, 1], [65, 1], [64, 1], [62, 1], [60, 2], [67, 1], [69, 1],
      [62, 1], [64, 0.5], [65, 0.5], [64, 1], [62, 1], [60, 2], [67, 1.5], [67, 0.5],
      [69, 1], [71, 1], [72, 2], [67, 2], [72, 1], [71, 1], [69, 1], [67, 1],
      [67, 0.5], [65, 0.5], [64, 0.5], [65, 0.5], [62, 2],
      ...maozClosing,
      ...maozClosing,
    ]],
  },
  {
    // https://playjewishmusic.com/wp-content/uploads/2018/09/Avinu-Malkeinu-traditional-1.pdf
    id: "rosh-hashanah-avinu-malkeinu",
    name: "Avinu Malkeinu (Rosh Hashanah)",
    lang: "he",
    bpm: 104,
    lyrics: [
      "אָבִינוּ מַלְכֵּנוּ ~ ~, חָנֵּנוּ וַעֲנֵנוּ ~, כִּי אֵין בָּנוּ מַעֲשִׂים, כִּי אֵין בָּנוּ מַעֲשִׂים ~ ~ ~ ~ ~.",
      "אָבִינוּ מַלְכֵּנוּ ~ ~, חָנֵּנוּ וַעֲנֵנוּ ~, כִּי אֵין בָּנוּ מַעֲשִׂים, כִּי אֵין בָּנוּ מַעֲשִׂים ~ ~ ~ ~ ~.",
      "עֲשֵׂה עִמָּנוּ צְדָקָה ~ ~ ~,",
      "וָחֶסֶד, עֲשֵׂה עִמָּנוּ צְדָקָה ~ וָחֶסֶד,",
      "וְהוֹשִׁיעֵנוּ ~ ~ ~.",
      "עֲשֵׂה עִמָּנוּ צְדָקָה ~ ~ ~,",
      "וָחֶסֶד, עֲשֵׂה עִמָּנוּ צְדָקָה ~ וָחֶסֶד,",
      "וְהוֹשִׁיעֵנוּ ~ ~ ~.",
    ].join("\n"),
    octave: { male: -1, female: 0, child: 0 },
    phrases: [[
      ...avinuOpening,
      ...avinuOpening,
      ...avinuResponse,
      [68, 0.5], [69, 0.5], [71, 0.5], [69, 0.5], [68, 0.5], [69, 0.5], [71, 2],
      ...avinuResponse,
      [68, 0.5], [69, 0.5], [71, 0.5], [69, 0.5], [68, 0.5], [65, 0.5], [64, 3],
    ]],
  },
  {
    // https://ics.uci.edu/~dhirschb/midi/jewish/dayenu.mid
    id: "passover-dayenu",
    name: "Dayenu (Passover)",
    lang: "he",
    bpm: 114,
    lyrics: [
      "אִלּוּ הוֹצִיא הוֹצִיאָנוּ, אִלּוּ הוֹצִיא הוֹצִיאָנוּ, הוֹצִיאָנוּ מִמִּצְרַיִם, דַּיֵּנוּ. דַּי דַּיֵּנוּ, דַּי דַּיֵּנוּ, דַּי דַּיֵּנוּ, דַּיֵּנוּ דַּיֵּנוּ.",
      "אִלּוּ נָתַן נָתַן לָנוּ, אִלּוּ נָתַן נָתַן לָנוּ, נָתַן לָנוּ אֶת הַשַּׁבָּת, דַּיֵּנוּ. דַּי דַּיֵּנוּ, דַּי דַּיֵּנוּ, דַּי דַּיֵּנוּ, דַּיֵּנוּ דַּיֵּנוּ.",
      "אִלּוּ נָתַן נָתַן לָנוּ, אִלּוּ נָתַן נָתַן לָנוּ, נָתַן לָנוּ אֶת הַתּוֹרָה, דַּיֵּנוּ. דַּי דַּיֵּנוּ, דַּי דַּיֵּנוּ, דַּי דַּיֵּנוּ, דַּיֵּנוּ דַּיֵּנוּ.",
    ].join("\n"),
    octave: { male: -1, female: 0, child: 0 },
    phrases: [[
      ...dayenuVerseAndChorus,
      ...dayenuVerseAndChorus,
      ...dayenuVerseAndChorus,
    ]],
  },
  {
    // https://ics.uci.edu/~dhirschb/midi/jewish/hadgadya.mid
    id: "passover-chad-gadya",
    name: "Chad Gadya (Passover)",
    lang: "he",
    bpm: 85,
    lyrics: [
      "חַד גַּדְיָא ~ ~ ~, חַד גַּדְיָא, דִּזְבַן אַבָּא בִּתְרֵי זוּ ~ ~ ~ זֵי ~, חַד גַּדְיָא ~ ~ ~, חַד גַּדְיָא.",
      "וְאָתָא ~ שׁוּנְרָא וְאָכְלָה ~ לְגַדְיָא ~, דִּזְבַן אַבָּא בִּתְרֵי זוּ ~ ~ ~ זֵי ~, חַד גַּדְיָא ~ ~ ~, חַד גַּדְיָא.",
      "וְאָתָא ~ כַלְבָּא וְנָשַׁךְ ~ לְשׁוּנְרָא ~, דְּאָכְלָה ~ לְגַדְיָא ~, דִּזְבַן אַבָּא בִּתְרֵי זוּ ~ ~ ~ זֵי ~, חַד גַּדְיָא ~ ~ ~, חַד גַּדְיָא.",
    ].join("\n"),
    octave: { male: -1, female: 0, child: 0 },
    phrases: [[
      ...gadyaRefrain,
      ...gadyaPurchase,
      ...gadyaRefrain,
      ...gadyaAnimal,
      ...gadyaPurchase,
      ...gadyaRefrain,
      ...gadyaAnimal,
      [62, 0.5], [64, 0.5], [66, 1], [66, 1], [64, 1], [64, 1], [66, 2],
      ...gadyaPurchase,
      ...gadyaRefrain,
    ]],
  },
];

// Traditional Arabic song, transcribed from https://www.liederkiste.com/embed/Tala_al_badru_alaina.pdf
// Keep the pickup, combine the tied Gs and hold the last syllable through the closing F.
const talaLine: [number, number][] = [
  [65, 0.5], [67, 0.5], [69, 1], [70, 1], [67, 0.5], [69, 0.5], [65, 1], [65, 1],
];
const talaVerse: [number, number][] = [
  ...talaLine,
  [65, 0.5], [67, 0.5], [69, 1], [70, 1], [67, 0.5], [69, 0.5], [69, 2],
  ...talaLine,
  [65, 0.5], [67, 0.5], [69, 0.5], [65, 0.5], [67, 1], [62, 0.5], [67, 1.5], [65, 2],
];
const talaRefrain = `طَلَعَ ٱلْبَدْرُ عَلَيْنَا،
مِنْ ثَنِيَّاتِ ٱلْوَدَاعْ.
وَجَبَ ٱلشُّكْرُ عَلَيْنَا،
مَا دَعَا لِلَّهِ دَاعْ ~.`;
const TALA: Tune = {
  id: "tala-al-badru",
  name: "طلع البدر علينا",
  bpm: 104,
  octave: { male: -1, female: 0, child: 0 },
  lyrics: [
    talaRefrain,
    "أَيُّهَا ٱلْمَبْعُوثُ فِينَا،",
    "جِئْتَ بِالْأَمْرِ ٱلْمُطَاعْ.",
    "جِئْتَ شَرَّفْتَ ٱلْمَدِينَةْ،",
    "مَرْحَبًا يَا خَيْرَ دَاعْ ~.",
    talaRefrain,
  ].join("\n"),
  phrases: [[...talaVerse, ...talaVerse, ...talaVerse]],
};

// Vite supplies locally kept arrangements only to the development app.
declare const __LOCAL_TUNES__: Tune[];
const localTunes = typeof __LOCAL_TUNES__ === "undefined" ? [] : __LOCAL_TUNES__;
export const TUNES: readonly Tune[] = [...MOODS, ...SONGS, TALA, ...HOLIDAY_SONGS, ...localTunes];
