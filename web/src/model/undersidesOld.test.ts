// Projects written before the underside was kept, and the project of the core's own fixture that has it, read by the core and held
// against what the page now does of them: a list with no turn, and one with a turn and no part, are in every answer what they were.

import { describe, expect, it } from "vitest";
import type { Project, Step } from "../core/types";
import { allShapesOf, countedShapes, shapeCountOf, shapesOf, undersideOf } from "./features";
import { createUndersideKeeper, turnCounts, withUndersideTrimmed } from "./undersides";
import { stepWaiting } from "./undersideWaits";
import { fromOtherSides } from "./otherSides";
import { bottomShapes } from "./testParts";
import { withUndersidesKept } from "../state/undersideKept";
import type { AppState } from "../state/store";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixtures = new URL("../../../crates/inlay-core/tests/fixtures/", import.meta.url);
const have = (name: string) => existsSync(new URL(name, fixtures));

describe.skipIf(!existsSync(wasmFile) || !have("project-v21-model-shapes.json") || !have("project-v21-turns.json") || !have("project-v23-bottom-shapes.json"))("old files", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const open = (name: string): Project => JSON.parse(wasm.projectFromFile(readFileSync(new URL(name, fixtures), "utf8")));
  const turnStep = (id: string): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", about: "y", angle: 180 } });

  it("a project written at an old version with a part and no turn: nothing is asked, trimmed, waiting or said", async () => {
    const p = open("project-v21-model-shapes.json");
    expect(p.design!.models!.length).toBeGreaterThan(0);
    expect(turnCounts(p.steps)).toBe(false);
    expect(withUndersideTrimmed(p)).toBe(p);
    let asked = 0;
    const keeper = createUndersideKeeper(async () => (asked++, bottomShapes()));
    expect(keeper(p, () => undefined)).toEqual([]);
    expect(asked).toBe(0);
    // Every shape is of the face first up, so every answer about the shapes is what it was.
    const [model] = p.design!.models!;
    expect(undersideOf(p.design!, model.id)).toEqual([]);
    expect(shapesOf(p.design!, model.id)).toEqual(allShapesOf(p.design!, model.id));
    expect(countedShapes(p.design!.regions).length).toBe(p.design!.regions.filter((r) => !(r.feature?.kind === "edge" && r.feature.edge?.width === 0)).length);
    expect(shapeCountOf(p.design)).toBe(countedShapes(p.design!.regions).length);
    for (const step of p.steps) expect(stepWaiting(step, p.design, [], p.steps)).toBeNull();
    expect(fromOtherSides(p.design!, model.id, [])).toBeNull();
    const [before, next] = [{ project: p }, { project: { ...p, steps: [] } } as unknown as AppState];
    expect(withUndersidesKept(before, next, { type: "deleteStep" })).toBe(next);
  });

  it("a project with a turn and no part is the same", () => {
    const p = open("project-v21-turns.json");
    expect(turnCounts(p.steps)).toBe(true);
    expect(p.design?.models ?? []).toEqual([]);
    let asked = 0;
    const keeper = createUndersideKeeper(async () => (asked++, bottomShapes()));
    expect(keeper(p, () => undefined)).toEqual([]);
    expect(asked).toBe(0);
    expect(withUndersideTrimmed(p)).toBe(p);
    for (const step of p.steps) expect(stepWaiting(step, p.design, [], p.steps)).toBeNull();
  });

  it("a project with a turn and a part but no underside shapes gets them found, once, and its shapes of the face first up stay as they are", async () => {
    const old = open("project-v21-model-shapes.json");
    const p: Project = { ...old, steps: [...old.steps, turnStep("turned")] };
    const models = p.design!.models!;
    expect(models.length).toBeGreaterThan(0);
    const before = JSON.stringify(allShapesOf(p.design!, models[0].id));
    const bottom = bottomShapes().map((s) => ({ ...s, feature: { ...s.feature, model: models[0].id } }));
    let asked: number[] = [];
    const keeper = createUndersideKeeper(async (model) => (asked.push(model.id), model.id === models[0].id ? bottom : []));
    let current = p;
    await Promise.all(keeper(p, (update) => void (current = update(current))));
    expect(asked).toContain(models[0].id);
    expect(undersideOf(current.design!, models[0].id)).toHaveLength(bottom.length);
    expect(JSON.stringify(allShapesOf(current.design!, models[0].id).slice(0, JSON.parse(before).length))).toBe(before);
    // Asked of no part twice.
    const count = asked.length;
    await Promise.all(keeper(current, (update) => void (current = update(current))));
    expect(asked.length).toBe(count);
  });

  it("the core's fixture with shapes of both faces opens, its underside shapes kept out of the part's shapes as the screen counts them", () => {
    const p = open("project-v23-bottom-shapes.json");
    const withUnder = p.design!.models!.map((m) => m.id).filter((id) => undersideOf(p.design!, id).length > 0);
    expect(withUnder.length).toBeGreaterThan(0);
    for (const id of withUnder) {
      expect(shapesOf(p.design!, id).length + undersideOf(p.design!, id).length).toBe(allShapesOf(p.design!, id).length);
      expect(shapesOf(p.design!, id).length).toBeGreaterThan(0);
    }
    expect(turnCounts(p.steps)).toBe(true);
    // Switch its turn off: the undersides no step holds go in the same change, and those a step holds stay.
    const used = new Set(p.steps.flatMap((s) => s.regionIds));
    const off: Project = { ...p, steps: p.steps.map((s) => (s.task.type === "turn" ? { ...s, suppressed: true } : s)) };
    const trimmed = withUndersideTrimmed(off);
    for (const id of withUnder) for (const region of undersideOf(trimmed.design!, id)) expect(used.has(region.id)).toBe(true);
    expect(undersideOf(trimmed.design!, withUnder[0]).length).toBe(undersideOf(p.design!, withUnder[0]).filter((r) => used.has(r.id)).length);
  });
});
