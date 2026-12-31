import * as THREE from "three";
import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { LeftRound, PartChecked, PlacedModel, Project, ShapeJudged, Step, StockTimeline } from "../core/types";
import { describeAgainst } from "../agent/check";
import { layRoundMark } from "../components/roundStock";
import type { AxisView } from "./axisView";
import type { Noted } from "./notes";
import { cardOf, lineOf } from "./partCard";
import { partsSaid, type PartLooks } from "./partRow";
import { asTurned, leftSaidRound, saidRound, shapesToSay, stemAtTheFarEnd, wholeTurned } from "./turnedParts";
import { unreachedKey } from "./unreached";
import { outlineKey } from "./useTurnedOutline";

// A part 58 long on a bar 14 across, lying on the axis: its low end at X 30, the axis at Y 7.
const model = { id: 1, name: "Handle", at: [30, 1], size: [58, 12, 12], up: "+z" } as unknown as PlacedModel;
const step = (id: string, task: Record<string, unknown>, more: Partial<Step> = {}) => ({ id, name: id, task, regionIds: [], ...more }) as unknown as Step;
const lathe = (more: Record<string, unknown> = {}, rest: Partial<Step> = {}) => step("lathe", { type: "lathe", model: 1, ...more }, rest);
const off = step("off", { type: "part_off", model: 1 });

const box = (id: number, x0: number, x1: number, kind: string, y0 = 2, y1 = 12) => ({ id, outer: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]], holes: [], feature: { model: 1, kind, key: `${id}` } });
const regions = [box(1, 30, 88, "outline"), box(2, 40, 50, "surface"), box(3, 61, 63, "surface"), box(4, 45, 48, "hole", 5.5, 8.5), box(5, 45.5, 47.5, "surface", 6, 8)];
const judged = (shape: number, kind: string, verdict: string) => ({ shape, kind, verdict, cells: 1, share: 0.5, wall: kind === "outline" ? { places: 2, held: 4, length: 100 } : null }) as unknown as ShapeJudged;
const shapes = [judged(1, "outline", "inPart"), judged(2, "surface", "inPart"), judged(3, "surface", "inPart"), judged(4, "hole", "notCut"), judged(5, "surface", "inPart")];

const project = (steps: Step[]) => ({ id: "p", name: "P", base: { held: "axis", thickness: 14 }, design: { models: [model], regions, layers: [], height: 14, width: 120 }, steps }) as unknown as Project;
const left = (most: number, along: number): LeftRound => ({ most, along, round: 0, area: 1, volume: 1 });
// What the run of the seen part came to: a groove of 1.5 mm at 32 mm along the part, seen 3.2 mm deep from above beside the axis.
const found = (most: number, x = 62, y = 2.5) => ({ most, at: [x, y] as [number, number], area: 3, cells: 3 });
const part = (change: Partial<PartChecked> = {}): PartChecked => ({
  model: 1,
  name: "Handle",
  unchecked: null,
  cells: 10,
  end: { left: null, leftSloped: found(3.2), cutInto: null },
  tied: null,
  drawn: null,
  leftRound: { overOutline: left(1.5, 62), forOtherSteps: left(1, 45) },
  shapes,
  ...change,
});
const parted = { stepIds: ["off"], built: { parted: [{ model: 1, neck: 2, at: 29 }] }, complete: true, errors: [], problems: [] };
const result = (of: Project, checked: PartChecked, files: unknown[] = [parted]) => ({ steps: of.steps.map((s) => ({ stepId: s.id, errors: [], countsAsCut: !s.suppressed })), models: [checked], smallest: 0.05, files, snapshots: [{}] }) as unknown as StockTimeline;
const card = (of: Project, checked: PartChecked, files?: unknown[]) => {
  const said = cardOf({ project: of, result: result(of, checked, files) }, of, model);
  if (said.state !== "checked") throw new Error(said.state);
  return said;
};
const texts = (of: Project, checked: PartChecked, files?: unknown[]) => card(of, checked, files).lines.map((l) => l.text);
const both = project([lathe(), off]);
const answer = (of: Project, checked: PartChecked) => (describeAgainst(result(of, checked), of) as { againstModels: Record<string, any>[] }).againstModels[0];

describe("material seen from above of a turned part", () => {
  const level = (change: Partial<PartChecked> = {}, seen = found(1, 45, 7)) => part({ end: { left: seen, leftSloped: null, cutInto: null }, ...change });
  const places = (count: number, ...list: ReturnType<typeof found>[]) => ({ count, area: 6, largest: list });

  it("is not said again on level faces where the check round the bar said every place of it", () => {
    for (const checked of [level(), level({ places: places(2, found(1, 45, 7), found(0.8, 62, 7)) })]) {
      expect(leftSaidRound(found(1, 45, 7), checked, both, 0.05)).toBe(true);
      expect(texts(both, checked).filter((t) => t.startsWith("Material left: up to 1.0 mm in"))).toEqual([]);
      const agent = answer(both, checked);
      expect(agent.leftOnLevelFaces).toBeNull();
      expect(agent.says).not.toContain("material left up to");
      expect(agent.says).toContain("material left seen round");
    }
  });

  it("is said where a place other than the deepest is not the check's, or not all places are told", () => {
    for (const [what, more] of [
      ["a place elsewhere along the part", places(2, found(1, 45, 7), found(0.8, 80, 7))],
      ["places past those the core gives", places(9, found(1, 45, 7))],
    ] as const) {
      const checked = level({ places: more });
      expect(texts(both, checked), what).toContain(`Material left: up to 1.0 mm in ${more.count} places, 6.0 mm² in all`);
      expect(answer(both, checked).leftOnLevelFaces, what).toMatchObject({ most: 1 });
      expect(answer(both, checked).places.count, what).toBe(more.count);
    }
  });

  it("is not said again on slopes where its deepest is the groove seen round, which is the most that stands anywhere", () => {
    expect(saidRound(found(3.2), part(), both, 0.05)).toBe(true);
    expect(card(both, part()).lines.find((l) => l.key === "sloped")).toBeUndefined();
    expect(texts(both, part()).join()).toContain("1.5 mm");
    const agent = answer(both, part());
    expect(agent.leftOnSlopedFaces).toBeNull();
    expect(agent.says).not.toContain("sloped or curved faces");
    expect(agent.says).toContain("material left seen round");
  });

  it("stays where that check did not say it", () => {
    for (const [what, seen] of [
      ["deeper than a layer of 1.5 mm can be there", found(4.5)],
      ["near the axis, where straight down is as deep as round", found(3.2, 62, 7)],
      ["elsewhere along the part", found(3.2, 70)],
    ] as const) {
      const checked = part({ end: { left: null, leftSloped: seen, cutInto: null } });
      expect(texts(both, checked), what).toContain(`Material left on slopes: up to ${seen.most.toFixed(1)} mm`);
      expect(answer(both, checked).leftOnSlopedFaces, what).toMatchObject({ most: seen.most });
    }
    expect(texts(both, part({ leftRound: undefined })).join()).toContain("on slopes");
  });

  it("is said of level faces elsewhere", () => {
    expect(texts(both, level({}, found(1, 80, 7)))).toContain("Material left: up to 1.0 mm");
  });

  it("does not drop a deeper cut into the part where some cut was found round the bar", () => {
    const small = { most: 0.1, along: 35, round: 0, area: 1, stepId: "lathe" };
    const checked = part({ drawnRound: small, end: { left: null, leftSloped: null, cutInto: found(2) } });
    expect(texts(both, checked)).toContain("Cut into, perhaps as the bar turned: up to 2.0 mm");
    expect(texts(both, checked).join()).not.toContain("by no step known");
    expect(answer(both, checked).says).toContain("up to 2 mm below the part, which may be what was cut while the bar turned");
  });

  it("does not drop it on a side of a list with sides", () => {
    const small = { most: 0.1, along: 35, round: 0, area: 1, stepId: "lathe" };
    const side = { side: 1, sideName: "side 1", face: "top", tied: null, drawn: null, end: { left: null, leftSloped: null, cutInto: found(2) } };
    const checked = part({ drawnRound: small, sides: [side] as unknown as PartChecked["sides"] });
    expect(texts(both, checked).filter((t) => t.includes("Cut into, "))).toEqual(["Side 1 · Cut into, perhaps as the bar turned: up to 2 mm"]);
  });
});

describe("the outline of a turned part", () => {
  it("is asked again when the drawing is scaled", () => {
    const scaled = (scale: number) => ({ ...both, design: { ...both.design!, scale } }) as Project;
    expect(outlineKey(scaled(2), model)).not.toBe(outlineKey(scaled(1), model));
    expect(outlineKey({ ...scaled(1), steps: [] }, model)).toBe(outlineKey(scaled(1), model));
  });
});

describe("the shapes of a turned part", () => {
  const ids = (of: Project, checked = part(), files: unknown[] = [parted]) => shapesToSay(result(of, checked, files), checked, of)!.map((s) => s.shape);

  it("keeps the outline of a part whose far end alone is cut through", () => {
    const far = (neck: number) => ({ ...parted, built: { parted: [{ model: 1, neck, at: 29, end: "far" }] } });
    const said = (file: unknown) => ids(both, part(), [file]).length;
    expect(said(far(0))).toBe(said(far(2)) + 1);
  });

  it("does not count slopes of the stretch turned, nor the outline the neck hangs by", () => {
    // The hole, and the slope inside it, which the check round the bar does not see into.
    expect(ids(both)).toEqual([4, 5]);
    expect(texts(both, part())).toContain("To cut: 1 shape, 1 partly cut");
    expect(texts(both, part()).join()).not.toContain("Outline held");
    const agent = answer(both, part());
    expect(agent.says).toContain("2 shapes not cut or not cut through");
    expect(agent.shapes.notCutOrPartlyCut).toBe(2);
    expect(agent.shapesSaidByTheTurning.count).toBe(3);
    expect(lineOf(card(both, part()))?.text).toBe("To cut: 1 shape, 1 partly cut");
  });

  it("counts a slope outside the stretch turned, or where the turning was not looked at or did not run", () => {
    expect(ids(project([lathe({ from: 0, to: 25 }), off]))).toEqual([3, 4, 5]);
    expect(ids(both, part({ notCheckedRoundSteps: ["lathe"] }))).toEqual([2, 3, 4, 5]);
    expect(ids(project([lathe({}, { suppressed: true }), off]))).toEqual([2, 3, 4, 5]);
    const failed = result(both, part());
    failed.steps[0].countsAsCut = false;
    expect(shapesToSay(failed, part(), both)!.map((s) => s.shape)).toEqual([2, 3, 4, 5]);
  });

  it("keeps an outline held with no parting off, or cut by a step that does not turn", () => {
    expect(ids(both, part(), [])).toContain(1);
    expect(ids(project([lathe(), step("c", { type: "contour" }, { regionIds: [1] }), off]))).toContain(1);
    expect(texts(project([lathe()]), part(), [])).toContain("Outline held in 2 places");
  });
});

describe("the underside of a part turned all over", () => {
  const noted: Noted = { notes: ["Faces of 906 mm² are not reached from above.", "A round hole 3 mm wide at (46, 7) opens downward, under the part: it is not reached from above."], holes: [], unreached: 906 };
  const look: PartLooks = {
    noted: () => noted,
    sits: () => [{ model: 1, kind: "lifted", refused: false, text: "Lifted 1 mm." }],
    unread: () => "",
    writing: () => false,
    read: () => undefined,
  };
  const worked = (of: Project) => ({ project: of, result: result(of, part()) });
  const said = (of: Project, timeline: Parameters<typeof partsSaid>[0] = worked(of)) => partsSaid(timeline, of, of.design!, false, look).said.get(1)!;
  const marks = (of: Project, timeline?: Parameters<typeof partsSaid>[0]) => said(of, timeline).marks.map((m) => m.text).filter((t) => t.includes("not reached"));

  it("is not said to be uncut or out of reach, a hole still is", () => {
    expect(wholeTurned(worked(both), both, model)).toBe(true);
    expect(said(both).sits).toEqual([]);
    expect(marks(both)).toEqual(["1 hole not reached"]);
  });

  it("is where a lathe profile takes only a stretch, is left out, or there is none", () => {
    for (const steps of [[lathe({ from: 5 })], [lathe({ to: 40 })], [lathe({}, { suppressed: true })], [off]]) {
      expect(said(project(steps)).sits).toHaveLength(1);
      expect(marks(project(steps))).toEqual(["906 mm² not reached", "1 hole not reached"]);
    }
    // Two profiles that meet take all of it.
    const two = project([lathe({ to: 30 }), step("two", { type: "lathe", model: 1, from: 30 })]);
    expect(wholeTurned(worked(two), two, model)).toBe(true);
  });

  it("is asked what no side reaches of it with the profiles that count alone", () => {
    const profiles = (of: Project) => of.steps.filter((s) => s.task.type === "lathe" && !s.suppressed).map((s) => s.id);
    const two = project([lathe({ to: 30 }), step("two", { type: "lathe", model: 1, from: 30 }), off]);
    expect(profiles(asTurned(worked(two), two))).toEqual(["lathe", "two"]);
    const refused = worked(two);
    refused.result.steps[0].countsAsCut = false;
    expect(profiles(asTurned(refused, two))).toEqual(["two"]);
    for (const timeline of [null, { project: two, result: null }, worked(project([lathe(), off]))]) expect(profiles(asTurned(timeline, two))).toEqual([]);
    // What the answer hangs on changes with it, so that it is asked again.
    const keys = [worked(two), refused, null].map((timeline) => unreachedKey(asTurned(timeline, two), model));
    expect(new Set(keys).size).toBe(3);
    // A list with no profile is asked as it is.
    const none = project([off]);
    expect(asTurned(null, none)).toBe(none);
  });

  it("is where the profile did not run, or the stock is not worked out for the project as it is", () => {
    // What the core says is not judged again here: with no error said, and with one.
    const refused = worked(both);
    refused.result.steps[0].countsAsCut = false;
    const unknown = worked(both);
    delete unknown.result.steps[0].countsAsCut;
    const counted = worked(both);
    counted.result.steps[0].errors = ["planted"];
    expect(wholeTurned(counted, both, model)).toBe(true);
    for (const [what, timeline] of [
      ["a step that does not count as cut", refused],
      ["a core that does not say", unknown],
      ["not worked out", null],
      ["could not be worked out", { project: both, result: null }],
      ["out of date", worked(project([lathe(), off]))],
    ] as const) {
      expect(wholeTurned(timeline, both, model), what).toBe(false);
      expect(said(both, timeline).sits, what).toHaveLength(1);
      expect(marks(both, timeline), what).toEqual(["906 mm² not reached", "1 hole not reached"]);
    }
  });
});

describe("the blue line along a turned bar", () => {
  it("ends with the material, and leaves out a stretch cut through or turned away to the axis", () => {
    // Ten columns of 1 mm, four rows: material, a gap, material, then a thread on the axis as a bar turned away leaves.
    const along = [5, 5, 5, 0, 0, 4, 4, 0.01, 0.01, 0.01];
    const radii = new Float32Array(40).map((_, k) => along[k % 10]);
    const onStock = new THREE.Group();
    const rod = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshBasicMaterial());
    rod.name = "mark";
    onStock.add(rod);
    const view = { mark: { from: [0, 0, 0], to: [10, 0, 0], round: true } } as unknown as AxisView;
    layRoundMark(onStock, { columns: 10, rows: 4, cell: 1, start: 0, reaches: 7, radii, against: new Float32Array(0) }, view, "");
    const points = (onStock.children[0] as THREE.Mesh).geometry.getAttribute("position").array;
    const xs: number[] = [];
    for (let i = 0; i < points.length; i += 18) {
      const some = [0, 3, 6, 9, 12, 15].map((k) => points[i + k]);
      xs.push(...[0, 1, 2, 3, 4, 5, 6, 7, 8, 9].filter((c) => Math.min(...some) <= c && Math.max(...some) >= c + 1));
    }
    expect(xs).toEqual([0, 1, 2, 5, 6]);
  });
});

describe("the stem a lathe profile leaves at a held far end", () => {
  const stem = "Far end: still held by a stem";
  const heldAt = (steps: Step[]) => ({ ...project(steps), base: { held: "axis", thickness: 14, farEnd: "tailstock" }, machine: {} }) as unknown as Project;
  const atEnd = (of: Project) => stemAtTheFarEnd(result(of, part()), of, model);

  it("is left by a profile that counts as cut and goes to the part's far end", () => {
    expect(atEnd(heldAt([lathe()]))).toBe(true);
    expect(atEnd(heldAt([lathe({ to: 40 })]))).toBe(false);
    expect(atEnd(heldAt([lathe({}, { suppressed: true })]))).toBe(false);
    expect(atEnd(heldAt([lathe({ faces: { picked: [] } })]))).toBe(false);
  });

  it("is said on the card only where the far end is held, until that end is parted off", () => {
    expect(texts(heldAt([lathe()]), part(), [])).toContain(stem);
    // The same list with nothing at the far end.
    expect(texts({ ...project([lathe()]), machine: {} } as unknown as Project, part(), [])).not.toContain(stem);
    const farOff = { stepIds: ["off"], built: { parted: [{ model: 1, neck: 0, at: 88, end: "far" }] }, complete: true, errors: [], problems: [] };
    expect(texts(heldAt([lathe(), off]), part(), [farOff])).not.toContain(stem);
  });
});
