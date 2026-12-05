import { expect, test } from "bun:test";
import { parseLyricsMatches } from "../src/song/lrclib.ts";

const track = { id: 1, trackName: "Lantern Room", artistName: "Bell and Reed", albumName: "Field Notes", duration: 187 };

test("prefers plain lyrics and keeps the line and stanza breaks", () => {
  expect(parseLyricsMatches([{
    ...track,
    plainLyrics: "On the windowsill\n\nWe left a light",
    syncedLyrics: "[00:04.00]Other words",
  }])).toEqual([{
    id: 1, title: "Lantern Room", artist: "Bell and Reed", album: "Field Notes", duration: 187,
    lyrics: "On the windowsill\n\nWe left a light",
  }]);
});

test("converts timed-only LRC to lines of text, preserving bracketed lyrics", () => {
  const syncedLyrics = [
    "[ar:Bell and Reed]",
    "[offset:100]",
    "[0:08.00] <0:08.05>On the <00:08.25>windowsill",
    "[00:10]",
    "[00:12.19][Refrain: softly] We left a light",
  ].join("\r\n");
  expect(parseLyricsMatches([{ ...track, plainLyrics: "  ", syncedLyrics }])[0]?.lyrics)
    .toBe("On the windowsill\n\n[Refrain: softly] We left a light");
});

test("places repeated lines from multi-timestamp LRC in song order", () => {
  const syncedLyrics = "[00:08.00][01:12.50]We left a light\n[00:12.19]Across the bay";
  expect(parseLyricsMatches([{ ...track, syncedLyrics }])[0]?.lyrics).toBe("We left a light\nAcross the bay\nWe left a light");
});

test("skips instrumental tracks, empty lyrics and incomplete results", () => {
  expect(parseLyricsMatches([
    { ...track, instrumental: true, plainLyrics: "Instrumental" },
    { ...track, plainLyrics: null, syncedLyrics: "[ti:Lantern Room]\n[01:04.53] " },
    { plainLyrics: "On the windowsill" },
    null,
  ])).toEqual([]);
  expect(() => parseLyricsMatches({ tracks: [] })).toThrow("Expected an array");
});
