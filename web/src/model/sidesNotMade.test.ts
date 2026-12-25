// A side at a slant where a step could not be made is not told that the part or the bar was not at hand: on the core's own check, where
// the page's copy of the core is built (`npm run wasm`), with a drilling whose tool's cutting edges are too short for it.

import { describe, expect, it, vi } from "vitest";
import { betweenAs } from "../agent/between";
import { describeHeldAt } from "../agent/check";
import { notCheckedAs, notCheckedLine } from "../agent/notChecked";
import { createAngleCalls } from "../core/angleCalls";
import type { Design, PartChecked, PlacedModel, Project, Step, StockTimeline, Tool } from "../core/types";
import { DEFAULT_MACHINE, DEFAULT_SETUP, newProject, newStepOn } from "../state/model";
import { initial, reducer } from "../state/store";
import { createAngleKeeper } from "./angleShapes";
import { blockPart } from "./edgeMesh";
import { unsaidRows } from "./notChecked";
import { cardOf } from "./partCard";
import { ofShown } from "./shapeFaces";
import { partName } from "./scaledPart";
import { sidesNotMade } from "./sidesNotMade";
import type { PartFace } from "./reader";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const built = existsSync(wasmFile);

const NOT_MADE = "Side 2 at 30° · Not checked: a step of this side could not be made";

describe.skipIf(!built)("a drilling at 30 degrees that cannot be made, on the core's check", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });

  // A block 30 by 20 by 10 with a round hole 5 deep in its top, tipped 30 degrees back in its file: its top is up with the bar at 30.
  const [c, s] = [Math.cos(Math.PI / 6), 0.5];
  const tip = ([x, y, z]: number[]): [number, number, number] => [x, y * c + z * s, -y * s + z * c];
  const corners = [0, 30].flatMap((x) => [0, 20].flatMap((y) => [0, 10].map((z) => tip([x, y, z]))));
  const low = [0, 1, 2].map((k) => Math.min(...corners.map((p) => p[k])));
  const size = [0, 1, 2].map((k) => Math.max(...corners.map((p) => p[k])) - low[k]) as [number, number, number];
  const tipped = (p: number[]) => tip(p).map((v, k) => v - low[k]) as [number, number, number];
  const block = blockPart(30, 20, 10, { top: [15, 10, 2, 5] });
  const mesh = new Float32Array(block.mesh.length);
  for (let i = 0; i < mesh.length; i += 3) mesh.set(tipped([...block.mesh.slice(i, i + 3)]), i);
  const faces = block.faces.map((face) => (face.kind === "plane" ? { ...face, normal: tip(face.normal), reversed: false } : { ...face, axis: tip(face.axis), at: tipped(face.at) })) as unknown as PartFace[];

  const part: PlacedModel = { id: 1, fingerprint: "0".repeat(64), name: "pocket.step", up: "+z", at: [60, 10], lift: 6, size };
  const design: Design = { sourceName: "", width: 185, height: 44, scale: 1, mirror: false, layers: [{ id: 0, name: "Layer 1" }], regions: [], models: [part] };
  const drill = { id: "m", name: "Drill 4", kind: "drill", diameter: 4, shankDiameter: 4, flutes: 2, tipAngle: 118, fluteLength: 45, cutting: [{ material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1.5, stepdown: 1 }] } as unknown as Tool;
  const turn = (id: string, to: number): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", to } });
  const start: Project = {
    ...newProject("Bar"),
    base: { thickness: 40, material: "hardwood", held: "axis", inChuck: 15, tailstock: false } as Project["base"],
    machine: { ...DEFAULT_MACHINE, holderDiameter: 20, holderHeight: 20, spindleDiameter: 50, axis: { axisBelowTop: 80, backY: -20, jaws: "none", chuckDiameter: 50, tailstockDiameter: 70, jawsFace: 44 } } as Project["machine"],
    tools: [drill],
    steps: [turn("t", 30)],
    design,
  };

  let project = start;
  const calls = createAngleCalls(wasm, () => null, () => ({ part: { triangles: mesh, faces }, setAside: false }));
  const look = createAngleKeeper(async (model, now, angle) => calls.modelFeaturesOfAngle(partName(model), model, null, now, angle).shapes);
  await Promise.all(look(project, (update) => void (project = update(project))));
  const hole = project.design!.regions.find((region) => region.feature!.hole && ofShown(region.feature, "a30"))!;
  // Picked by a click, as a user picks it: the drilling then takes its depth from the part.
  const made = newStepOn("drill", [], project.design!, project.steps, DEFAULT_SETUP, 40);
  if (!("step" in made)) throw new Error(made.refused);
  const open: Step = { ...made.step, id: "d", name: "Drill the hole", task: { ...made.step.task, toolId: "m" } as Step["task"] };
  const picked = reducer({ ...initial, ready: true, project: { ...project, steps: [turn("t", 30), open] }, machine: project.machine!, tools: [drill], activeStepId: open.id }, { type: "clickRegion", id: hole.id });
  const drilling = picked.project.steps[1];

  /** The list with the drilling made by a tool with cutting edges of `flute` mm, the bar turned back to 0 after it where `back`. */
  function run(flute: number, back: boolean) {
    const cut: Project = { ...project, tools: [{ ...drill, fluteLength: flute }], steps: back ? [turn("t", 30), drilling, turn("t2", 0)] : [turn("t", 30), drilling] };
    const text = JSON.stringify(cut);
    wasm.modelMap(mesh, JSON.stringify(part), text);
    const timeline = wasm.stockTimeline(text);
    const result = JSON.parse(timeline.info) as StockTimeline;
    timeline.free();
    const card = cardOf({ project: cut, result }, cut, part);
    if (card.state !== "checked") throw new Error(card.state);
    return { project: cut, result, errors: result.steps.find((step) => step.stepId === "d")!.errors, part: result.models![0], lines: card.lines };
  }

  it("says on the part's card that a step could not be made, and names it on hover", () => {
    const { errors, part: checked, lines } = run(1, true);
    expect(errors.join(" ")).toMatch(/cutting edges/);
    expect(checked.notCheckedOn).toEqual([2]);
    const row = lines.find((line) => line.text.startsWith("Side 2 at 30°"))!;
    expect(row.text).toBe(NOT_MADE);
    expect(row.title).toBe('"Drill the hole" of side 2 could not be made, so what is cut there is not held against the part: nothing was looked for there, so it is not a finding of none.');
    expect(lines.map((line) => line.text).join(" ")).not.toContain("was not at hand");
  });

  it("tells an agent the same, wherever it says the side was not checked", () => {
    const { project: cut, result, part: checked } = run(1, true);
    const notMade = sidesNotMade(result, checked, () => '"Drill the hole"');
    const told = JSON.stringify([notCheckedAs(checked, notMade), notCheckedLine(checked, notMade), betweenAs(checked, cut, notMade), describeHeldAt(result, cut, 2)]);
    expect(told).not.toContain("was not at hand");
    expect(notCheckedAs(checked, notMade).notChecked!.says).toBe('Not checked against the part, as a step there could not be made: Side 2 ("Drill the hole"). Nothing was looked for there, so none being found says nothing of it.');
    expect(notCheckedLine(checked, notMade)).toContain('not checked against the part, as a step there could not be made: Side 2 ("Drill the hole")');
    expect(betweenAs(checked, cut, notMade).sides![1].says).toBe("not checked: a step of this side could not be made; nothing was looked for against the part");
  });

  it("says nothing of it where the list ends at the slant, whose side is then checked", () => {
    const { errors, part: checked, lines } = run(1, false);
    expect(errors.length).toBeGreaterThan(0);
    expect(checked.notCheckedOn ?? []).toEqual([]);
    expect(lines.map((line) => line.text).join(" ")).not.toContain("Not checked");
  });

  it("checks the side once the drilling can be made", () => {
    const { errors, part: checked } = run(45, true);
    expect(errors).toEqual([]);
    expect(checked.notCheckedOn ?? []).toEqual([]);
  });
});

describe("which sides at a slant were not checked for a step that could not be made", () => {
  const step = (stepId: string, side: number, angle: number, errors: string[] = [], more: object = {}) => ({ stepId, byHand: false, suppressed: false, errors, side: { side, face: null, angle }, ...more });
  const sides = [2, 4].map((side) => ({ side, sideName: `side ${side}`, face: null, angle: 30, tied: null, drawn: null, notChecked: true }));
  const of = (steps: object[]) => [...sidesNotMade({ steps } as unknown as Pick<StockTimeline, "steps">, { sides, notCheckedOn: [2, 4] } as unknown as PartChecked, (id) => id)];

  it("names each side's own steps, a turn on the axis being no cut", () => {
    const turned = step("t", 2, 30, [], { side: { side: 2, face: null, angle: 30, turnsOnAxis: true } });
    expect(of([turned, step("a", 2, 30, ["no"]), step("b", 4, 30, ["no"])])).toEqual([[2, ["a"]], [4, ["b"]]]);
  });

  it("leaves the other reason where a step at that angle was made, or none is there", () => {
    expect(of([step("a", 2, 30, ["no"]), step("b", 4, 30)])).toEqual([]);
    expect(of([step("a", 2, 45, ["no"])])).toEqual([]);
    expect(of([step("a", 2, 30, ["no"], { suppressed: true })])).toEqual([]);
  });

  it("words several sides in one row, apart from those whose part was not at hand", () => {
    const part = { notCheckedOn: [2, 4, 6], betweenUnsaid: undefined, sides: [...sides, { side: 6, face: null, angle: 45 }] } as unknown as PartChecked;
    const rows = unsaidRows(part, undefined, new Map([[2, ["“A”"]], [4, ["“B”"]]]));
    expect(rows.map((row) => row.text)).toEqual(["Sides 2 at 30° and 4 at 30° · Not checked: a step of each side could not be made", "Side 6 at 45° · Not checked: the part or the bar as seen from there was not at hand"]);
    expect(rows[0].title).toMatch(/^“A” and “B” of sides 2 and 4 could not be made/);
    expect(new Set(rows.map((row) => row.key)).size).toBe(2);
  });

  it("keeps the core's own line of the slants for the other sides only", () => {
    const line = "What was cut with the bar at a slant is not checked against the part where the part or the bar as seen from there was not at hand";
    const part = { notCheckedOn: [2, 6], sides: [sides[0], { side: 6, face: null, angle: 45 }], notSaid: [`${line}: side 2, side 6.`] } as unknown as PartChecked;
    expect(notCheckedAs(part, new Map([[2, ["A"]]])).notChecked!.notSaid).toEqual([`${line}: side 6.`]);
  });
});
