import { expect, test } from "bun:test";
import { initEngine } from "./harness.ts";

await initEngine();
const { EnglishG2P, finnishPhrases, turkishPhrases, lyricsToSyllables, planPhrases } = await import("../src/wasm/engine.ts");
const { wordSpans } = await import("../src/ui/words.ts");
const en = new EnglishG2P();

test("mixed speech keeps word spans, phrase pauses and Arabic questions in every Latin mode", () => {
  for (const read of [en.toPhrases.bind(en), turkishPhrases, finnishPhrases]) {
    const phrases = read("hello שלום، سَلَام؟");
    expect(phrases.map(p => p.pause)).toEqual([0.18, 0.35]);
    expect(phrases[1].intonation).toBe("question");
    expect(phrases[1].segments.map(s => s.ipa).join("")).toBe("salam");
    const plan = planPhrases(phrases, { body: { female: 0, child: 0 }, t0: 0 });
    const words = wordSpans(phrases, plan);
    expect(words.map(w => w.text)).toEqual(["hello", "שלום", "سَلَام"]);
    expect(words.every(w => w.t1 > w.t0)).toBe(true);
  }
});

test("Sing keeps points on their letters and holds before Arabic punctuation", () => {
  for (const lang of ["en", "fi", "tr", "he"] as const) {
    const notes = lyricsToSyllables("שָׁלוֹם ~؛ سَلَام׃", lang);
    expect(notes.map(s => s.text)).toEqual(["שָׁ", "לוֹם", "~", "سَ", "لَام"]);
    expect(notes[1].wordEnd).toBe(true);
    expect(notes[2].melisma).toBe(true);
    expect(notes[2].phraseEnd).toBe(true);
    expect(notes[4].phraseEnd).toBe(true);
    expect(notes[4].nucleus.length).toBeGreaterThan(1);
  }
});

test("tagged readings agree with native script and leave plain Latin alone", () => {
  const phones = (text: string) => en.toPhrases(text)[0].segments;
  expect(phones("@he/Shalom @ar/salām")).toEqual(phones("שלום سلام"));
  expect(phones("@ar/salaam")).toEqual(phones("سَلَام"));
  expect(phones("@ar/ʿayn").map(s => s.ipa).join("")).toBe("ʕajn");
  expect(lyricsToSyllables("@he/shalom @ar/salaam").map(s => s.text)).toEqual(["sha", "lom", "sa", "laam"]);
  expect(lyricsToSyllables("@hello")).toEqual(lyricsToSyllables("hello"));
});

test("Sing elides the marked Arabic article vowel only in connected lyrics", () => {
  const joined = lyricsToSyllables("طَلَعَ ٱلْبَدْرُ");
  expect(joined).toHaveLength(5);
  expect(joined[3].onset.map(p => p.ipa)).toEqual(["l", "b"]);
  expect(lyricsToSyllables("طَلَعَ، ٱلْبَدْرُ")).toHaveLength(6);
  expect(lyricsToSyllables("طَلَعَ الْبَدْرُ")).toHaveLength(6);
});
