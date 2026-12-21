// The picture of a turn's panel: the material drawn as it lies, seen from the front and a little above, with the six arrows round it,
// each a quarter turn from how it lies now. All the arithmetic of the drawing, free of the window and of the core: the panel only paints it.

import type { Face } from "../core/types";
import { ARROW_MOVES, FACES, OUT, type Arrow, type Move, type Rot } from "./lie";

/** Any 3x3 matrix, row by row: a lie, or one in the middle of a turn. */
export type Mat = readonly (readonly number[])[];

/** The picture's own units: the view box, and where the middle of the material is. */
export const VIEW = { w: 320, h: 258, cx: 160, cy: 128 };

/** How far the farthest corner of the material may be from the middle, whatever way it lies: the arrows stand outside this. */
const REACH = 72;

/** The way the picture looks at the material: turned about the vertical, then tipped toward the viewer. */
const YAW = (-25 * Math.PI) / 180;
const PITCH = (28 * Math.PI) / 180;

type Vec = readonly [number, number, number];

/** The size the material is drawn at: its own proportions, but never thinner than a fifth of its longer side, so that an edge can be read. */
export function drawnSize(stock: Vec): [number, number, number] {
  const [w, d, t] = stock;
  const [sw, sd, st] = w > 0 && d > 0 && t > 0 ? [w, d, t] : [2, 1, 0.2];
  return [sw, sd, Math.max(st, 0.2 * Math.max(sw, sd))];
}

/** One face as the picture draws it. */
export interface FaceDrawn {
  face: Face;
  /** The four corners, in the picture's units. */
  points: [number, number][];
  /** Where its letter goes. */
  centre: [number, number];
  /** The letter that tells it from the others: 1 the face first up, U the one underneath, F, B, L, R the edges. */
  mark: string;
  /** How square to the viewer it faces, 0 to 1: a letter on a face seen edge-on is left out. */
  squareness: number;
}

/** The letter each face carries. */
export const FACE_MARKS: Record<Face, string> = { top: "1", bottom: "U", front: "F", back: "B", left: "L", right: "R" };

const mul = (a: Mat, v: Vec): [number, number, number] => [0, 1, 2].map((i) => a[i][0] * v[0] + a[i][1] * v[1] + a[i][2] * v[2]) as [number, number, number];

/** A point of the machine's axes as the viewer sees it: across the page, then how far away (negative is toward the viewer), then up the page. */
function camera(p: Vec): [number, number, number] {
  const x = p[0] * Math.cos(YAW) - p[1] * Math.sin(YAW);
  const y = p[0] * Math.sin(YAW) + p[1] * Math.cos(YAW);
  return [x, y * Math.cos(PITCH) - p[2] * Math.sin(PITCH), y * Math.sin(PITCH) + p[2] * Math.cos(PITCH)];
}

/**
 * The faces of the material that face the viewer when it lies as `rotation` (a direction of the first lie is rotation x direction),
 * as polygons in the picture's units. `stock` is its size as it first lay. At most three show; none is hidden by another.
 */
export function pictureOf(rotation: Mat, stock: Vec): FaceDrawn[] {
  const size = drawnSize(stock);
  const half = Math.hypot(...size) / 2;
  const k = REACH / half;
  const out: FaceDrawn[] = [];
  for (const face of FACES) {
    const n = OUT[face];
    const a = n.findIndex((v) => v !== 0);
    const [b, c] = [0, 1, 2].filter((i) => i !== a);
    const corner = (sb: number, sc: number) => {
      const p: [number, number, number] = [0, 0, 0];
      p[a] = (n[a] * size[a]) / 2;
      p[b] = (sb * size[b]) / 2;
      p[c] = (sc * size[c]) / 2;
      const [x, , z] = camera(mul(rotation, p));
      return [VIEW.cx + x * k, VIEW.cy - z * k] as [number, number];
    };
    const normal = camera(mul(rotation, n));
    // Facing the viewer: its outward direction points toward the viewer, who looks from the front (negative y of the camera).
    if (normal[1] >= -1e-6) continue;
    const points = [corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1)];
    const centre: [number, number] = [points.reduce((s, p) => s + p[0], 0) / 4, points.reduce((s, p) => s + p[1], 0) / 4];
    out.push({ face, points, centre, mark: FACE_MARKS[face], squareness: Math.min(1, -normal[1]) });
  }
  return out;
}

/** The points of a face as an SVG polygon's text. */
export const pointsText = (face: FaceDrawn): string => face.points.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(" ");

/** Whether a face is square enough to the viewer for its letter to be read. */
export const markShown = (face: FaceDrawn): boolean => face.squareness > 0.25;

// ---- The turn of the picture

/** The rotation about a machine axis by any angle, degrees. */
export function rotationAbout(about: Move["about"], degrees: number): Mat {
  const t = (degrees * Math.PI) / 180;
  const [c, s] = [Math.cos(t), Math.sin(t)];
  return about === "x" ? [[1, 0, 0], [0, c, -s], [0, s, c]] : about === "y" ? [[c, 0, s], [0, 1, 0], [-s, 0, c]] : [[c, -s, 0], [s, c, 0], [0, 0, 1]];
}

/** A quarter or a half turn as the shortest way round: 270 is a quarter back. */
const shortest = (angle: Move["angle"]): number => (angle === 270 ? -90 : angle);

/** How long the picture takes to turn, ms. */
export const SWING_MS = 260;

/** How far through a turn the picture is `t` (0 to 1) of the way along in time: slow at both ends. */
export const eased = (t: number): number => (t < 0.5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2);

/** The picture's rotation `t` (0 to 1, time) of the way through the move `move` from the lie `from`. */
export function swung(from: Rot, move: Move, t: number): Mat {
  const turn = rotationAbout(move.about, shortest(move.angle) * eased(Math.min(1, Math.max(0, t))));
  return [0, 1, 2].map((i) => [0, 1, 2].map((j) => turn[i][0] * from[0][j] + turn[i][1] * from[1][j] + turn[i][2] * from[2][j]));
}

// ---- The arrows

/** An arrow as the panel draws it: where it runs, where its name stands, and the name. */
export interface ArrowDrawn {
  arrow: Arrow;
  /** The curve, as an SVG path. */
  path: string;
  /** Where the name stands, and which side of that point it runs to. */
  label: { x: number; y: number; anchor: "start" | "end" };
  /** What a button is called: "Roll left". */
  name: string;
  /** What the picture says of it: "roll left". */
  text: string;
}

/** The six arrows: roll over the top, tip at the right side, spin round the foot. The curves stand outside the material's reach. */
export const ARROWS: readonly ArrowDrawn[] = [
  { arrow: "rollLeft", path: "M150 30 Q110 26 82 50", label: { x: 88, y: 24, anchor: "end" }, name: "Roll left", text: "roll left" },
  { arrow: "rollRight", path: "M170 30 Q210 26 238 50", label: { x: 232, y: 24, anchor: "start" }, name: "Roll right", text: "roll right" },
  { arrow: "tipAway", path: "M282 122 Q290 88 266 64", label: { x: 316, y: 54, anchor: "end" }, name: "Tip away", text: "tip away" },
  { arrow: "tipToward", path: "M282 136 Q290 168 266 190", label: { x: 316, y: 206, anchor: "end" }, name: "Tip toward you", text: "tip toward you" },
  { arrow: "spinLeft", path: "M166 240 Q218 242 248 222", label: { x: 252, y: 252, anchor: "start" }, name: "Spin left", text: "spin ↺" },
  { arrow: "spinRight", path: "M154 240 Q102 242 72 222", label: { x: 68, y: 252, anchor: "end" }, name: "Spin right", text: "spin ↻" },
];

/** The quarter turn each arrow makes, the same as the list of moves keeps: held here so that a panel and a test read one table. */
export const arrowMove = (arrow: Arrow): Move => ARROW_MOVES[arrow];
