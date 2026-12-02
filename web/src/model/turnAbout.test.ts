// Turning a part a quarter about the stock's X or Y: for every side up and every quarter of turn about Z, and a turn that is no
// quarter, the side up and the turn found give the part as a rigid quarter turn puts it.

import { describe, expect, it } from "vitest";
import type { PlacedModel, Up } from "../core/types";
import { stoodSize } from "./place";
import { UPS } from "./turn";
import { aboutZ, compose, orientation, partTurnedAbout, quarterAbout, splitTurn, standing, turnedAbout, type Turn3 } from "./turnAbout";

const near = (a: Turn3, b: Turn3) => a.every((column, i) => column.every((v, k) => Math.abs(v - b[i][k]) < 1e-9));
/** Where a turn takes a vector. */
const apply = (m: Turn3, v: readonly number[]) => [0, 1, 2].map((i) => m[0][i] * v[0] + m[1][i] * v[1] + m[2][i] * v[2] + 0);
const SIZE: [number, number, number] = [40, 20, 6];

describe("the turns", () => {
  it("about X by a quarter the right-handed way take y to z, and about Y take z to x", () => {
    expect(apply(quarterAbout("x", 1), [0, 1, 0])).toEqual([0, 0, 1]);
    expect(apply(quarterAbout("x", 1), [0, 0, 1])).toEqual([0, -1, 0]);
    expect(apply(quarterAbout("x", -1), [0, 0, 1])).toEqual([0, 1, 0]);
    expect(apply(quarterAbout("y", 1), [0, 0, 1])).toEqual([1, 0, 0]);
    expect(apply(quarterAbout("y", 1), [1, 0, 0])).toEqual([0, 0, -1]);
    expect(apply(quarterAbout("y", -1), [0, 0, 1])).toEqual([-1, 0, 0]);
    expect(apply(aboutZ(1), [1, 0, 0])).toEqual([0, 1, 0]);
  });

  it("standing with a side up takes that axis of the file up, for every side", () => {
    for (const up of UPS) {
      const axis = [0, 0, 0];
      axis["xyz".indexOf(up[1])] = up[0] === "+" ? 1 : -1;
      expect(apply(standing(up), axis), up).toEqual([0, 0, 1]);
    }
  });

  it("split a turn into quarters and a rest more than −45° and no more than 45°", () => {
    expect(splitTurn(0)).toEqual({ quarters: 0, rest: 0 });
    expect(splitTurn(90)).toEqual({ quarters: 1, rest: 0 });
    expect(splitTurn(-90)).toEqual({ quarters: -1, rest: 0 });
    expect(splitTurn(180)).toEqual({ quarters: 2, rest: 0 });
    expect(splitTurn(30)).toEqual({ quarters: 0, rest: 30 });
    expect(splitTurn(45)).toEqual({ quarters: 0, rest: 45 });
    expect(splitTurn(-45)).toEqual({ quarters: -1, rest: 45 });
    expect(splitTurn(120)).toEqual({ quarters: 1, rest: 30 });
    expect(splitTurn(-150)).toEqual({ quarters: -2, rest: 30 });
  });
});

describe("a part turned a quarter about X or Y", () => {
  const turns = [0, 90, 180, -90, 30, -120];
  const ways: ["x" | "y", 1 | -1][] = [
    ["x", 1],
    ["x", -1],
    ["y", 1],
    ["y", -1],
  ];

  it("lies as the rigid quarter turn puts it, for each side up, each turn about Z and one that is no quarter", () => {
    for (const up of UPS) {
      for (const turn of turns) {
        for (const [axis, sign] of ways) {
          const after = turnedAbout(up, turn, SIZE, axis, sign);
          const { quarters, rest } = splitTurn(turn);
          // The brief's rule: Rz(r) · R(axis) · Rz(90k) · S(up).
          const wanted = compose(orientation("+z", rest), compose(quarterAbout(axis, sign), compose(aboutZ(quarters), standing(up))));
          expect(near(orientation(after.up, after.turn), wanted), `${up} ${turn} ${axis} ${sign}`).toBe(true);
          // Where the turn is a quarter turn, that is the stock's own axis.
          if (rest === 0) expect(near(orientation(after.up, after.turn), compose(quarterAbout(axis, sign), orientation(up, turn))), `${up} ${turn} ${axis} ${sign}`).toBe(true);
          // The part keeps its size along its file's axes, and has it anew as it stands.
          expect(after.size).toEqual(stoodSize(stoodSize(SIZE, up), after.up));
          // What is left of the turn is kept.
          expect(splitTurn(after.turn).rest).toBe(rest);
        }
      }
    }
  });

  it("comes back to where it was after four turns the same way, and after one each way", () => {
    for (const up of UPS) {
      for (const turn of turns) {
        for (const [axis, sign] of ways) {
          let now = { up: up as Up, turn, size: SIZE };
          for (let i = 0; i < 4; i++) now = turnedAbout(now.up, now.turn, now.size, axis, sign);
          expect([now.up, now.turn, now.size], `${up} ${turn} ${axis} ${sign}`).toEqual([up, turn, SIZE]);
          const there = turnedAbout(up, turn, SIZE, axis, sign);
          const back = turnedAbout(there.up, there.turn, there.size, axis, sign === 1 ? -1 : 1);
          expect([back.up, back.turn, back.size], `${up} ${turn} ${axis} ${sign}`).toEqual([up, turn, SIZE]);
        }
      }
    }
  });

  it("sends the file's axes where the turn says: a part lying flat, top up, turned about X the right-handed way has its back up", () => {
    const after = turnedAbout("+z", 0, SIZE, "x", 1);
    // The file's +Y, which was the back, is up now; its +Z, the top, faces the front.
    expect(after).toEqual({ up: "+y", turn: 0, size: [40, 6, 20] });
    expect(apply(orientation(after.up, after.turn), [0, 0, 1])).toEqual([0, -1, 0]);
    // About Y, the top goes to the right: the file's −X is up.
    const aside = turnedAbout("+z", 0, SIZE, "y", 1);
    expect(apply(orientation(aside.up, aside.turn), [0, 0, 1])).toEqual([1, 0, 0]);
    expect(aside.size).toEqual([6, 20, 40]);
  });

  it("keeps everything else of the placed part, and leaves a turn of none unwritten", () => {
    const part: PlacedModel = { id: 3, fingerprint: "a".repeat(64), name: "bracket.step", body: 1, up: "+z", at: [10, 20], lift: 2, size: SIZE };
    const turned = partTurnedAbout(part, "x", 1);
    expect(turned).toEqual({ id: 3, fingerprint: "a".repeat(64), name: "bracket.step", body: 1, up: "+y", at: [10, 20], lift: 2, size: [40, 6, 20] });
    expect("turn" in turned).toBe(false);
    expect(partTurnedAbout({ ...part, up: "+x" }, "x", 1).turn).toBeDefined();
  });
});
