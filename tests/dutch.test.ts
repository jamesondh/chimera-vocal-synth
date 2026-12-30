/**
 * Dutch through the page's path: the wasm calls Speak and Sing make, and the words Speak shows
 * at the mouth.
 */
import { describe, expect, test } from "bun:test";
import { initEngine } from "./harness.ts";

await initEngine();
const { speakPhrases, lyricsToSyllables, planPhrases, planSong, planNoteOn, planNoteOff, tokenizeIpa, MandarinLexicon } = await import("../src/wasm/engine.ts");
const { wordSpans } = await import("../src/ui/words.ts");
const male = { female: 0, child: 0 };

describe("Dutch", () => {
  test("text becomes phrases with Dutch sounds and stress", () => {
    const phrases = speakPhrases("Hallo, hoe gaat het?", "nl");
    expect(phrases.length).toBe(2);
    expect(phrases[1].segments.map((s) => s.ipa).join("")).toBe("huɣathət");
    expect(phrases[1].segments.filter((s) => s.stress === 1).map((s) => s.ipa)).toEqual(["u", "a"]);
    expect(phrases[1].intonation).toBe("question");
  });

  test("a prefix is a schwa and the rest is read as a word", () => {
    expect(speakPhrases("gegeven", "nl")[0].segments.map((s) => s.ipa)).toEqual(["ɣ", "ə", "ɣ", "e", "v", "ə", "n"]);
  });

  test("numbers beside Han characters still use Dutch, including a minus and decimal comma", async () => {
    await new MandarinLexicon().load(new URL("../public/data/mandarin.txt.gz", import.meta.url).href);
    const p = speakPhrases("你好 − 3,05 graden", "nl")[0];
    expect(p.words).toEqual(["你", "好", "min", "drie", "komma", "nul", "vijf", "graden"]);
    expect(p.segments.filter((s) => s.pitch)).toHaveLength(2);
  });

  test("a Dutch vowel pair after 好 keeps its third tone non-final", async () => {
    await new MandarinLexicon().load(new URL("../public/data/mandarin.txt.gz", import.meta.url).href);
    const tone = (tail: string) => speakPhrases("你好" + tail, "nl")[0].segments.filter((s) => s.pitch).at(-1)!.pitch;
    expect(tone(" kat")).not.toEqual(tone(""));
    for (const tail of [" ijs", " koud"]) expect(tone(tail)).toEqual(tone(" kat"));
  });

  test("each word gets its span in the plan", () => {
    const phrases = speakPhrases("De zon schijnt over het water.", "nl");
    const plan = planPhrases(phrases, { body: male, t0: 0, lang: "nl" });
    const words = wordSpans(phrases, plan);
    expect(words.map((w) => w.text)).toEqual(["de", "zon", "schijnt", "over", "het", "water"]);
    expect(words.at(-1)!.t1).toBe(plan.segments.at(-1)!.t1);
    for (let i = 1; i < words.length; i++) expect(words[i].t0).toBeGreaterThanOrEqual(words[i - 1].t1 - 1e-9);
  });

  test("lyrics in NL become Dutch syllables; other scripts still go to their own front ends", () => {
    const syl = lyricsToSyllables("Vader Jacob 빵 дом", "nl");
    expect(syl.map((s) => s.text)).toEqual(["Va", "der", "Ja", "cob", "빵", "дом"]);
    expect(syl[1].wordEnd).toBe(true);
    expect(syl[1].nucleus.ipa).toBe("ə");
  });

  for (const [word, ipa] of [["ei", "ɛi"], ["ou", "ɑu"]]) {
    test(`only the Dutch reader joins ${ipa} into one falling diphthong`, () => {
      const speak = (segments: { ipa: string }[]) => planPhrases([{ segments }], { body: male, lang: "en", t0: 0 }).segments;
      const sing = (nucleus: { ipa: string }) => {
        const syl = { text: word, onset: [], nucleus, coda: [], wordEnd: true, phraseEnd: false };
        const song = planSong([{ syl, midi: 57, beats: 1 }], { body: male, bpm: 120, t0: 0, vibrato: 0 });
        const on = planNoteOn(syl, 57, { body: male, tag: 1, vibrato: 0 });
        return { targets: song.segments.map((s) => s.ipa), on, off: planNoteOff(syl, 57, male) };
      };

      // Explicit JSON from before NL keeps a single unknown segment. Typed IPA has two.
      const raw = speak([{ ipa }]);
      expect(raw).toHaveLength(1);
      expect(raw[0].t1 - raw[0].t0).toBeCloseTo(0.08);
      expect(tokenizeIpa(ipa).map((s) => s.ipa)).toEqual([...ipa]);
      const unmarked = sing({ ipa });
      expect(unmarked.targets).toEqual([ipa]);
      expect(unmarked.off).toHaveLength(0);

      // Saved syllables and live keys carry no language setting.
      const phrases = speakPhrases(word, "nl");
      const planned = speak(phrases[0].segments);
      expect(planned.map((s) => s.ipa)).toEqual([...ipa]);
      const sung = sing(lyricsToSyllables(word, "nl")[0].nucleus);
      expect(sung.targets).toEqual([...ipa]);
      expect(sung.on).toEqual(sing({ ipa: [...ipa][0] }).on);
      expect(sung.off.length).toBeGreaterThan(0);
    });
  }

  test("a misplaced pair mark cannot shift the next word or split a consonant", () => {
    const segments = ["a", "tʃ", "ɑ̠", "iaʊ", "i"].map((ipa) => ({ ipa, wordEnd: true }));
    const phrases = [{ segments: segments.map((s) => ({ ...s, vowelPair: true })) }];
    const options = { body: male, t0: 0 };
    const plan = planPhrases(phrases, options);
    expect(plan).toEqual(planPhrases([{ segments }], options));
    expect(wordSpans(phrases, plan).map((w) => w.text)).toEqual(segments.map((s) => s.ipa));
  });

  test("lyrics are English unless NL is chosen", () => {
    expect(lyricsToSyllables("slaapt gij nog", "en")).toEqual(lyricsToSyllables("slaapt gij nog"));
    expect(lyricsToSyllables("gij", "nl")[0].nucleus.ipa).toBe("ɛi");
  });
});
