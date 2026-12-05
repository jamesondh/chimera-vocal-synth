import { version } from "../../package.json";

export interface LyricsMatch {
  id: number;
  title: string;
  artist: string;
  album: string;
  duration: number;
  lyrics: string;
}

function withoutTimings(lrc: string): string {
  const lines: { time: number; text: string }[] = [];
  let previous = -1;
  for (const line of lrc.split(/\r?\n/)) {
    if (/^\s*\[(?:ar|al|ti|au|by|offset|re|ve|length|la):[^\]]*\]\s*$/i.test(line)) continue;
    // The sticky flag stops at the end of the leading timestamp block.
    const tags = Array.from(line.matchAll(/\s*\[(\d+):(\d{2})(?:[.:](\d+))?\]/gy));
    const last = tags.at(-1);
    const words = last ? line.slice(last.index + last[0].length).trimStart() : line;
    const text = words.replace(/<\d+:\d{2}(?:[.:]\d+)?>/g, "");
    if (!tags.length) {
      lines.push({ time: previous, text });
      continue;
    }
    const times = tags.map(([, minutes, seconds, fraction]) => 60 * Number(minutes) + Number(seconds) + Number(`0.${fraction ?? "0"}`));
    // Multiple timestamps let an LRC file reuse a line later in the song.
    for (const time of times) lines.push({ time, text });
    previous = times[0];
  }
  return lines.sort((a, b) => a.time - b.time).map((line) => line.text).join("\n").trim();
}

export function parseLyricsMatches(data: unknown): LyricsMatch[] {
  if (!Array.isArray(data)) throw new Error("Expected an array of lyrics matches");
  const matches: LyricsMatch[] = [];
  for (const item of data) {
    if (typeof item !== "object" || item === null) continue;
    const { id, trackName, artistName, albumName, duration, instrumental, plainLyrics, syncedLyrics } = item as Record<string, unknown>;
    if (typeof id !== "number" || typeof trackName !== "string" || typeof artistName !== "string" || instrumental === true) continue;
    const plain = typeof plainLyrics === "string" ? plainLyrics.trim() : "";
    const lyrics = plain || (typeof syncedLyrics === "string" ? withoutTimings(syncedLyrics) : "");
    if (!lyrics) continue;
    matches.push({
      id,
      title: trackName,
      artist: artistName,
      album: typeof albumName === "string" ? albumName : "",
      duration: typeof duration === "number" && Number.isFinite(duration) ? duration : 0,
      lyrics,
    });
  }
  return matches;
}

// Keep LRCLIB's backoff in effect even when the search dialog is closed and reopened.
let retryAt = 0;

export async function searchLyrics(query: string, signal: AbortSignal): Promise<{ matches: LyricsMatch[] } | { retryIn: number }> {
  const remaining = retryAt - Date.now();
  if (remaining > 0) return { retryIn: Math.ceil(remaining / 1000) };

  // LRCLIB asks clients to space out requests. Search submits one request at a time.
  await new Promise((resolve) => setTimeout(resolve, 250));
  signal.throwIfAborted();
  const params = new URLSearchParams({ q: query });
  const response = await fetch(`https://lrclib.net/api/search?${params}`, {
    headers: { "Lrclib-Client": `CHIMERA v${version} (https://github.com/jamesondh/chimera-vocal-synth)` },
    signal: AbortSignal.any([signal, AbortSignal.timeout(12_000)]),
  });
  if (response.status === 429 || response.status === 503) {
    const header = response.headers.get("Retry-After")?.trim();
    const seconds = header ? Number(header) : NaN;
    const fallback = response.status === 429 ? 30 : 2;
    const delay = Number.isFinite(seconds) && seconds >= 0 ? seconds : fallback;
    const wait = delay * (1 + 0.25 * Math.random());
    retryAt = Date.now() + wait * 1000;
    return { retryIn: Math.ceil(wait) };
  }
  if (!response.ok) throw new Error(`LRCLIB search failed with status ${response.status}`);
  return { matches: parseLyricsMatches(await response.json()) };
}
