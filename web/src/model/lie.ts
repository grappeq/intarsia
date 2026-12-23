// How the material lies: one of 24 ways, a rotation of the first lie in the machine's axes, row by row (a direction v of the material as it
// first lay is rotation x v now), as the core's `StepSide.rotation` has it. This is the page's own copy of the core's arithmetic of lies
// (`crates/inlay-core/src/turn/lie.rs` and `moves.rs`): the six moves of the arrows, composing moves, the turn step to write for a
// change of lie (its fewest moves), the lie a turn step comes to from its own task, and where a point of the first lie lies. Free of the
// window and of the core; `lieCore.test.ts` holds it against the core's own for all 24.

import type { Face, TurnAxis, TurnMove, TurnStep } from "../core/types";
import { coreAngle } from "./slant";

/** A lie: a 3x3 rotation, row by row. */
export type Rot = readonly (readonly number[])[];

/** The first lie: the material as it first lay, as the drawing is drawn on it. */
export const FIRST_LIE: Rot = [
  [1, 0, 0],
  [0, 1, 0],
  [0, 0, 1],
];

/** One move of a turn by hand, as the file writes it. */
export type Move = TurnMove;

type Vec = readonly [number, number, number];

/** `+ 0` makes a -0 a 0: a rotation is compared and written as numbers. */
const clean = (n: number): number => n + 0;

/** The rotation of a move, of directions in the frame of the material as it lies before it: right-handed about the machine's axis. */
export function moveRotation(move: Move): Rot {
  const [c, s] = ({ 90: [0, 1], 180: [-1, 0], 270: [0, -1] } as const)[move.angle];
  const m =
    move.about === "x"
      ? [[1, 0, 0], [0, c, -s], [0, s, c]]
      : move.about === "y"
        ? [[c, 0, s], [0, 1, 0], [-s, 0, c]]
        : [[c, -s, 0], [s, c, 0], [0, 0, 1]];
  return m.map((row) => row.map(clean));
}

/** The lie `change`, a rotation in the machine's axes, done after the lie `lie`. */
export function after(lie: Rot, change: Rot): Rot {
  return change.map((row) => [0, 1, 2].map((j) => clean(row.reduce((sum, v, k) => sum + v * lie[k][j], 0))));
}

/** The material as it lies once `move` is made to it as it lies as `lie`. */
export const moved = (lie: Rot, move: Move): Rot => after(lie, moveRotation(move));

/** The lie that undoes `lie`: its transpose. */
export const inverse = (lie: Rot): Rot => [0, 1, 2].map((i) => [0, 1, 2].map((j) => lie[j][i]));

/** The change that takes the material from lying as `from` to lying as `to`: `after(from, change)` is `to`. */
export const changeTo = (from: Rot, to: Rot): Rot => after(inverse(from), to);

/** Whether two lies are the same. */
export const sameLie = (a: Rot, b: Rot): boolean => a.every((row, i) => row.every((v, j) => v === b[i][j]));

/** Whether `m` is one of the 24 lies: each row and each column one 1 or -1 and the rest 0, turning without mirroring. */
export function isLie(m: unknown): m is Rot {
  if (!Array.isArray(m) || m.length !== 3 || m.some((row) => !Array.isArray(row) || row.length !== 3)) return false;
  const a = m as number[][];
  const one = (v: number[]) => v.every((x) => x === 0 || x === 1 || x === -1) && v.filter((x) => x !== 0).length === 1;
  if (!a.every(one) || ![0, 1, 2].every((j) => one([a[0][j], a[1][j], a[2][j]]))) return false;
  const det =
    a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0]) + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
  return det === 1;
}

/** A text that tells one lie from another, for what is kept while it stays the same. Empty for the first lie. */
export const lieKey = (lie: Rot | null | undefined): string => (lie && !sameLie(lie, FIRST_LIE) ? lie.flat().join(",") : "");

/** Every one of the 24 lies. */
export const ALL_LIES: readonly Rot[] = (() => {
  const nine: Move[] = (["x", "y", "z"] as const).flatMap((about) => ([90, 180, 270] as const).map((angle) => ({ about, angle })));
  const found: Rot[] = [FIRST_LIE];
  for (let at = 0; at < found.length; at++) for (const move of nine) if (!found.some((lie) => sameLie(lie, moved(found[at], move)))) found.push(moved(found[at], move));
  return found;
})();

// ---- The faces

/** The direction each face looks out to, as the material first lay. */
export const OUT: Record<Face, Vec> = { top: [0, 0, 1], bottom: [0, 0, -1], front: [0, -1, 0], right: [1, 0, 0], back: [0, 1, 0], left: [-1, 0, 0] };

/** The six faces in the order the core settles a tie between them by. */
export const FACES: readonly Face[] = ["top", "bottom", "front", "right", "back", "left"];

/** The faces in the core's words, as the material first lay (`Face::words`): what a turn's words and where it ends up name them by. */
export const FACE_WORDS: Record<Face, string> = {
  top: "the face first up",
  bottom: "the face first underneath",
  front: "the front edge",
  right: "the right edge",
  back: "the back edge",
  left: "the left edge",
};

/** A face as a short line names it, without "the": "front edge", "face first underneath". */
export const faceShort = (face: Face): string => FACE_WORDS[face].replace(/^the /, "");

const facing = (d: readonly number[]): Face => FACES.find((face) => OUT[face].every((v, i) => v === clean(d[i])))!;

/** The face of the material as it first lay that faces `d` now, one of the six directions along the machine's axes. */
export const faceAt = (lie: Rot, d: Vec): Face => facing([0, 1, 2].map((j) => d.reduce((sum, v, i) => sum + lie[i][j] * v, 0)));

/** The face of the material as it first lay that is up now. */
export const upOf = (lie: Rot): Face => facing(lie[2]);

/** The face of the material as it first lay that is at the front now. */
export const frontOf = (lie: Rot): Face => facing(lie[1].map((v) => -v));

/** How large the material is as it lies, from its size as it first lay: width, depth, thickness. */
export const sizeLying = (lie: Rot, size: Vec): [number, number, number] => {
  const along = (row: readonly number[]) => Math.abs(row[0]) * size[0] + Math.abs(row[1]) * size[1] + Math.abs(row[2]) * size[2];
  return [along(lie[0]), along(lie[1]), along(lie[2])];
};

/** Whether the material lies with the face first up or the one underneath up, so that no edge is: the lies a drawing is cut on. */
export const standing = (lie: Rot): boolean => lie[2][2] !== 0;

/** Whether the lie swaps X and Y: a quarter spin on the bed, or a quarter turn onto an edge about Z-ward axes. */
export const swapsAxes = (lie: Rot): boolean => lie[0][0] === 0;

/** Whether the drawing, seen from above as the material lies, is a mirror of itself as drawn: true with the face first underneath up. */
export const mirrorsPlan = (lie: Rot): boolean => lie[0][0] * lie[1][1] - lie[0][1] * lie[1][0] < 0;

// ---- Moves and turns

const UP: Vec = [0, 0, 1];
const DOWN: Vec = [0, 0, -1];
const FRONT: Vec = [0, -1, 0];
const BACK: Vec = [0, 1, 0];
const LEFT: Vec = [-1, 0, 0];
const RIGHT: Vec = [1, 0, 0];

const NINE: readonly Move[] = (["x", "y", "z"] as const).flatMap((about) => ([90, 180, 270] as const).map((angle) => ({ about, angle })));

/** The six moves of the arrows, each a quarter turn from how the material lies now. */
export type Arrow = "tipAway" | "tipToward" | "rollLeft" | "rollRight" | "spinLeft" | "spinRight";

/**
 * What each arrow does: tip it away (about X by 270: the front edge comes up), tip it toward you (about X by 90: the back edge),
 * roll it left (about Y by 270: the right edge) and right (about Y by 90: the left edge), spin it a quarter left (about Z by 90,
 * counter-clockwise from above) and a quarter right (about Z by 270).
 */
export const ARROW_MOVES: Record<Arrow, Move> = {
  tipAway: { about: "x", angle: 270 },
  tipToward: { about: "x", angle: 90 },
  rollLeft: { about: "y", angle: 270 },
  rollRight: { about: "y", angle: 90 },
  spinLeft: { about: "z", angle: 90 },
  spinRight: { about: "z", angle: 270 },
};

/** The material as it lies after an arrow is pressed, from how it lies now. */
export const afterArrow = (lie: Rot, arrow: Arrow): Rot => moved(lie, ARROW_MOVES[arrow]);

/** The one move that brings up the face of the material that faces `d` now: tipped or rolled up, for the face underneath turned over about Y. Null for the face up. */
export function bringingUp(d: Vec): Move | null {
  const by = (about: TurnAxis, angle: 90 | 180 | 270): Move => ({ about, angle });
  if (sameVec(d, FRONT)) return by("x", 270);
  if (sameVec(d, BACK)) return by("x", 90);
  if (sameVec(d, RIGHT)) return by("y", 270);
  if (sameVec(d, LEFT)) return by("y", 90);
  if (sameVec(d, DOWN)) return by("y", 180);
  return null;
}

const sameVec = (a: Vec, b: Vec): boolean => a.every((v, i) => v === b[i]);

/**
 * The fewest moves that make the change of lie `change` (the rotation of the material as it lies before into how it lies after, in the
 * machine's axes), in order, as the core writes them (`moves::fewest`): none for no change, one where one move makes it, else two: the
 * move about X or Y that brings up the face that ends up, or for the face underneath the turn over about Y, then a spin about Z.
 */
export function fewestMoves(change: Rot): Move[] {
  if (sameLie(change, FIRST_LIE)) return [];
  const one = NINE.find((move) => sameLie(moveRotation(move), change));
  if (one) return [one];
  const first = bringingUp(OUT[faceAt(change, UP)]);
  if (!first) throw new Error("a change no spin makes brings another face up");
  const spin = changeTo(moved(FIRST_LIE, first), change);
  const then = NINE.find((move) => move.about === "z" && sameLie(moveRotation(move), spin));
  if (!then) throw new Error("once the face that ends up is up, a spin on the bed makes the rest");
  return [first, then];
}

/** How a turn of no change is written, since a turn has one move or more: spun a quarter left and a quarter right again. */
const NO_CHANGE: Move[] = [
  { about: "z", angle: 90 },
  { about: "z", angle: 270 },
];

/**
 * The fields a turn step is written with for the change of lie `change`: its fewest moves, as the core writes them. One move is
 * `about` and `angle` (so a turn over is what it always was), two are `moves`, and no change is a quarter spin left and right again.
 */
export function turnFields(change: Rot): Pick<TurnStep, "about" | "angle" | "moves"> {
  const fewest = fewestMoves(change);
  const moves = fewest.length === 0 ? NO_CHANGE : fewest;
  return moves.length === 1 ? { about: moves[0].about, angle: moves[0].angle } : { moves };
}

/** The moves a turn step holds, in order, from its own task: one move as `about` and `angle`, else `moves`. Empty where it holds none that can be read. */
export function movesOfTask(task: Pick<TurnStep, "about" | "angle" | "moves">): Move[] {
  const known = (move: { about?: unknown; angle?: unknown }): move is Move =>
    (move.about === "x" || move.about === "y" || move.about === "z") && (move.angle === 90 || move.angle === 180 || move.angle === 270);
  if (task.moves !== undefined) return Array.isArray(task.moves) && task.moves.length > 0 && task.moves.every(known) ? task.moves.map((m) => ({ about: m.about, angle: m.angle })) : [];
  return known(task) ? [{ about: task.about, angle: task.angle }] : [];
}

/** The change of lie a turn step comes to from its own moves: the rotation of the material as it lies before it into how it lies after. */
export const changeOfTask = (task: Pick<TurnStep, "about" | "angle" | "moves">): Rot => movesOfTask(task).reduce((lie, move) => moved(lie, move), FIRST_LIE);

/** How a bar on the 4th axis turned to a quarter angle lies against how it first lay: a turn about X. */
export function lieOfAngle(degrees: number): Rot {
  const to = coreAngle(degrees);
  return to === 90 || to === 180 || to === 270 ? moved(FIRST_LIE, { about: "x", angle: to }) : FIRST_LIE;
}

/**
 * How the material lies after a turn step, from how it lay before it: a turn on the 4th axis says the angle it turns to, whatever the
 * bar lay at before; a turn by hand changes how it lay. The one place that reads a turn of either kind: whatever works out how the
 * material lies after the turns asks it.
 */
export const lieAfter = (before: Rot, task: Pick<TurnStep, "about" | "angle" | "moves" | "to">): Rot => (task.to !== undefined ? lieOfAngle(task.to) : after(before, changeOfTask(task)));

/**
 * A text that changes with any change of a turn's moves, for what is asked again when they change. The moves as they are written,
 * so that a turn over about Y is "y180" as it always was.
 */
export function movesKey(task: Pick<TurnStep, "about" | "angle" | "moves" | "to">): string {
  // A turn on the 4th axis: the angle it turns to.
  if (task.to !== undefined) return `to${task.to}`;
  if (task.moves !== undefined) return `[${(task.moves as Move[]).map((m) => `${m?.about}${m?.angle}`).join("+")}]`;
  return `${task.about}${task.angle}`;
}

/** The turn over by 180 about X or Y that a turn step is, as every turn before version 24 was; null for any other turn. */
export function overAbout(task: Pick<TurnStep, "about" | "angle" | "moves">): "x" | "y" | null {
  // By the change it comes to, so that two quarter turns about X are the turn over about X the core writes them as.
  const moves = fewestMoves(changeOfTask(task));
  if (moves.length !== 1) return null;
  const [only] = moves;
  return only.angle === 180 && (only.about === "x" || only.about === "y") ? only.about : null;
}

// ---- Where a point lies

/** Of each axis of the material as it lies (X, Y, Z), the axis of the material as it first lay that it runs along, and whether the same way (1) or end for end (-1). */
const axes = (lie: Rot): [number, number][] => lie.map((row) => {
  const j = row.findIndex((v) => v !== 0);
  return [j < 0 ? 0 : j, row[j < 0 ? 0 : j]];
});

/**
 * Where a point of the material lies once it lies as `lie` (the core's `point_as_lying`): `p` is in the frame of the first lie, X and Y
 * from the material's lower left corner and Z above its bottom, of a material `size` large as it first lay; the answer is X and Y from the
 * lower left corner of the material as it lies and Z above the bottom it lies on. Turned over about Y, `x, y, z` of a material `w` wide and
 * `t` thick lies at `w - x, y, t - z`; spun a quarter on the bed (about Z by 90), at `h - y, x, z`.
 */
export function pointLying(lie: Rot, size: Vec, p: Vec): [number, number, number] {
  const [x, y, z] = axes(lie).map(([j, s]) => (s > 0 ? p[j] : size[j] - p[j]));
  return [x, y, z];
}

/** The inverse of `pointLying`: where a point as the material lies (`q`) is in the first lie, for a material `size` large as it first lay. */
export function pointFirst(lie: Rot, size: Vec, q: Vec): [number, number, number] {
  const p: [number, number, number] = [0, 0, 0];
  axes(lie).forEach(([j, s], i) => {
    p[j] = s > 0 ? q[i] : size[j] - q[i];
  });
  return p;
}

// ---- The page of a face

/** The lie of an edge's page: the one quarter turn from the first lie that brings that edge up (the core's `lie_of`). The top and the bottom have the first lie's. */
export const PAGE_LIE: Record<Face, Rot> = {
  top: FIRST_LIE,
  bottom: FIRST_LIE,
  front: moveRotation(ARROW_MOVES.tipAway),
  back: moveRotation(ARROW_MOVES.tipToward),
  left: moveRotation(ARROW_MOVES.rollRight),
  right: moveRotation(ARROW_MOVES.rollLeft),
};

/**
 * What a shape of `face` (a part's shapes of that face, kept on that face's page) is laid by where the material lies as `lie` with that
 * face up: the lie and the size of the page it is kept on, to lay a point of the page with `pointLying`. For the top and the bottom the
 * page is the drawing's, the first lie's; for an edge the material stood on it, so that the lie of the material is its page's with a
 * spin about Z on the bed. Null where `face` is not the face up, which a step on its shapes is not cut for.
 */
export function pageLaid(face: Face, lie: Rot, size: Vec): { lie: Rot; size: [number, number, number] } | null {
  if (upOf(lie) !== face) return null;
  const page = PAGE_LIE[face];
  return { lie: changeTo(page, lie), size: sizeLying(page, size) };
}
