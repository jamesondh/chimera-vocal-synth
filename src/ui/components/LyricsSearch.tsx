import { useEffect, useId, useRef, useState, type SubmitEvent } from "react";
import { searchLyrics, type LyricsMatch } from "../../song/lrclib.ts";
import { Chip } from "./Screen.tsx";

type SearchState =
  | { kind: "idle" }
  | { kind: "loading" }
  | { kind: "results"; matches: LyricsMatch[] }
  | { kind: "error"; message: string };

function trackDetails(match: LyricsMatch): string {
  const seconds = Math.round(match.duration);
  const time = seconds > 0 ? `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}` : "";
  return [match.artist, match.album, time].filter(Boolean).join(" · ");
}

export function LyricsSearch({ onImport }: { onImport: (lyrics: string) => void }) {
  const id = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const request = useRef<AbortController | null>(null);
  const [query, setQuery] = useState("");
  const [state, setState] = useState<SearchState>({ kind: "idle" });
  const loading = state.kind === "loading";
  const count = state.kind === "results" ? state.matches.length : 0;

  useEffect(() => () => request.current?.abort(), []);

  const close = () => {
    request.current?.abort();
    request.current = null;
    setQuery("");
    setState({ kind: "idle" });
    dialog.current?.close();
  };

  const search = async (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    const term = query.trim();
    if (!term || request.current) return;
    const pending = new AbortController();
    request.current = pending;
    setState({ kind: "loading" });
    try {
      const result = await searchLyrics(term, pending.signal);
      if (pending.signal.aborted) return;
      if ("retryIn" in result) {
        const seconds = result.retryIn;
        setState({ kind: "error", message: `LRCLIB is busy. Try again in ${seconds} ${seconds === 1 ? "second" : "seconds"}.` });
      } else {
        setState({ kind: "results", matches: result.matches });
      }
    } catch {
      if (!pending.signal.aborted) setState({ kind: "error", message: "Lyrics search is unavailable. Try again in a moment." });
    } finally {
      if (request.current === pending) request.current = null;
    }
  };

  let status = "";
  if (state.kind === "loading") status = "Searching LRCLIB…";
  else if (state.kind === "error") status = state.message;
  else if (state.kind === "results") status = count ? `${count} ${count === 1 ? "match" : "matches"}` : "No lyrics found. Try a different title or artist.";

  return (
    <>
      <Chip
        toggle={false}
        className="lyrics-search-trigger"
        aria-haspopup="dialog"
        onClick={(event) => {
          event.currentTarget.focus({ preventScroll: true });
          dialog.current?.showModal();
          input.current?.focus();
        }}
      >
        Find lyrics
      </Chip>
      <dialog
        className="lyrics-search"
        ref={dialog}
        aria-labelledby={`${id}-title`}
        data-layout="overlay"
        onCancel={(event) => {
          event.preventDefault();
          close();
        }}
        onKeyDown={(event) => event.stopPropagation()}
      >
        <header className="lyrics-search-head">
          <h2 id={`${id}-title`} className="screen-title">Find lyrics</h2>
          <Chip toggle={false} onClick={close}>Close</Chip>
        </header>
        <form className="lyrics-search-form" onSubmit={search}>
          <label htmlFor={`${id}-query`}>Song title or artist</label>
          <input
            id={`${id}-query`}
            ref={input}
            type="text"
            enterKeyHint="search"
            autoComplete="off"
            value={query}
            readOnly={loading}
            onChange={(event) => {
              setQuery(event.target.value);
              setState({ kind: "idle" });
            }}
          />
          <Chip toggle={false} type="submit" className="primary" disabled={!query.trim()} aria-disabled={loading || undefined}>Search</Chip>
        </form>
        <p className="lyrics-search-status" role="status">{status}</p>
        {state.kind === "results" && count > 0 && (
          <ul className="lyrics-search-results" aria-label="Matching songs">
            {state.matches.map((match) => (
              <li key={match.id}>
                <div id={`${id}-match-${match.id}`}>
                  <strong>{match.title}</strong>
                  <span>{trackDetails(match)}</span>
                </div>
                <Chip
                  toggle={false}
                  aria-describedby={`${id}-match-${match.id}`}
                  onClick={() => {
                    onImport(match.lyrics);
                    close();
                  }}
                >
                  Import
                </Chip>
              </li>
            ))}
          </ul>
        )}
        <footer className="lyrics-search-foot">
          <span>Import replaces your current lyrics.</span>
          <a href="https://lrclib.net/" target="_blank" rel="noreferrer">Lyrics from LRCLIB</a>
        </footer>
      </dialog>
    </>
  );
}
