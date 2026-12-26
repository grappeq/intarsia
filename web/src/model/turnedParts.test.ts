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
import { saidRound, shapesToSay, wholeTurned } from "./turnedParts";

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
const result = (of: Project, checked: PartChecked, files: unknown[] = [parted]) => ({ steps: of.steps.map((s) => ({ stepId: s.id, errors: [] })), models: [checked], smallest: 0.05, files, snapshots: [{}] }) as unknown as StockTimeline;
const card = (of: Project, checked: PartChecked, files?: unknown[]) => {
  const said = cardOf({ project: of, result: result(of, checked, files) }, of, model);
  if (said.state !== "checked") throw new Error(said.state);
  return said;
};
const texts = (of: Project, checked: PartChecked, files?: unknown[]) => card(of, checked, files).lines.map((l) => l.text);
const both = project([lathe(), off]);
const answer = (of: Project, checked: PartChecked) => (describeAgainst(result(of, checked), of) as { againstModels: Record<string, any>[] }).againstModels[0];

describe("material seen from above of a turned part", () => {
  it("is not said again where the check round the bar said it at the same place", () => {
    expect(saidRound(found(3.2), part(), both, 0.05)).toBe(true);
    expect(texts(both, part()).join()).not.toContain("on slopes");
    const agent = answer(both, part());
    expect(agent.leftOnSlopedFaces).toBeNull();
    expect(agent.says).not.toContain("sloped or curved faces up to");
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

  it("is so of level faces too", () => {
    const level = (x: number) => part({ end: { left: found(1, x, 7), leftSloped: null, cutInto: null } });
    expect(texts(both, level(45)).join()).not.toContain("Material left: up to 1.0 mm in");
    expect(texts(both, level(45)).filter((t) => t.startsWith("Material left: up to 1.0"))).toEqual([]);
    expect(texts(both, level(80))).toContain("Material left: up to 1.0 mm");
  });
});

describe("the shapes of a turned part", () => {
  const ids = (of: Project, checked = part(), files: unknown[] = [parted]) => shapesToSay(result(of, checked, files), checked, of)!.map((s) => s.shape);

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
    failed.steps[0].errors = ["no tool"];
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
  };
  const said = (of: Project) => partsSaid(null, of, of.design!, false, look).said.get(1)!;
  const marks = (of: Project) => said(of).marks.map((m) => m.text).filter((t) => t.includes("not reached"));

  it("is not said to be uncut or out of reach, a hole still is", () => {
    expect(wholeTurned(both, model)).toBe(true);
    expect(said(both).sits).toEqual([]);
    expect(marks(both)).toEqual(["1 hole not reached"]);
  });

  it("is where a lathe profile takes only a stretch, is left out, or there is none", () => {
    for (const steps of [[lathe({ from: 5 })], [lathe({ to: 40 })], [lathe({}, { suppressed: true })], [off]]) {
      expect(said(project(steps)).sits).toHaveLength(1);
      expect(marks(project(steps))).toEqual(["906 mm² not reached", "1 hole not reached"]);
    }
    // Two profiles that meet take all of it.
    expect(wholeTurned(project([lathe({ to: 30 }), step("two", { type: "lathe", model: 1, from: 30 })]), model)).toBe(true);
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
