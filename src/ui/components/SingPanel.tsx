import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { inPlugin } from "../../audio/pluginBridge.ts";
import { useStore } from "../store.ts";
import { useSing, playTune, stopSinging, soundingSyllable, sungNow, ensureDictionary, LIVE_TUNE, onSingNoteOn } from "../singing.ts";
import { TUNE_MENU } from "../../song/tunes.ts";
import { engine } from "../../audio/AudioEngine.ts";
import { canRecord, Clip, recording as face } from "../../song/record.ts";
import { mouthWords } from "../mouthWords.ts";
import { V } from "../colors.ts";
import { Keys, MidiButton } from "./Keys.tsx";
import { ActionBar, PrimaryButton } from "./ActionBar.tsx";
import { Menu } from "./Controls.tsx";
import { PianoRoll } from "./PianoRoll.tsx";
import { SpectrumView } from "./SpectrumView.tsx";
import { Chip, Screen } from "./Screen.tsx";
import { LangPick } from "./LangPick.tsx";
import { WordsField } from "./WordsField.tsx";
import { EncoderPages } from "./Encoder.tsx";
import { noteName } from "./VoiceControls.tsx";
import type { InfoFn } from "./AnatomyView.tsx";

/** epilarynx narrowing for the singer's ring (measured: +3 to +12 dB at 2.4–3.6 kHz, adult male) */
const RING = 0.85;

/** the syllable being sung now: the tune's, or the one the held key is singing */
function syllableNow(): string | null {
  const s = useSing.getState();
  if (s.playing) return s.syllables[s.at]?.text ?? null;
  return soundingSyllable();
}

/** the syllable being sung, at the mouth */
export const singWords = mouthWords(sungNow, V.green);

/** Sing mode's lines over the face: the note, the syllable, the ring */
export const singInfo: InfoFn = (_m, _f, tele) => {
  const out: string[] = [];
  if (tele && tele.t.voicing > 0.3) out.push(`Note ${noteName(tele.t.f0)} ${tele.t.f0.toFixed(0)} Hz`);
  const syl = syllableNow();
  if (syl) out.push(`Syllable ${syl}`);
  out.push(useStore.getState().artic.epilarynx >= RING - 0.05 ? "Ring on" : "Ring off");
  return out;
};

/** The syllables keep two rows, however many there are: the marked one's row goes to the top when it's out of sight, so the next is in view too. */
function showMarked(list: HTMLElement) {
  const box = list.getBoundingClientRect();
  const mark = list.querySelector(".syl.now, .syl.next")?.getBoundingClientRect();
  if (mark && (mark.top < box.top || mark.bottom > box.bottom)) list.scrollTop += mark.top - box.top;
}

/** The arrow keys, Home and End move the focus along the syllables. */
function moveAlong(e: KeyboardEvent<HTMLElement>) {
  const all = [...e.currentTarget.querySelectorAll<HTMLElement>(".syl")];
  const i = all.indexOf(e.target as HTMLElement);
  const to = { ArrowLeft: i - 1, ArrowRight: i + 1, Home: 0, End: all.length - 1 }[e.key];
  if (i < 0 || to === undefined) return;
  e.preventDefault();
  all[to]?.focus();
}

/** The words to sing, and the syllables they become. */
function Lyrics() {
  const lyrics = useSing((s) => s.lyrics);
  const lang = useSing((s) => s.lang);
  const syllables = useSing((s) => s.syllables);
  const cursor = useSing((s) => s.cursor);
  const demo = useSing((s) => s.playing);
  const sungAt = useSing((s) => s.at);
  const setLyrics = useSing((s) => s.setLyrics);
  const setCursor = useSing((s) => s.setCursor);
  const at = demo ? sungAt : -1;
  const done = demo ? sungAt : cursor;
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => showMarked(list.current!), [demo, done, syllables]);
  useEffect(() => {
    // another width breaks the rows elsewhere (a phone turned on its side)
    const ro = new ResizeObserver(() => showMarked(list.current!));
    ro.observe(list.current!);
    return () => ro.disconnect();
  }, []);
  // one stop for Tab, so Sing is one press past the syllables however many there are: the marked
  // one, or the one with the focus while there is one
  const [focused, setFocused] = useState<number | null>(null);
  const stop = focused ?? Math.min(Math.max(done, 0), syllables.length - 1);
  return (
    <div className="lyrics">
      <WordsField
        value={lyrics}
        onChange={setLyrics}
        lang={lang}
        label="Lyrics to sing"
        placeholder="Type the words to sing"
        title="Sing sings these words to the tune, a line to each of its phrases. Each key sings the next syllable; hold a key while you press the next one to sing legato. A lone “-” between words holds a vowel over several notes; hyphens split a word your way (“ti-ger”)."
      />
      <div className="syl-rows">
        <div ref={list} className="syllables" role="toolbar" onKeyDown={moveAlong} aria-label="Syllables. Each note sings the marked one; choose another to start there.">
          {syllables.map((s, i) => (
            <span key={i} className={`syl-wrap${s.wordEnd ? " word-end" : ""}`}>
              <button
                className={`syl${!demo && i === cursor ? " next" : ""}${i === at ? " now" : ""}${i < done ? " sung" : ""}${s.melisma ? " held" : ""}`}
                tabIndex={i === stop ? 0 : -1}
                onFocus={() => setFocused(i)}
                onBlur={() => setFocused(null)}
                onClick={() => setCursor(i)}
                aria-current={!demo && i === cursor ? "step" : undefined}
                title={s.melisma ? "Held vowel: carries the previous syllable onto this note" : `Sing from “${s.text}”`}
              >
                {s.text}
              </button>
              {s.phraseEnd && (
                <span className="breath-mark" aria-label="breath">
                  ’
                </span>
              )}
            </span>
          ))}
          {!syllables.length && <span className="dim">No words: the keys sing “ah”.</span>}
        </div>
        {/* beside the rows, not at their end: that scrolls out of reach in a long song */}
        <Chip toggle={false} className="to-start" onClick={() => setCursor(0)} disabled={cursor === 0 && !demo} aria-label="From the start" title="From the start">
          <span className="start-icon" aria-hidden="true" />
        </Chip>
      </div>
    </div>
  );
}

/** The language Latin-script words are read in, in Sing and Speak (other scripts are read by their own). */
function LyricsLang() {
  const lang = useSing((s) => s.lang);
  const setLang = useSing((s) => s.setLang);
  const dialect = useSing((s) => s.dialect);
  const setDialect = useSing((s) => s.setDialect);
  return <LangPick value={lang} onChange={setLang} dialect={dialect} onDialectChange={setDialect} />;
}

function SongControls() {
  const source = useStore((s) => s.source);
  const setSource = useStore((s) => s.setSource);
  const epilarynx = useStore((s) => s.artic.epilarynx);
  const setArtic = useStore((s) => s.setArtic);
  const vibrato = useSing((s) => s.vibrato);
  const setVibrato = useSing((s) => s.setVibrato);
  const tempo = useSing((s) => s.tempo);
  const setTempo = useSing((s) => s.setTempo);
  const key = useSing((s) => s.key);
  const setKey = useSing((s) => s.setKey);
  return (
    <EncoderPages
      label="Song voice"
      pages={[
        {
          name: "Song",
          encoders: [
            { label: "Vibrato", value: vibrato, min: 0, max: 80, step: 1, onChange: (v) => setVibrato(Math.round(v)), format: (v) => ({ value: String(Math.round(v)), unit: "cents" }) },
            { label: "Rate", value: source.vibratoRate, min: 3.5, max: 7.5, onChange: (v) => setSource({ vibratoRate: v }), format: (v) => ({ value: v.toFixed(1), unit: "Hz" }) },
            { label: "Breathy", value: source.breathiness, min: 0, max: 1, onChange: (v) => setSource({ breathiness: v }), format: (v) => ({ value: String(Math.round(v * 100)), unit: "%" }) },
            // the singer's ring narrows the tube just above the folds, adding the bright band near 3 kHz
            { label: "Ring", value: epilarynx, min: 0, max: 1, onChange: (v) => setArtic({ epilarynx: v }), format: (v) => ({ value: String(Math.round(v * 100)), unit: "%" }) },
          ],
        },
        // the tune's speed and key, from the next time Sing is pressed (the plugin has no tunes: the host plays)
        ...(inPlugin
          ? []
          : [
              {
                name: "Tune",
                encoders: [
                  { label: "Tempo", value: tempo, min: 0.5, max: 1.5, step: 0.05, onChange: (v: number) => setTempo(Math.round(v * 20) / 20), format: (v: number) => ({ value: String(Math.round(v * 100)), unit: "%" }) },
                  { label: "Key", value: key, min: -12, max: 12, step: 1, onChange: (v: number) => setKey(Math.round(v)), format: (v: number) => ({ value: (v > 0.5 ? "+" : "") + String(Math.round(v)), unit: "semitones" }) },
                ],
              },
            ]),
        {
          name: "Tone",
          encoders: [{ label: "Bright", value: source.brightness, min: 0, max: 1, onChange: (v) => setSource({ brightness: v }), format: (v) => ({ value: String(Math.round(v * 100)), unit: "%" }) }],
        },
      ]}
    />
  );
}

/**
 * Where a recording is. "finishing": stopped, and the browser hasn't handed the file over yet. Live
 * also waits before it: "arming" (the audio starting, the last sound dying away), then "armed" (for
 * the first note).
 */
type Take = "idle" | "arming" | "armed" | "recording" | "finishing";

/** the face screen's canvas (another one when 2D/3D is toggled) */
const faceCanvas = () => document.querySelector<HTMLCanvasElement>(".screen.left canvas");

/** two frames drawn: the face has had time to leave out its readouts */
const redrawn = () => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())));

/**
 * Sing's main button: sing the lyrics to the chosen tune, or stop. A song getting ready (audio
 * starting, the dictionary loading) counts as playing: Stop cancels it, and choosing another tune
 * replaces it. Record video sings it again into a clip of the face screen (Share and Save once it's done).
 * With Live chosen the button is Record video: it waits for the first note of the player's own (the
 * keys here, the computer's or MIDI) and records until Stop.
 */
function SingActions() {
  const start = useStore((s) => s.start);
  const playing = useSing((s) => s.playing);
  const tune = useSing((s) => s.tune);
  const setTune = useSing((s) => s.setTune);
  const [pending, setPending] = useState(false);
  const [take, showTake] = useState<Take>("idle");
  /** `take`, read by notes and presses as they come: a chord's second note comes before the next render */
  const takeNow = useRef<Take>("idle");
  const setTake = (next: Take) => {
    takeNow.current = next;
    showTake(next);
  };
  /** the last finished clip: kept, its chips in place, until the next one is finished */
  const [clip, setClip] = useState<{ file: File; url: string } | null>(null);
  /** the last recording was lost */
  const [failed, setFailed] = useState(false);
  /** bumped by every start and stop: a start still waiting no longer counts */
  const request = useRef(0);
  /** bumped when a take is thrown away: its file, if still being finished, isn't offered */
  const thrown = useRef(0);
  /** the clip recording now, if any (one at a time) */
  const recorder = useRef<Clip | null>(null);
  // the audio must be running: if it failed to start, nothing is planned and the error shows. Started
  // before, it may have been held since (a phone call, a headset gone): this press resumes it
  const ready = async () => {
    await (useStore.getState().started ? engine.start() : start());
    if (!useStore.getState().started) throw new Error("no audio");
  };
  /** nothing records or waits to (a clip being finished goes on) */
  const drop = () => {
    face.armed = false;
    recorder.current?.cancel();
    recorder.current = null;
    if (takeNow.current !== "finishing") setTake("idle");
  };
  const lose = (e: unknown) => {
    console.warn("Record video:", e);
    drop();
    setFailed(true);
  };
  /** record from now on; throws if there's no picture or no sound to record */
  const begin = () => {
    const audio = engine.recordStream();
    if (!engine.running || !audio || !faceCanvas()) throw new Error("no picture or sound to record");
    const c: Clip = new Clip(faceCanvas, audio, () => recorder.current === c && lose("the recorder stopped by itself"));
    recorder.current = c;
    face.armed = false;
    setTake("recording");
    return c;
  };
  /** stop recording, and offer the clip */
  const finish = (name: string) => {
    const c = recorder.current;
    if (!c) return;
    const k = thrown.current;
    recorder.current = null;
    setTake("finishing");
    c.stop(name)
      .then(
        (file) => thrown.current === k && setClip({ file, url: URL.createObjectURL(file) }),
        (e) => {
          if (thrown.current !== k) return;
          console.warn("Record video:", e);
          setFailed(true);
        },
      )
      .finally(() => thrown.current === k && setTake("idle"));
  };
  // the clip's life is the tune's run: it starts as the tune is sent (never for a start that was
  // cancelled), is saved when it's sung to the end, and goes when it's stopped from anywhere
  const sing = (id: string, record = false) => {
    const n = ++request.current;
    setFailed(false);
    drop();
    setPending(true);
    let mine: Clip | null = null;
    const hooks = !record
      ? {}
      : {
          onStart: () => {
            if (n !== request.current) throw new Error("cancelled");
            try {
              mine = begin();
            } catch (e) {
              lose(e);
              throw e;
            }
          },
          onEnd: () => {
            if (mine && recorder.current === mine) finish(`chimera-${id}`);
          },
          onStop: () => {
            if (mine && recorder.current === mine) drop();
          },
        };
    // a clip waits for the last sound (the song this one replaces) to die away, or it opens on its tail
    const go = record ? async () => (await ready(), void (await engine.quiet())) : ready;
    playTune(id, useStore.getState().body, go, hooks, useStore.getState().register)
      .catch(() => {})
      .finally(() => request.current === n && setPending(false));
  };
  const stop = () => {
    request.current++; // the song getting ready, if any, no longer counts
    setPending(false);
    stopSinging(); // its run's onStop drops the clip
    drop();
  };
  const armLive = async () => {
    const n = ++request.current;
    drop();
    stopSinging();
    setFailed(false);
    // the face leaves out its readouts from here, so the first frame has none
    face.armed = true;
    setTake("arming");
    try {
      await ready();
      // a note played before "Play a note…" sounds, then is let go: the clip opens on silence and a clean face
      for (let tries = 0; request.current === n; tries++) {
        stopSinging();
        if (await engine.quiet(undefined, undefined, 0.7)) break;
        if (tries === 9) throw new Error("the last sound never died away");
      }
      await redrawn();
      if (request.current !== n) return;
      if (!engine.running) throw new Error("the audio isn't running");
      useSing.getState().setCursor(0);
      setTake("armed");
    } catch (e) {
      if (request.current !== n) return;
      // audio that didn't start says so itself
      if (useStore.getState().started) lose(e);
      else drop();
    }
  };
  const finishLive = () => {
    stopSinging();
    finish("chimera-live");
  };
  const cancelLive = () => {
    request.current++;
    thrown.current++;
    drop();
    setTake("idle");
  };
  useEffect(
    () =>
      onSingNoteOn(() => {
        if (takeNow.current !== "armed") return;
        try {
          begin();
        } catch (e) {
          lose(e);
        }
      }),
    [],
  );
  // the audio is about to be rebuilt for a slow device, and the clip listens to the old graph: the
  // player's own ends with what it has, and a song cut short is lost
  useEffect(
    () =>
      engine.onRebuilding(() => {
        if (!recorder.current) return;
        if (useSing.getState().tune === LIVE_TUNE) finishLive();
        else lose("the audio was rebuilt");
      }),
    [],
  );
  useEffect(() => () => void (clip && URL.revokeObjectURL(clip.url)), [clip]);
  // leaving Sing: nothing still starting may begin a clip, and one recording goes
  useEffect(() => cancelLive, []);
  const isLive = tune === LIVE_TUNE;
  const recording = take === "recording";
  const press = () => {
    if (!isLive) return playing || pending ? stop() : sing(tune);
    if (takeNow.current === "recording") finishLive();
    else if (takeNow.current === "idle" && canRecord()) void armLive();
  };
  const share = clip && typeof navigator.canShare === "function" && navigator.canShare({ files: [clip.file] });
  /** the chips of the clip before this take: they hold their place, and can't be taken for this one's */
  const older = take !== "idle";
  return (
    <ActionBar
      label="Song"
      onSpace={press}
      above={<Lyrics />}
      error={failed ? `The recording failed. ${clip ? "Save has the one before it." : "Try again."}` : null}
    >
      {isLive ? (
        <PrimaryButton
          className={take === "armed" ? "take armed" : "take"}
          label="Record video"
          icon="breath"
          playing={recording}
          busy={{ idle: null, arming: "Starting…", armed: "Play a note…", recording: null, finishing: "Finishing…" }[take]}
          title={recording ? "Stop and finish the video" : "Records the face into a video from the first note you play"}
          onClick={press}
        />
      ) : (
        <PrimaryButton label="Sing" playing={(!!playing || pending) && !recording} busy={recording ? "Recording…" : null} onClick={press} />
      )}
      {isLive && take !== "idle" ? (
        // in the menu's place, so nothing moves as the player reaches for the keys
        <Chip toggle={false} className="cancel" onClick={cancelLive} title="Throw this recording away">
          Cancel
        </Chip>
      ) : (
        <Menu
          label="Tune"
          icon="note"
          value={tune}
          // Live is there to record: a browser that can't has no use for it
          options={[...(canRecord() ? [{ value: LIVE_TUNE, label: "Live" }] : []), ...TUNE_MENU.map(({ tune: t, group }) => ({ value: t.id, label: t.name, group }))]}
          onChange={(id) => {
            setFailed(false);
            if (id === LIVE_TUNE) stop();
            setTune(id);
            if (id !== LIVE_TUNE && (playing || pending) && !recording) sing(id);
          }}
        />
      )}
      {!isLive && canRecord() && (
        <Chip toggle={false} onClick={() => (recording ? stop() : sing(tune, true))} disabled={take === "finishing"} title="Sing it again and record the face into a video">
          {recording ? "Cancel" : "Record video"}
        </Chip>
      )}
      {clip && share && (
        <Chip toggle={false} tone="amber" disabled={older} onClick={() => void navigator.share({ files: [clip.file] }).catch(() => {})}>
          Share
        </Chip>
      )}
      {clip &&
        (older ? (
          <Chip toggle={false} disabled>
            Save
          </Chip>
        ) : (
          <a className="chip" href={clip.url} download={clip.file.name}>
            Save
          </a>
        ))}
      <LyricsLang />
    </ActionBar>
  );
}

/** Sing mode's right column: the lyrics and the button that sings them, the pitch roll, the spectrum with the ring, the song voice, the keys. */
export function SingRight() {
  // the pronouncing dictionary for the lyrics: here rather than on the mode switch, since the app
  // opens on Sing without one
  useEffect(ensureDictionary, []);
  const ring = useStore((s) => s.artic.epilarynx >= RING - 0.05);
  const next = useSing((s) => (s.playing ? null : (s.syllables[s.cursor]?.text ?? null)));
  return (
    <div className="right right-sing">
      {/* the plugin sings what the host plays: no tunes to sing or record, so the words have a screen */}
      {inPlugin ? (
        <Screen className="s-lyrics" title="Lyrics">
          <Lyrics />
        </Screen>
      ) : (
        <SingActions />
      )}
      <Screen watch className="s-roll" title="Pitch">
        <PianoRoll />
      </Screen>
      <Screen watch className="s-spec" title="Spectrum" sub={ring ? "Ring on" : ""}>
        <SpectrumView ring={ring} />
      </Screen>
      <Screen className="s-voice" title="Voice">
        <SongControls />
      </Screen>
      <Screen className="s-keys" title="Keys" sub={next ? `Next: ${next}` : ""} tools={<MidiButton />}>
        <Keys />
      </Screen>
    </div>
  );
}
