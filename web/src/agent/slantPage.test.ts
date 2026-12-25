// The small things of a slant: where an agent's step on a slant's shapes goes, the thickness its missing line is worked out with, and the
// short lines the page says where a view or a count has no slant in it.

import { describe, expect, it, vi } from "vitest";
import type { Design, Project, Step, StepSide } from "../core/types";
import { commitNumber, entryKind, NOT_TAKEN } from "../components/numberEntry";
import { slantDrawn } from "../model/axisView";
import { notComparedWords } from "../model/lookViews";
import { coreAngle } from "../model/slant";
import { unreachedMark, unreachedShort, unreachedTotal } from "../model/unreachedRows";
import { TURN_TO } from "../state/axisTurnPanel";
import { fmt } from "../state/model";
import { placeNewStep, unreachedAs } from "./otherSide";
import { thicknessSaid } from "./slant";

vi.mock("../core/client", () => ({ core: {} }));

const step = (id: string, to?: number) => ({ id, name: id, regionIds: [], task: to === undefined ? { type: "drill" } : { type: "turn", to } }) as unknown as Step;
const steps = [step("first"), step("to30", 30), step("on30"), step("to90", 90), step("on90")];
const side = (stepId: string, n: number, angle: number, size?: number[]) =>
  ({ stepId, side: n, sideName: `side ${n}`, stretch: n - 1, angle, face: angle === 30 ? null : angle === 90 ? "back" : "top", rotation: angle === 30 ? [[1, 0, 0], [0, 0.866, -0.5], [0, 0.5, 0.866]] : [[1, 0, 0], [0, 1, 0], [0, 0, 1]], ...(size ? { size } : {}) }) as unknown as StepSide;
const sides = [side("first", 1, 0), side("to30", 2, 30), side("on30", 2, 30), side("to90", 3, 90), side("on90", 3, 90)];
const shape = (id: number, key: string) => ({ id, feature: { key, model: 1 } });
const design = { regions: [shape(1, "a30:hole:0"), shape(2, "a45:hole:0")] } as unknown as Design;

describe("an agent's step on the shapes of a slant", () => {
  it("goes to the end of the side at that angle, as the page puts it", () => {
    expect(placeNewStep("drill", design, steps, sides, [1])).toEqual({ index: 3 });
  });

  it("keeps the place the agent names, and goes to the end where no side is at the angle or the shapes are of two", () => {
    expect(placeNewStep("drill", design, steps, sides, [1], "on90")).toEqual({});
    expect(placeNewStep("drill", design, steps, sides, [2])).toEqual({});
    expect(placeNewStep("drill", design, steps, sides, [1, 2])).toEqual({});
  });
});

describe("the thickness a step's missing line is worked out with", () => {
  const project = { steps, design: null, base: { thickness: 40 } } as unknown as Project;
  it("is the core's size at a slant, and none while the core has not said it", () => {
    const sized = sides.map((s) => (s.stepId === "on30" ? side("on30", 2, 30, [100, 44.6, 54.6]) : s));
    expect(thicknessSaid(sized, "on30", project)).toBe(54.6);
    expect(thicknessSaid(sides, "on30", project)).toBeUndefined();
    expect(thicknessSaid(sides, "first", project)).toBe(40);
  });
});

describe("the short lines where there is no slant", () => {
  it("says the parts' view draws the bar as it first lay only while a turn to a slant is open", () => {
    expect(slantDrawn({ type: "turn", to: 30 })).toBe("Drawn as the bar first lay");
    expect(slantDrawn({ type: "turn", to: 90 })).toBeNull();
    expect(slantDrawn({ type: "drill" })).toBeNull();
    expect(slantDrawn(undefined)).toBeNull();
  });

  it("greys the compare tick in a view of an angle, and on the axis of a face", () => {
    const face = {} as never;
    const angle = { page: {} } as never;
    expect(notComparedWords(angle, "rectangular")).toBe("not from an angle");
    expect(notComparedWords(angle, "round")).toBe("not from an angle");
    expect(notComparedWords(face, "rectangular")).toBe("not from a face");
    // A round bar's buttons say angles, not faces.
    expect(notComparedWords(face, "round")).toBe("not from an angle");
    // The bed keeps its tick as it was, and so does the view from above and one still asked for.
    expect(notComparedWords(face)).toBeUndefined();
    expect(notComparedWords(null, "rectangular")).toBeUndefined();
    expect(notComparedWords(undefined, "round")).toBeUndefined();
  });

  it("says slants are not counted beside what no side reaches", () => {
    const unreached = { model: 1, from: [], byFaces: true, area: 145, faces: [{ face: 0, at: [1, 2] as [number, number], low: 1, high: 2, area: 145 }] };
    expect(unreachedTotal(unreached, true)).toBe("No side reaches: 1 face, 145 mm² (slants not counted)");
    expect(unreachedMark(unreached, true)).toBe("▲ No side reaches: 145 mm² (slants not counted)");
    expect(unreachedShort("a", unreached, true)).toContain("(slants not counted)");
    expect(unreachedTotal(unreached)).toBe("No side reaches: 1 face, 145 mm²");
    expect(unreachedAs(unreached, true).says).toContain("Slants are not counted");
    expect(unreachedAs(unreached).says).not.toContain("Slants");
  });
});

describe("Turn to", () => {
  const show = (v: number | undefined) => (v === undefined ? "" : fmt(v));
  const kind = (typed: string) => entryKind(typed, 30, TURN_TO, show);
  it("takes no angle under 0, from 360 on or in words, and changes nothing", () => {
    for (const typed of ["-30", "360", "400", "abc", ""]) {
      expect(kind(typed)).toBe("unusable");
      expect(commitNumber(typed, 30, TURN_TO, show, () => NOT_TAKEN, true).text).toBe("30");
    }
  });

  it("takes 359.999, and 359.9999 which the core keeps as 0", () => {
    expect(kind("359.999")).toBe("new");
    expect(kind("359.9999")).toBe("new");
    expect(coreAngle(359.9999)).toBe(0);
  });
});
