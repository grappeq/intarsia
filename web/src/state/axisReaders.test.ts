// A turn on the 4th axis says the angle it goes to, and whatever works out how the material lies after the turns knows it: the faces a
// list brings up, the part's shapes of them that are asked for and kept, and what is offered over them.

import { describe, expect, it } from "vitest";

import type { Face, Project, Step, TurnStep } from "../core/types";
import { facesAsked, facesBroughtUp } from "../model/facesUp";
import { after, changeOfTask, FIRST_LIE, lieAfter, upOf } from "../model/lie";
import { bottomShapes, pocket, project, topShapes, turn } from "../model/testParts";
import { createUndersideKeeper, faceWanted, withUndersideTrimmed } from "../model/undersides";
import { bringsUp } from "./bringUp";
import { lieAtIndex } from "./turnPanel";

const to = (angle: number, id = `to${angle}`, extra: Partial<Step> = {}): Step => turn(id, { task: { type: "turn", to: angle }, ...extra });
const onAxis = (steps: Step[]): Project => {
  const made = project(steps, topShapes());
  return { ...made, base: { ...made.base, held: "axis" } };
};

describe("how the material lies after a turn on the axis", () => {
  it("is where the angle says, whatever it lay at before", () => {
    const task = (angle: number) => ({ type: "turn", to: angle }) as TurnStep;
    const at90 = lieAfter(FIRST_LIE, task(90));
    expect(upOf(at90)).toBe("back");
    expect(upOf(lieAfter(at90, task(90)))).toBe("back");
    expect(upOf(lieAfter(at90, task(180)))).toBe("bottom");
    expect(upOf(lieAfter(at90, task(270)))).toBe("front");
    expect(lieAfter(at90, task(0))).toEqual(FIRST_LIE);
  });

  it("is a change on the lie before for a turn by hand, as ever", () => {
    const over = { type: "turn", about: "y", angle: 180 } as TurnStep;
    expect(lieAfter(FIRST_LIE, over)).toEqual(after(FIRST_LIE, changeOfTask(over)));
    expect(lieAtIndex([turn(), turn("t2")], 2)).toEqual(FIRST_LIE);
  });
});

describe("the faces a list of turns on the axis brings up", () => {
  it("are those of its angles, each once, a suppressed one not", () => {
    const faces = (steps: Step[]): Face[] => facesBroughtUp(steps);
    expect(faces([to(90)])).toEqual(["back"]);
    expect(faces([to(180)])).toEqual(["bottom"]);
    expect(faces([to(90), to(180), to(270), to(0)])).toEqual(["back", "bottom", "front"]);
    expect(faces([to(90, "a"), to(90, "b")])).toEqual(["back"]);
    expect(faces([to(90, "a", { suppressed: true }), to(0, "b")])).toEqual([]);
    expect(facesAsked(onAxis([to(270)]))).toEqual(["front"]);
  });

  it("have a part's shapes of them wanted, found and kept", async () => {
    const list = onAxis([pocket("a", []), to(180), pocket("b", [])]);
    const model = list.design!.models![0];
    expect(faceWanted(list, model, "bottom")).toBe(true);
    const asked: Face[] = [];
    let current = list;
    const keeper = createUndersideKeeper(async (_model, _p, face) => (asked.push(face), bottomShapes()));
    await Promise.all(keeper(list, (update) => void (current = update(current))));
    expect(asked).toEqual(["bottom"]);
    expect(current.design!.regions.length).toBe(list.design!.regions.length + 3);
    // Kept while the turn brings the face up, and taken out once none does.
    expect(withUndersideTrimmed(current)).toBe(current);
    expect(withUndersideTrimmed({ ...current, steps: [pocket("a", [])] }).design!.regions).toHaveLength(3);
  });

  it("are asked for on an edge at 90 and 270", async () => {
    const asked: Face[] = [];
    const keeper = createUndersideKeeper(async (_model, _p, face) => (asked.push(face), []));
    await Promise.all(keeper(onAxis([to(90), to(270)]), () => undefined));
    expect(asked).toEqual(["back", "front"]);
  });
});

describe("Bring this face up", () => {
  it("is offered on the bed and not on the axis, where a turn goes to an angle", () => {
    expect(bringsUp(project([]))).toBe(true);
    expect(bringsUp(onAxis([]))).toBe(false);
  });
});
