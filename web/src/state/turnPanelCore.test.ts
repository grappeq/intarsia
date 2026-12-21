// What the turn's panel and the list work out, held against the core's own where the page's copy of the core is built (`npm run wasm`):
// the lie before a step, the step an arrow writes, the heading and the file's line of a side on an edge, and what "Bring this face up"
// asks of the core.

import { describe, expect, it } from "vitest";
import type { Face, Nearest, Project, Step, StepSide, TurnStep } from "../core/types";
import { ALL_LIES, ARROW_MOVES, FIRST_LIE, OUT, afterArrow, lieAfter, turnFields, upOf, type Arrow, type Rot } from "../model/lie";
import { bringUp, firstDirection, refusalWords } from "./bringUp";
import { fileSideLines } from "./exportSide";
import { DEFAULT_SETUP, newStep } from "./model";
import { DEFAULT_ORIGIN } from "./origin";
import { sideHeadings } from "./turn";
import { turnLine } from "./turnLine";
import { arrowFields, endsLine, lieAtIndex, lieBefore, movesWords, newTurn, withFields } from "./turnPanel";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("the turn's panel and the list against the core", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));
  const SIZE = [110, 70, 10] as const;
  const project = (steps: Step[]): Project => ({ ...read, steps, base: { ...read.base, thickness: SIZE[2] }, design: { ...read.design!, width: SIZE[0], height: SIZE[1], scale: 1, mirror: false } });
  const sidesOf = (steps: Step[]): StepSide[] => JSON.parse(wasm.stepSides(JSON.stringify(project(steps))));
  const nearestOf = (lie: Rot, d: [number, number, number]): Nearest => JSON.parse(wasm.nearestFace(JSON.stringify(lie), JSON.stringify(d)));
  const turn = (id: string, task: Pick<TurnStep, "about" | "angle" | "moves">): Step => ({ ...newTurn([]), id, name: id, task: { type: "turn", ...task } });
  const ARROWS = Object.keys(ARROW_MOVES) as Arrow[];
  /** A turn step's fields that make the lie `lie` from the first. */
  const fieldsOfLie = (lie: Rot) => turnFields(lie);

  it("knows how the material lies before every step of a list as the core does", () => {
    const steps = [turn("a", { about: "x", angle: 270 }), turn("b", { about: "z", angle: 90 }), turn("c", { about: "y", angle: 180 }), turn("d", { moves: [{ about: "y", angle: 90 }, { about: "z", angle: 270 }] })];
    const sides = sidesOf(steps);
    steps.forEach((step, i) => {
      expect(lieAtIndex(steps, i + 1), step.id).toEqual(sides[i].rotation);
      expect(lieBefore(steps, step.id), step.id).toEqual(i === 0 ? FIRST_LIE : sides[i - 1].rotation);
    });
  });

  it("writes, for each arrow from each of the 24 lies, the turn the core lays to the lie the arrow makes", () => {
    for (const lie of ALL_LIES) {
      for (const arrow of ARROWS) {
        const wanted = afterArrow(lie, arrow);
        // The panel is open on a turn that stands where `before` lies; the arrow is pressed with the material lying as `lie` after it.
        for (const before of ALL_LIES) {
          const fields = arrowFields(before, lie, arrow);
          expect(lieAfter(before, fields), `${JSON.stringify(before)} ${JSON.stringify(lie)} ${arrow}`).toEqual(wanted);
        }
        // And the core lays the step to the same lie.
        const out = sidesOf([turn("set", fieldsOfLie(lie)), withFields(turn("t", { about: "y", angle: 180 }), arrowFields(lie, lie, arrow))]);
        expect(out[1].rotation, `${JSON.stringify(lie)} ${arrow}`).toEqual(wanted);
      }
    }
  }, 120_000);

  it("reads the words of an edge side as the heading and the file's line say them: the core's lie, the core's size", () => {
    const stand = turn("t", { about: "x", angle: 270 });
    const after: Step = { ...newStep("pocket", [0], [], DEFAULT_SETUP), id: "after", name: "after" };
    const steps = [stand, after];
    const sides = sidesOf(steps);
    expect(endsLine(sides[0])).toBe("Up: the front edge. At the front: the face first underneath.");
    expect(movesWords(sides[0])).toEqual(["Tip it away: the front edge comes up."]);
    expect(sides[0].size).toEqual([110, 10, 70]);
    const heads = sideHeadings(steps, sides, "bottom left, top face");
    expect(heads[1]).toEqual({ side: 2, name: "Side 2", lie: "front edge up, face first underneath at the front", size: "110 × 10, 70 tall", origin: "bottom left, top face" });
    const lines = fileSideLines(sides[1], sides, DEFAULT_ORIGIN, 10);
    expect(lines.head).toBe("· side 2 · front edge up · origin bottom left, top face");
    expect(lines.depths).toBe("· depths count on material 70 mm tall");
  });

  it("brings every face of the material up from every lie, by the turn the core gives, and the core says the face is up", () => {
    for (const lie of ALL_LIES) {
      for (const face of Object.keys(OUT) as Face[]) {
        const direction = firstDirection(null, [...OUT[face]]);
        const nearest = nearestOf(lie, direction);
        expect(nearest.face).toBe(face);
        expect(refusalWords(nearest)).toBeNull();
        const steps = [turn("before", fieldsOfLie(lie))];
        const made = bringUp(steps, { kind: "new", index: 1, before: lieAtIndex(steps, 1) }, nearest, "hardwood");
                if ("said" in made) {
          expect(upOf(lie), `${JSON.stringify(lie)} ${face}`).toBe(face);
          continue;
        }
        const out = sidesOf(made.steps);
        expect(out[1].up, `${JSON.stringify(lie)} ${face}`).toBe(face);
      }
    }
  }, 120_000);

  it("refuses a face at a slope, naming the nearest lie and how far off, from the core's own", () => {
    // A face leaning 30 degrees from the right edge toward up.
    const t = (30 * Math.PI) / 180;
    const nearest = nearestOf(FIRST_LIE, [Math.cos(t), 0, Math.sin(t)]);
    expect(nearest.face).toBe("right");
    expect(refusalWords(nearest)).toBe("This face is at 30° to the material: no quarter turn brings it up. Nearest: the right edge up, 30° off.");
  });
  it("says in the list and the panel where a suppressed turn would take the material, as the core's own words for it do", () => {
    const steps: Step[] = [turn("a", { about: "y", angle: 90 }), { ...turn("b", { about: "x", angle: 270 }), suppressed: true }, { ...turn("c", { about: "z", angle: 90 }), suppressed: true }, turn("d", { about: "z", angle: 90 })];
    const sides = sidesOf(steps);
    // The core's lie of a suppressed turn is the lie before it; its words are of where it would take the material.
    expect(sides[1].rotation).toEqual(sides[0].rotation);
    expect(sides[2].rotation).toEqual(sides[0].rotation);
    expect(sides[1].ends).toBe("Up: the front edge. At the front: the right edge.");
    expect(turnLine(steps[1].task as TurnStep, sides[1], true)).toBe("By hand, front edge up");
    expect(turnLine(steps[2].task as TurnStep, sides[2], true)).toBe("By hand, " + sides[2].moves![0].words.split(":")[0].replace(/^./, (c) => c.toLowerCase()));
    // A spin keeps the edge up where it was: it says it spun, not which edge is up.
    expect(turnLine(steps[3].task as TurnStep, sides[3])).toBe("By hand, spin it a quarter left");
  });
});

