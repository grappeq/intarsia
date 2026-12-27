// The bar in the chucks' stepped jaws, seen from the side: shapes in mm, the jaws' tips of the first chuck at x 0 and the axis at y 0,
// drawn from the jaw's steps and the stretches the core says the jaws sweep, and where a caliper is held across them. Free of the window.

import type { JawStretch, JawsOnBar } from "../core/types";

export interface Shape {
  x: number;
  y: number;
  width: number;
  height: number;
  kind: "body" | "jaw" | "bar" | "unsaid" | "held" | "off" | "tail";
}

export interface JawPicture {
  viewBox: [number, number, number, number];
  rects: Shape[];
  /** The tailstock's point. */
  paths: { d: string; kind: "body" }[];
  /** What each chuck sweeps as the bar turns, from the tips back, the chuck's body with it: the core's radii. */
  sweeps: string[];
  /** The walls at the jaws' tips and at the tailstock: x of each. */
  walls: number[];
  /** A dimension along x at height y, with its words: in its middle, or starting at `textX`. */
  dims: { x0: number; x1: number; y: number; label: string; textX?: number }[];
  /** Where a caliper is held: a line across the axis at x `at`, `half` to each side, and its reading beside the top end. */
  calipers: { at: number; half: number; label: string }[];
  /** The words' size, mm of the picture. */
  font: number;
}

export interface PictureInput {
  jaws: JawsOnBar;
  /** Half of how far across the side of the bar is that the jaws grip, mm. */
  half: number;
  /** Half of how far across the bar is seen where it lies for the reach shown, mm; left out, `half`. The jaws grip at `half` still. */
  seen?: number;
  /** The material between the jaws (to the tailstock, or out of the jaws): what is drawn of the bar as stock, from x 0. */
  free: number;
  /** Whether `free` is the user's number: else it only draws the bar, dashed, and is not written beside it. */
  said: boolean;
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
  /** A caliper at each stretch of the first chuck's jaws, with what it should read. */
  caliper?: boolean;
}

const BODY = 14;
const TAIL = 26;

/** The jaws' stretches without what stands behind them. */
const jawStretches = (chuck: JawStretch[] | null): (JawStretch & { to: number })[] => (chuck ?? []).filter((s): s is JawStretch & { to: number } => s.to !== null);

/** How far behind their tips the chuck's face is, mm: where what stands behind the jaws begins. */
export const faceDepth = (jaws: JawsOnBar): number => jaws.chuck?.at(-1)?.from ?? 0;

/** One chuck, its jaws' tips at x 0 with the chuck towards -x, or mirrored about `tips` with the chuck towards +x. */
function chuckShapes(input: PictureInput, tips: number, mirrored: boolean): { rects: Shape[]; sweep: string } {
  const { jaws, bodyRadius } = input;
  const long = faceDepth(jaws);
  // From `from` to `to` mm behind the tips, as x.
  const along = (from: number, to: number): [number, number] => (mirrored ? [tips + from, to - from] : [tips - to, to - from]);
  const both = (from: number, to: number, lo: number, hi: number, kind: Shape["kind"]): Shape[] => {
    const [x, width] = along(from, to);
    return hi > lo ? [{ x, width, y: -hi, height: hi - lo, kind }, { x, width, y: lo, height: hi - lo, kind }] : [];
  };
  const [bx, bw] = along(long, long + BODY);
  const rects: Shape[] = [{ x: bx, width: bw, y: -bodyRadius, height: 2 * bodyRadius, kind: "body" }];
  // A step wholly past the axis has nothing from its inner to its outer: `both` draws none.
  for (const s of jaws.steps ?? []) rects.push(...both(s.from, s.to, s.inner, s.outer, "jaw"));
  const x = (from: number) => (mirrored ? tips + from : tips - from);
  // The last stretch is what stands behind the jaws, without end: drawn to the back of the body.
  const sweep = ((mirrored ? jaws.secondChuck : null) ?? jaws.chuck ?? [])
    .map((s, i) => `${i === 0 ? "M" : "L"}${n(x(s.from))} ${n(-s.radius)}L${n(x(s.to ?? long + BODY))} ${n(-s.radius)}`)
    .join("");
  return { rects, sweep };
}

const n = (v: number): number => Math.round(v * 100) / 100;
const to1 = (v: number): string => String(Math.round(v * 10) / 10);

export function jawPicture(input: PictureInput): JawPicture {
  const { jaws, half, free, said, clearance, bodyRadius, farEnd, held, tailstockRadius, chuckOnly, caliper } = input;
  const seen = input.seen ?? half;
  const long = faceDepth(jaws);
  const in_ = jaws.mostIn ?? long;
  const two = !chuckOnly && farEnd === "chuck";
  const tail = !chuckOnly && farEnd === "tailstock" && held;
  const shown = chuckOnly ? 24 : free;
  const first = chuckShapes(input, 0, false);
  const second = two ? chuckShapes(input, shown, true) : null;
  const tallest = Math.max(bodyRadius, half, seen, ...(jaws.chuck ?? []).map((s) => s.radius));
  const top = tallest + 3;
  const left = -(long + BODY + 2);
  const right = two ? shown + long + BODY + 2 : tail ? shown + TAIL + 2 : shown + 2;
  const width = right - left;
  // With a caliper the picture stands in a help card, narrow as a phone and kept low: its numbers are set larger, by whichever of
  // its sides is the longer.
  const font = caliper ? Math.max(width, 2 * tallest) / 20 : width / 30;
  const below = chuckOnly ? 2 : font * 1.8;
  // Past the tips no tool and no collet goes.
  const off: Shape[] = [{ x: left, width: -left, y: -top, height: top + tallest, kind: "off" }];
  if (two) off.push({ x: shown, width: right - shown, y: -top, height: top + tallest, kind: "off" });
  const rects: Shape[] = [
    ...off,
    { x: 0, width: shown, y: -seen, height: 2 * seen, kind: chuckOnly || said ? "bar" : "unsaid" },
    ...first.rects,
    ...(second?.rects ?? []),
    { x: -in_, width: in_, y: -seen, height: 2 * seen, kind: "held" },
    ...(two ? [{ x: shown, width: in_, y: -seen, height: 2 * seen, kind: "held" as const }] : []),
  ];
  const paths: JawPicture["paths"] = [];
  if (tail) {
    paths.push({ d: `M${n(shown)} 0L${n(shown + 6)} -5V5Z`, kind: "body" });
    rects.push({ x: shown + 6, width: TAIL - 6, y: -tailstockRadius, height: 2 * tailstockRadius, kind: "tail" });
  }
  const dims: JawPicture["dims"] = [];
  if (!chuckOnly) {
    if (said) dims.push({ x0: 0, x1: shown, y: tallest + font * 0.9, label: `${to1(shown)} ${two && held ? "between the jaws" : tail ? "jaws to tailstock" : "out of the jaws"}` });
    // Too short to hold its words, which in its middle would lie on the tips' dashed line.
    dims.push({ x0: 0, x1: clearance, y: -(seen + 2), label: to1(clearance), textX: clearance + font * 0.3 });
  }
  const calipers = caliper ? jawStretches(jaws.chuck).flatMap((s, i) => (jaws.readings?.[i] === undefined ? [] : [{ at: n(-(s.from + s.to) / 2), half: n(jaws.readings[i] / 2), label: to1(jaws.readings[i]) }])) : [];
  return {
    viewBox: [n(left), n(-top - (chuckOnly ? 0 : font)), n(width), n(top + tallest + below + (chuckOnly ? 0 : font))],
    rects,
    paths,
    sweeps: [first.sweep, ...(second ? [second.sweep] : [])],
    walls: two || tail ? [0, shown] : [0],
    dims,
    calipers,
    font,
  };
}
