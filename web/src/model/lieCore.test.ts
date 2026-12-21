// The page's own arithmetic of the 24 lies against the core's, where the page's copy of the core is built (`npm run wasm`): the fewest
// moves of a turn for every lie, the lie a turn step comes to, the faces and their words, how large the material lies, and where a
// point of it lies.

import { describe, expect, it } from "vitest";
import type { Face, Project, Step, StepSide, TurnStep } from "../core/types";
import { turnSaid } from "../state/turn";
import { turnInWords, turnLine } from "../state/turnLine";
import { ALL_LIES, FACE_WORDS, FACES, FIRST_LIE, changeOfTask, fewestMoves, frontOf, lieAfter, movesOfTask, overAbout, pointFirst, pointLying, sizeLying, turnFields, upOf, type Move, type Rot } from "./lie";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("the lies of the page against the core's own", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));
  const SIZE = [70, 50, 12] as const;
  const turn = (id: string, fields: Pick<TurnStep, "about" | "angle" | "moves">): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", ...fields } });
  const project = (steps: Step[]): Project => ({ ...read, steps, base: { ...read.base, thickness: SIZE[2] }, design: { ...read.design!, width: SIZE[0], height: SIZE[1], scale: 1, mirror: false } });
  const sidesOf = (steps: Step[]): StepSide[] => JSON.parse(wasm.stepSides(JSON.stringify(project(steps))));
  const rotationOf = (side: StepSide): Rot => side.rotation;
  /** The moves as the core says them, with the words left off. */
  const said = (side: StepSide): Move[] => (side.moves ?? []).map((m) => ({ about: m.about, angle: m.angle }));
  /** The step written for a lie, as the core is given it. */
  const forLie = (lie: Rot, id = "t"): Step => turn(id, turnFields(lie));

  it("has all 24 lies, each once, and the first among them", () => {
    expect(ALL_LIES).toHaveLength(24);
    expect(ALL_LIES.some((lie) => JSON.stringify(lie) === JSON.stringify(FIRST_LIE))).toBe(true);
  });

  it("writes the fewest moves of a turn to every lie as the core does: the moves, the rotation and the file", () => {
    for (const lie of ALL_LIES) {
      const step = forLie(lie);
      const [side] = sidesOf([step]);
      const name = JSON.stringify(lie);
      // The turn is the change of lie it comes to: the core's rotation is the lie asked for.
      expect(rotationOf(side), name).toEqual(lie);
      // Its fewest moves, as the file writes them: the same as the core's.
      expect(said(side), name).toEqual(fewestMoves(lie));
      expect(fewestMoves(lie).length, name).toBeLessThanOrEqual(2);
      // The core writes the step back as the page wrote it, a turn over byte for byte.
      const written = JSON.parse(wasm.projectToFile(JSON.stringify(project([step])))).project.steps[0].task;
      expect(written, name).toEqual(step.task);
    }
  });

  it("writes a turn over about X or Y as it always was, and no change as a quarter spin left and right", () => {
    expect(turnFields(ALL_LIES.find((lie) => JSON.stringify(lie) === JSON.stringify([[-1, 0, 0], [0, 1, 0], [0, 0, -1]]))!)).toEqual({ about: "y", angle: 180 });
    expect(turnFields(ALL_LIES.find((lie) => JSON.stringify(lie) === JSON.stringify([[1, 0, 0], [0, -1, 0], [0, 0, -1]]))!)).toEqual({ about: "x", angle: 180 });
    expect(turnFields(FIRST_LIE)).toEqual({
      moves: [
        { about: "z", angle: 90 },
        { about: "z", angle: 270 },
      ],
    });
    const [side] = sidesOf([forLie(FIRST_LIE)]);
    expect(side.moves).toEqual([]);
    expect(rotationOf(side)).toEqual(FIRST_LIE);
  });

  it("reads the lie a turn step comes to as the core does, whatever the moves it is written in: every pair of moves, from every lie", () => {
    const nine: Move[] = (["x", "y", "z"] as const).flatMap((about) => ([90, 180, 270] as const).map((angle) => ({ about, angle })));
    // Every pair of moves as a step of two moves, one step after another: each step's lie is the one before it changed by the step.
    const pairs = nine.flatMap((a) => nine.map((b) => [a, b] as const));
    const sides = sidesOf(pairs.map(([a, b], i) => turn(`p${i}`, { moves: [a, b] })));
    let before = FIRST_LIE;
    pairs.forEach(([a, b], i) => {
      before = lieAfter(before, { moves: [a, b] });
      expect(rotationOf(sides[i]), JSON.stringify([a, b])).toEqual(before);
      // The moves the core says are the fewest that make the change of lie of the step.
      expect(said(sides[i]), JSON.stringify([a, b])).toEqual(fewestMoves(changeOfTask({ moves: [a, b] })));
    });
    // A step after a lie, the one move from each of the 24 lies: the lie after it from the lie before.
    for (const lie of ALL_LIES) {
      const list = [forLie(lie, "before"), ...nine.map((move, i) => turn(`m${i}`, move))];
      // Each step is a turn made on its own after the one before: the lie is the one before it changed by it, step by step.
      const out = sidesOf(list);
      let lying = lie;
      nine.forEach((move, i) => {
        lying = lieAfter(lying, move);
        expect(rotationOf(out[i + 1]), `${JSON.stringify(lie)} then ${JSON.stringify(move)}`).toEqual(lying);
      });
    }
  });

  it("names the face up and the face at the front, and says where the material ends up, in the core's words for every lie", () => {
    for (const lie of ALL_LIES) {
      const [side] = sidesOf([forLie(lie)]);
      const name = JSON.stringify(lie);
      expect(side.up, name).toBe(upOf(lie));
      expect(side.face, name).toBe(upOf(lie));
      expect(side.front, name).toBe(frontOf(lie));
      const ends = `Up: ${FACE_WORDS[upOf(lie)]}. At the front: ${FACE_WORDS[frontOf(lie)]}.`;
      expect(side.ends, name).toBe(JSON.stringify(lie) === JSON.stringify(FIRST_LIE) ? `The material lies as it lay. ${ends}` : ends);
    }
    // The six names of the faces: each is up, and each at the front, for some lie.
    const faces = new Set<Face>(ALL_LIES.map(upOf));
    expect([...faces].sort()).toEqual([...FACES].sort());
    expect(new Set<Face>(ALL_LIES.map(frontOf)).size).toBe(6);
  });

  it("says the same words as the core in the line of the list: a turn over as it was, any other where it ends up", () => {
    for (const lie of ALL_LIES) {
      const step = forLie(lie);
      const [side] = sidesOf([step]);
      const task = step.task as TurnStep;
      const line = turnLine(task, side);
      if (overAbout(task)) expect(line).toBe(`By hand, about ${overAbout(task)!.toUpperCase()}`);
      else if (JSON.stringify(lie) === JSON.stringify(FIRST_LIE)) expect(line).toBe("By hand, as it first lay");
      // A spin on the bed, the face first up still up: what it did, in the core's words for the move; never "again".
      else if (side.up === "top") expect(line).toBe(`By hand, ${side.moves!.map((m) => m.words.split(":")[0].replace(/^./, (c) => c.toLowerCase())).join(", ")}`);
      else expect(line).toBe(`By hand, ${side.ends!.match(/^Up: the ([^.]*)\./)![1]} up`);
    }
  });

  it("says how large the material lies, and where a point of it lies, as the core's point_as_lying", () => {
    const points: [number, number, number][] = [[10, 20, 3], [0, 0, 0], [70, 50, 12], [33.5, 4.25, 11]];
    for (const lie of ALL_LIES) {
      const [side] = sidesOf([forLie(lie)]);
      const name = JSON.stringify(lie);
      expect(side.size, name).toEqual(sizeLying(lie, SIZE));
      const centre = SIZE.map((n) => n / 2);
      const size = side.size!;
      for (const p of points) {
        // Turned about the middle of the material, then measured from the lower left corner and the bed as it lies.
        const turned = [0, 1, 2].map((i) => size[i] / 2 + [0, 1, 2].reduce((sum, j) => sum + lie[i][j] * (p[j] - centre[j]), 0) + 0);
        const lying = pointLying(lie, SIZE, p);
        lying.forEach((v, i) => expect(v, `${name} ${p}`).toBeCloseTo(turned[i], 9));
        // And back.
        pointFirst(lie, SIZE, lying).forEach((v, i) => expect(v, `${name} ${p} back`).toBeCloseTo(p[i], 9));
      }
    }
  });

  it("reads the lie of a version 24 file's turns, a turn about Z and quarter turns among them, as the core does", () => {
    const quarter: Project = JSON.parse(wasm.projectFromFile(readFileSync(new URL("../../../crates/inlay-core/tests/fixtures/project-v24-quarter-turns.json", import.meta.url), "utf8")));
    const turns = quarter.steps.filter((step) => step.task.type === "turn" && !step.suppressed);
    expect(turns.length).toBeGreaterThan(1);
    expect(quarter.steps.some((step) => (step.task as TurnStep).about === "z")).toBe(true);
    const sides = JSON.parse(wasm.stepSides(JSON.stringify(quarter))) as StepSide[];
    // The lie after each turn that counts: the one before changed by the turn, from the turn's own moves alone.
    let lying = FIRST_LIE;
    for (const step of quarter.steps) {
      if (step.task.type !== "turn" || step.suppressed) continue;
      lying = lieAfter(lying, step.task);
      const side = sides.find((one) => one.stepId === step.id)!;
      expect(side.rotation, step.id).toEqual(lying);
      // Its words are the core's, whatever the turn is: not a turn over's sentence.
      expect(side.moves!.length, step.id).toBeGreaterThan(0);
      expect(movesOfTask(step.task).length, step.id).toBe(1);
    }
  });

  it("reads a turn written as moves, and says it in the core's words, never as a swap of front and back", () => {
    const steps = [turn("t", { moves: [{ about: "x", angle: 270 }, { about: "z", angle: 90 }] })];
    const [side] = sidesOf(steps);
    expect(rotationOf(side)).toEqual(lieAfter(FIRST_LIE, steps[0].task as TurnStep));
    expect(side.moves!.map((m) => m.words)).toEqual(["Tip it away: the front edge comes up.", "Spin it a quarter left: the left edge comes to the front."]);
    expect(turnSaid(steps[0].task as TurnStep, side)).toBe("Tip it away: the front edge comes up. Spin it a quarter left: the left edge comes to the front.");
    expect(turnLine(steps[0].task as TurnStep, side)).toBe("By hand, front edge up");
    expect(turnInWords(steps[0].task as TurnStep, side)).toBe(side.turn);
    expect(side.turn).not.toMatch(/swap/);
  });
});
