import { V } from "../colors.ts";
import { beam, ring } from "./vector.ts";

/** Schematic from above, anterior at the top. All four inputs are from one
 * frame of the engine's scope. Positions show excursions, not distances. */
export function drawThroat(ctx: CanvasRenderingContext2D, cx: number, cy: number, r: number,
  area: number, folds: number, rim: number, rock: number) {
  ring(ctx, cx, cy, r, V.blue, 1.2);
  ring(ctx, cx, cy, r * 1.07, V.blueDim, 0.8);
  const open = Math.min(0.21, area * 1.17);
  ctx.save();
  ctx.translate(cx, cy);
  ctx.scale(r, r);
  for (const sign of [-1, 1]) {
    ctx.save();
    ctx.scale(sign, 1);
    const vocal = new Path2D();
    vocal.moveTo(0, -0.56);
    vocal.bezierCurveTo(open, -0.34, 1.45 * open, 0.26, 0.35 * open, 0.54);
    vocal.bezierCurveTo(0.35, 0.26, 0.31, -0.24, 0, -0.56);
    beam(ctx, vocal, V.white, 1.2 / r);
    const fold = new Path2D();
    const x = 0.50 - 0.56 * folds;
    fold.moveTo(0.07, -0.63);
    fold.bezierCurveTo(x, -0.34, x, 0.28, 0.21 - 0.13 * folds, 0.56);
    fold.bezierCurveTo(0.61, 0.22, 0.55, -0.42, 0.07, -0.63);
    // As the upper folds approach each other, they cover the primary pair.
    ctx.fillStyle = "#03150c";
    ctx.fill(fold);
    beam(ctx, fold, V.green, 1.65 / r, { hot: true });
    const ary = new Path2D();
    ary.ellipse(0.33 - 0.16 * rock, 0.57 - 0.41 * rock, 0.17, 0.14, 0.6 - rock, 0, 2 * Math.PI);
    ctx.fillStyle = "#1b0c19";
    ctx.fill(ary);
    beam(ctx, ary, V.pink, 1.6 / r);
    const border = new Path2D();
    const width = 0.88 - 0.6 * rim;
    border.moveTo(0, -0.78 + 0.38 * rim);
    border.bezierCurveTo(width * 0.87, -0.8 + 0.31 * rim, width, 0.26, 0.46 - 0.18 * rock, 0.57 - 0.41 * rock);
    beam(ctx, border, V.amber, 1.6 / r);
    ctx.restore();
  }
  ctx.restore();
}
