// Turning a part a quarter about the stock's X or Y: another side up, and a
// turn about Z that keeps the part where the rest of the turn puts it. Free of
// the window, the reader and the core, so that it can be tested.
//
// A part lies as its file turned by `Up::stand` (`TURN` here), so that the side
// named is up, then turned by `turn` about Z. Turned a quarter about X or Y it
// lies another way, which is again some side up and some turn about Z: that
// is what is found here. A part turned by an angle that is no quarter turn is
// turned about whichever of its own level edges lies nearest the stock's axis:
// its turn is split into quarters and the rest, and the quarter turn about the
// axis is made between the two, so that the rest stays as it was.

import type { PlacedModel, Up } from "../core/types";
import { stoodSize, tidyTurn } from "./place";
import { TURN, UPS } from "./turn";

/** A turn of space, as the images of the axes x, y and z: its three columns. */
export type Turn3 = [[number, number, number], [number, number, number], [number, number, number]];

const E: [[number, number, number], [number, number, number], [number, number, number]] = [
  [1, 0, 0],
  [0, 1, 0],
  [0, 0, 1],
];

/** The turn that `TURN[up]` makes, as its columns. */
export function standing(up: Up): Turn3 {
  return E.map(([x, y, z]) => {
    const p = TURN[up]({ x, y, z });
    return [p.x + 0, p.y + 0, p.z + 0];
  }) as Turn3;
}

/** A quarter turns about Z, as columns; exact. */
export function aboutZ(quarters: number): Turn3 {
  const q = ((quarters % 4) + 4) % 4;
  const [c, s] = [
    [1, 0],
    [0, 1],
    [-1, 0],
    [0, -1],
  ][q];
  return [
    [c, s, 0],
    [-s, c, 0],
    [0, 0, 1],
  ];
}

/** A quarter turn about the stock's X or Y, the right-handed way for `sign` 1 and back for -1, as columns; exact. */
export function quarterAbout(axis: "x" | "y", sign: 1 | -1): Turn3 {
  // About X by +90°: y goes to z and z to -y. About Y by +90°: z goes to x and x to -z.
  return axis === "x"
    ? [
        [1, 0, 0],
        [0, 0, sign],
        [0, -sign, 0],
      ]
    : [
        [0, 0, -sign],
        [0, 1, 0],
        [sign, 0, 0],
      ];
}

/** `a` after `b`: the turn that makes `b` and then `a`. (Not named `then`: a module with that would be taken for a promise.) */
export function compose(a: Turn3, b: Turn3): Turn3 {
  const apply = (m: Turn3, v: readonly number[]): [number, number, number] => [0, 1, 2].map((i) => m[0][i] * v[0] + m[1][i] * v[1] + m[2][i] * v[2] + 0) as [number, number, number];
  return b.map((column) => apply(a, column)) as Turn3;
}

/** The axis of the file a side names, as a vector. */
function axisOf(up: Up): [number, number, number] {
  const v: [number, number, number] = [0, 0, 0];
  v["xyz".indexOf(up[1])] = up[0] === "+" ? 1 : -1;
  return v;
}

/** A turn split into quarters and what is left, more than half a quarter back and no more than half a quarter on: 90k + r. */
export function splitTurn(degrees: number): { quarters: number; rest: number } {
  let quarters = Math.round(degrees / 90);
  let rest = Math.round((degrees - 90 * quarters) * 1e9) / 1e9 + 0;
  // −45 is taken as the quarter below and 45 on, so that each turn has one split.
  if (rest <= -45) [quarters, rest] = [quarters - 1, rest + 90];
  else if (rest > 45) [quarters, rest] = [quarters + 1, rest - 90];
  return { quarters: quarters + 0, rest };
}

/**
 * The side up and the turn about Z that a part standing `up`, turned `turn`, has once it is turned a quarter about the stock's X or
 * Y: about the edge of its own nearest that axis. Its size along the axes of its file stays; its size as it stands is said anew.
 */
export function turnedAbout(up: Up, turn: number, size: readonly [number, number, number], axis: "x" | "y", sign: 1 | -1): { up: Up; turn: number; size: [number, number, number] } {
  const { quarters, rest } = splitTurn(turn);
  // The part as it lies without the rest of its turn, turned the quarter about the axis.
  const middle = compose(quarterAbout(axis, sign), compose(aboutZ(quarters), standing(up)));
  // The file's axis that this puts up is the side up now.
  const next = UPS.find((side) => {
    const v = axisOf(side);
    const to = [0, 1, 2].map((i) => middle[0][i] * v[0] + middle[1][i] * v[1] + middle[2][i] * v[2]);
    return to[0] === 0 && to[1] === 0 && to[2] === 1;
  })!;
  // What is left of the turn, once it stands so, is a turn about Z: where it takes x is its angle.
  const s = standing(next);
  // The inverse of a turn is its transpose.
  const back = [0, 1, 2].map((i) => [s[0][i], s[1][i], s[2][i]]) as Turn3;
  const left = compose(middle, back);
  const quartersLeft = Math.round(Math.atan2(left[0][1], left[0][0]) / (Math.PI / 2));
  const file = stoodSize(size, up);
  return { up: next, turn: tidyTurn(90 * quartersLeft + rest), size: stoodSize(file, next) };
}

/** The turn of space a part's placing makes of its file: its turn about Z after it is stood with `up` up. Exact for quarter turns. */
export function orientation(up: Up, turn: number): Turn3 {
  const { quarters, rest } = splitTurn(turn);
  const [c, s] = [Math.cos((rest * Math.PI) / 180), Math.sin((rest * Math.PI) / 180)];
  const r: Turn3 = [
    [c, s, 0],
    [-s, c, 0],
    [0, 0, 1],
  ];
  return compose(r, compose(aboutZ(quarters), standing(up)));
}

/** The part as `turnedAbout` turns it: another side up, another turn and its size as it then stands; where it lies is left to the caller. */
export function partTurnedAbout(model: PlacedModel, axis: "x" | "y", sign: 1 | -1): PlacedModel {
  const turned = turnedAbout(model.up, model.turn ?? 0, model.size, axis, sign);
  const { turn: _turn, ...rest } = model;
  return { ...rest, up: turned.up, size: turned.size, ...(turned.turn !== 0 ? { turn: turned.turn } : {}) };
}
