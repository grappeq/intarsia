// The bar in the chucks' stepped jaws, seen from the side: shapes in mm, the jaws' tips of the first chuck at x 0 and the axis at y 0,
// drawn from the stretches the core says the jaws sweep and what a caliper reads across them. Free of the window.

import type { JawStretch, JawsOnBar } from "../core/types";

export interface Shape {
  x: number;
  y: number;
  width: number;
  height: number;
  kind: "body" | "jaw" | "bar" | "held" | "off" | "tail";
}

export interface JawPicture {
  viewBox: [number, number, number, number];
  rects: Shape[];
  /** The tailstock's point. */
  paths: { d: string; kind: "body" }[];
  /** The line the housing stays above, over each chuck. */
  sweeps: string[];
  /** The walls at the jaws' tips and at the tailstock: x of each. */
  walls: number[];
  /** A dimension along x at height y, with its words. */
  dims: { x0: number; x1: number; y: number; label: string }[];
  /** The words' size, mm of the picture. */
  font: number;
}

export interface PictureInput {
  jaws: JawsOnBar;
  /** Half of how far across the side of the bar is that the jaws grip, mm. */
  half: number;
  /** How much of the bar is drawn as it shows: the material between the tips, or what sticks out. */
  free: number;
  /** How much is kept off the chucks, mm. */
  clearance: number;
  /** The chuck's body behind the jaws, mm from the axis. */
  bodyRadius: number;
  farEnd: "chuck" | "tailstock" | "none";
  /** The bar's far end is on what the machine has there. */
  held: boolean;
  tailstockRadius: number;
  /** One chuck and a little of the bar, for the picture of a face. */
  chuckOnly?: boolean;
}

const BODY = 14;
const TAIL = 26;

/** The jaws' stretches without what stands behind them. */
const jawStretches = (chuck: JawStretch[] | null): (JawStretch & { to: number })[] => (chuck ?? []).filter((s): s is JawStretch & { to: number } => s.to !== null);

/** How far behind their tips the chuck's face is, mm: where what stands behind the jaws begins. */
export const faceDepth = (jaws: JawsOnBar): number => jaws.chuck?.at(-1)?.from ?? 0;

/** Where the jaws grip from the axis: as the core counts it, not nearer than the face closes. */
const gripAt = (jaws: JawsOnBar, half: number): number => jaws.tickedFor?.at ?? half;

/** One chuck, its jaws' tips at x 0 with the chuck towards -x, or mirrored about `tips` with the chuck towards +x. */
function chuckShapes(input: PictureInput, tips: number, mirrored: boolean): { rects: Shape[]; sweep: string } {
  const { jaws, half, clearance, bodyRadius } = input;
  const long = faceDepth(jaws);
  const g = gripAt(jaws, half);
  // From `from` to `to` mm behind the tips, as x.
  const along = (from: number, to: number): [number, number] => (mirrored ? [tips + from, to - from] : [tips - to, to - from]);
  const both = (from: number, to: number, lo: number, hi: number, kind: Shape["kind"]): Shape[] => {
    const [x, width] = along(from, to);
    return hi > lo ? [{ x, width, y: -hi, height: hi - lo, kind }, { x, width, y: lo, height: hi - lo, kind }] : [];
  };
  const [bx, bw] = along(long, long + BODY);
  const rects: Shape[] = [{ x: bx, width: bw, y: -bodyRadius, height: 2 * bodyRadius, kind: "body" }];
  jawStretches(jaws.chuck).forEach((s, i) => rects.push(...both(s.from, s.to, g, (jaws.readings?.[i] ?? 2 * g) / 2, "jaw")));
  // Reversed, the bar's end stands on a step of the jaw, short of the chuck's face. Its depth into the axis is only drawn.
  if (jaws.mostIn !== null && jaws.mostIn < long) rects.push(...both(jaws.mostIn, long, g * 0.55, g, "jaw"));
  const stretches = jawStretches(jaws.chuck);
  const x = (from: number) => (mirrored ? tips + from : tips - from);
  const sweep = stretches
    .map((s, i) => {
      const y = -(s.radius + clearance);
      // The housing counts as over a stretch from the clearance before it along the bar.
      const start = x(s.from - clearance);
      const end = x(i === stretches.length - 1 ? s.to : s.to - clearance);
      return `${i === 0 ? "M" : "L"}${n(start)} ${n(y)}L${n(end)} ${n(y)}`;
    })
    .join("");
  return { rects, sweep };
}

const n = (v: number): number => Math.round(v * 100) / 100;
const to1 = (v: number): string => String(Math.round(v * 10) / 10);

export function jawPicture(input: PictureInput): JawPicture {
  const { jaws, half, free, clearance, bodyRadius, farEnd, held, tailstockRadius, chuckOnly } = input;
  const long = faceDepth(jaws);
  const in_ = jaws.mostIn ?? long;
  const two = !chuckOnly && farEnd === "chuck";
  const tail = !chuckOnly && farEnd === "tailstock" && held;
  const shown = chuckOnly ? 24 : free;
  const first = chuckShapes(input, 0, false);
  const second = two ? chuckShapes(input, shown, true) : null;
  const barEnd = two ? shown + in_ : shown;
  const stretches = jawStretches(jaws.chuck);
  const tallest = Math.max(bodyRadius, half, ...stretches.map((s) => s.radius + clearance));
  const top = tallest + 3;
  const left = -(long + BODY + 2);
  const right = two ? shown + long + BODY + 2 : tail ? shown + TAIL + 2 : shown + 2;
  const width = right - left;
  const font = width / 30;
  const below = chuckOnly ? 2 : font * 1.8;
  // Past the tips no tool and no collet goes.
  const off: Shape[] = [{ x: left, width: -left, y: -top, height: top + tallest, kind: "off" }];
  if (two) off.push({ x: shown, width: right - shown, y: -top, height: top + tallest, kind: "off" });
  const rects: Shape[] = [
    ...off,
    { x: -in_, width: barEnd + in_, y: -half, height: 2 * half, kind: "bar" },
    ...first.rects,
    ...(second?.rects ?? []),
    { x: -in_, width: in_, y: -half, height: 2 * half, kind: "held" },
    ...(two ? [{ x: shown, width: in_, y: -half, height: 2 * half, kind: "held" as const }] : []),
  ];
  const paths: JawPicture["paths"] = [];
  if (tail) {
    paths.push({ d: `M${n(shown)} 0L${n(shown + 6)} -5V5Z`, kind: "body" });
    rects.push({ x: shown + 6, width: TAIL - 6, y: -tailstockRadius, height: 2 * tailstockRadius, kind: "tail" });
  }
  const dims: JawPicture["dims"] = [];
  if (!chuckOnly) {
    dims.push({ x0: 0, x1: shown, y: tallest + font * 0.9, label: `${to1(shown)} ${two ? "between the tips" : "sticks out"}` });
    dims.push({ x0: 0, x1: clearance, y: -(half + 2), label: to1(clearance) });
  }
  return {
    viewBox: [n(left), n(-top - (chuckOnly ? 0 : font)), n(width), n(top + tallest + below + (chuckOnly ? 0 : font))],
    rects,
    paths,
    sweeps: [first.sweep, ...(second ? [second.sweep] : [])],
    walls: two || tail ? [0, shown] : [0],
    dims,
    font,
  };
}
