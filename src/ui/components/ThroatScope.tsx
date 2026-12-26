import { useRef } from "react";
import { engine } from "../../audio/AudioEngine.ts";
import { sameBody } from "../body.ts";
import { TEXT, V } from "../colors.ts";
import { drawThroat } from "../render/throat.ts";
import { beamPts, label, LABEL_MIN, type Pt, seg } from "../render/vector.ts";
import { useStore } from "../store.ts";
import { usePhosphor } from "../usePhosphor.ts";

const names = ["GLOTTIS", "FALSE FOLDS", "INLET RIM", "ARYTENOIDS"];
const colors = [V.white, V.green, V.amber, V.pink];

/** Take one 32 ms exposure, replay it at 1/32 speed, then capture again.
 * Sweeping the live trace at screen rate would alias the different cycles. */
export function ThroatScope() {
  const exposure = useRef<Float32Array | null>(null);
  const elapsed = useRef(0);
  const onset = useRef<number | null>(null);
  const ref = usePhosphor(({ ctx, w, h, dt }) => {
    const t = engine.latest;
    // An unpitched growl can continue after the primary vibration stops.
    const live = t && sameBody(t.body, useStore.getState().body) && t.throat?.some((v, i) => i % 4 !== 0 && v > 0.01) && t.throat;
    if (!live) {
      onset.current = null;
      exposure.current = null;
    } else if (onset.current === null || t.t.clock < onset.current) {
      onset.current = t.t.clock;
    }
    elapsed.current += dt;
    // After a switch, let the previous tissue release and the new exposure
    // fill. Otherwise the first replay can be the last note of the old mode.
    if (live && onset.current !== null && t.t.clock - onset.current >= 0.05 && (!exposure.current || elapsed.current >= 1.024)) {
      exposure.current = live;
      elapsed.current = 0;
    }
    const a = exposure.current;
    const frames = a ? a.length / 4 : 0;
    const frame = Math.floor(frames * elapsed.current / 1.024);
    const r = Math.min(0.2 * w, 0.43 * h);
    if (r < 8) return;
    const value = (k: number) => a ? a[frame * 4 + k] : 0;
    drawThroat(ctx, 1.16 * r, h / 2, r, value(0), value(1), value(2), value(3));
    const left = 2.33 * r + 8, right = w - 12;
    if (right - left < 100) return;
    if (!a) {
      label(ctx, "SING A NOTE", left, h / 2 + 3, { color: TEXT.secondary, size: LABEL_MIN });
      return;
    }
    const width = right - left;
    const band = (h - 8) / 4;
    for (let c = 0; c < 4; c++) {
      const top = 4 + c * band;
      label(ctx, names[c], left, top + LABEL_MIN, { color: colors[c], size: LABEL_MIN });
      const points: Pt[] = [];
      for (let i = 0; i < frames; i++) {
        const y = Math.min(1, a[4 * i + c] * (c === 0 ? 4 : 1));
        points.push([left + width * i / (frames - 1), top + band - 3 - Math.max(1, band - 19) * y]);
      }
      beamPts(ctx, points, colors[c], 1.25);
    }
    const cursor = left + width * frame / (frames - 1);
    seg(ctx, cursor, 4, cursor, h - 4, V.white, 1, { alpha: 0.5, dash: [2, 3] });
  });
  return <canvas ref={ref} className="instrument-canvas" aria-label="Slow replay of glottal opening and false fold, inlet rim and arytenoid movement" role="img" />;
}
