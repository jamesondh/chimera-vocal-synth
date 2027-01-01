/**
 * Sing's main button and its videos: singing a tune, singing it into a clip of the face screen, and
 * Live, which records what the player plays from the first note until Stop.
 * It lives here, not in the panel, because a take outlasts the panel's buttons: the browser may still
 * be writing the file when the player opens another tab. A take ends in one of three ways: `keep` it,
 * `drop` it (the player threw it away, or never got to record), or `lose` it and say so.
 */
import { create } from "zustand";
import { engine, RESUME_WAIT_MS } from "../audio/AudioEngine.ts";
import { canRecord, Clip, recording as face } from "../song/record.ts";
import { useStore } from "./store.ts";
import { LIVE_TUNE, onSingNoteOn, playTune, stopSinging, useSing } from "./singing.ts";

/**
 * Where a recording is. Live waits before it: "arming" (the audio starting, the last sound dying
 * away), then "armed" (for the first note). "finishing": stopped, and the browser hasn't handed the
 * file over yet.
 */
export type Take = "idle" | "arming" | "armed" | "recording" | "finishing";

interface TakeState {
  take: Take;
  /** a tune is getting ready (audio starting, the dictionary loading) */
  pending: boolean;
  /** the last finished clip, kept until the next one is finished */
  clip: { file: File; url: string } | null;
  /** what went wrong with the last take, if anything */
  problem: string | null;
}

export const useTake = create<TakeState>(() => ({ take: "idle", pending: false, clip: null, problem: null }));
const set = useTake.setState;
const now = useTake.getState;

/** a live take the system cuts off with less sound than this (s) holds nothing worth keeping */
const WORTH_KEEPING_S = 1;

/** bumped by every start and stop: a start still waiting no longer counts */
let request = 0;
/** bumped by Cancel: a file still being finished isn't offered */
let thrown = 0;
/** notes played since the page loaded: one that comes while Live gets ready makes it wait again */
let notes = 0;

/** what is being recorded: the clip, its file's name, and the audio it listens to, from its clock's time `from` */
interface Recording {
  clip: Clip;
  name: string;
  ctx: AudioContext;
  from: number;
}
let on: Recording | null = null;

/** the face screen's canvas (another one when 2D/3D is toggled) */
const faceCanvas = () => document.querySelector<HTMLCanvasElement>(".screen.left canvas");

/** Ready for a clip: the audio is running (held, its level stays where it was), and the face has left out its readouts. */
async function staged(n: number): Promise<void> {
  await ready();
  if (n !== request) return;
  if (!engine.running) throw new Error("the audio isn't running");
  face.armed = true;
  await new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())));
}

/** The audio, started. Started before, it may have been held since (a phone call): this press resumes it. */
async function ready(): Promise<void> {
  const s = useStore.getState();
  if (s.started) await Promise.race([engine.start().catch(() => {}), new Promise((r) => setTimeout(r, RESUME_WAIT_MS))]);
  else await s.start();
  // it says so itself when it doesn't start
  if (!useStore.getState().started) throw new Error("no audio");
}

/** Let go of the recording, if any: whoever asks ends it. */
function takeOff(): Recording | null {
  const r = on;
  on = null;
  face.armed = false;
  r?.ctx.removeEventListener("statechange", onAudioState);
  return r;
}

/** Stop recording or waiting to, with nothing to offer. A clip already being finished goes on. */
function drop(): void {
  takeOff()?.clip.cancel();
  if (now().take !== "finishing") set({ take: "idle" });
}

function lose(why: unknown): void {
  console.warn("Record video:", why);
  takeOff()?.clip.cancel();
  set({ take: "idle", problem: `The recording failed. ${now().clip ? "Save has the one before it." : "Try again."}` });
}

/** Offer the clip so far (with a word on why it ends where it does, if the player didn't end it). */
function keep(problem: string | null): void {
  const r = takeOff();
  if (!r) return;
  const k = thrown;
  set({ take: "finishing" });
  r.clip.stop(r.name).then(
    (file) => {
      if (thrown !== k) return;
      const before = now().clip;
      if (before) URL.revokeObjectURL(before.url);
      set({ take: "idle", clip: { file, url: URL.createObjectURL(file) }, problem });
    },
    (e) => thrown === k && lose(e),
  );
}

/** Whether the audio a recording listens to is gone: taken by the system, or rebuilt. */
const cutOff = ({ ctx }: Recording) => ctx.state !== "running" || engine.ctx !== ctx;

/** The audio's state changed. News of it coming back can arrive after the take began: that ends nothing. */
const onAudioState = () => {
  if (on && cutOff(on)) finish();
};

/**
 * The recording ends here: Stop, another tab, the tune sung to its end, or the audio gone (the system
 * took it, for a phone call, or it was rebuilt for a slow device). Whichever comes first, the audio
 * itself says whether it was cut off: its event may still be on the way when the player presses Stop.
 */
function finish(): void {
  if (!on) return;
  const { ctx, from, name } = on;
  if (!cutOff(on)) keep(null);
  else if (name === LIVE_NAME && ctx.currentTime - from > WORTH_KEEPING_S) keep("The sound was interrupted, so the video ends there.");
  else lose(`the audio is ${ctx.state}`);
  stopSinging();
}

const LIVE_NAME = "chimera-live";

/** Record from now on; throws if there's no picture or no sound to record. */
function begin(name: string): Recording {
  const audio = engine.recordStream();
  const ctx = engine.ctx;
  if (!ctx || !engine.running || !audio || !faceCanvas()) throw new Error("no picture or sound to record");
  const clip: Clip = new Clip(faceCanvas, audio, () => on?.clip === clip && lose("the recorder stopped by itself"));
  on = { clip, name, ctx, from: ctx.currentTime };
  ctx.addEventListener("statechange", onAudioState);
  face.armed = false;
  set({ take: "recording" });
  return on;
}

/**
 * Sing tune `id`, into a clip if `record`. The clip's life is the tune's run: it starts as the tune
 * is sent (never for a start that was cancelled), is kept when it's sung to the end, and goes when
 * it's stopped from anywhere.
 */
export function sing(id: string, record = false): void {
  const n = ++request;
  drop();
  set({ pending: true, problem: null });
  let mine: Recording | null = null;
  const hooks = !record
    ? {}
    : {
        onStart: () => {
          if (n !== request) throw new Error("cancelled");
          mine = begin(`chimera-${id}`);
        },
        onEnd: () => {
          if (mine && on === mine) finish();
        },
        onStop: () => {
          if (!mine || on !== mine) return;
          if (engine.ctx === mine.ctx) drop();
          else lose("the audio was rebuilt");
        },
      };
  // a clip waits for the last sound (the song this one replaces) to die away, or it opens on its tail
  const settled = async () => {
    await staged(n);
    await engine.quiet();
  };
  const { body, register } = useStore.getState();
  playTune(id, body, record ? settled : ready, hooks, register)
    .then((sung) => {
      if (!sung) throw new Error("the tune didn't start");
      if (n === request) set({ pending: false });
    })
    .catch((e) => {
      // the player's own Stop or next choice isn't a failure, and audio that didn't start says so itself
      if (n !== request) return;
      request++; // whatever it still waits for no longer counts
      set({ pending: false });
      if (record && useStore.getState().started) lose(e);
      else drop();
    });
}

/** Stop the tune, or cancel one getting ready, and its clip. */
export function stop(): void {
  request++;
  set({ pending: false });
  stopSinging(); // its run's onStop drops the clip
  drop();
}

/** Get ready to record the player's own notes: the first one after this starts the clip. */
export async function armLive(): Promise<void> {
  if (now().take !== "idle" || !canRecord()) return;
  const n = ++request;
  stopSinging();
  set({ take: "arming", problem: null });
  try {
    await staged(n);
    // a note played before "Play a note…" sounds and is let go: the clip opens on silence
    for (let tries = 0, heardNotes = -1; heardNotes !== notes; tries++) {
      if (n !== request) return;
      if (tries === 10) throw new Error("the last sound never died away");
      heardNotes = notes;
      stopSinging();
      if (!(await engine.quiet(undefined, undefined, 0.7))) heardNotes = -1;
      if (!engine.running) throw new Error("the audio isn't running");
    }
    if (n !== request) return;
    useSing.getState().setCursor(0);
    set({ take: "armed" });
  } catch (e) {
    if (n !== request) return;
    if (useStore.getState().started) lose(e);
    else drop();
  }
}

/** Stop the live take, and offer it. */
export function finishLive(): void {
  finish();
}

/** Throw the live take away, even one being finished. */
export function cancelLive(): void {
  request++;
  thrown++;
  drop();
  set({ take: "idle" });
}

/** Another tab: a live take ends as Stop ends it, and nothing still getting ready begins (the store stops a tune). */
export function leaveSing(): void {
  request++;
  set({ pending: false });
  if (useSing.getState().tune === LIVE_TUNE) finishLive();
  drop();
}

export const clearProblem = (): void => set({ problem: null });

onSingNoteOn(() => {
  notes++;
  if (now().take !== "armed") return;
  try {
    begin(LIVE_NAME);
  } catch (e) {
    lose(e);
  }
});
