// A step that holds a part's shapes of a slant waits, with why, once they are not what is cut: the slant turn deleted or suppressed, or
// the bar changed while the part's file is missing.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, FoundShape, PlacedModel, Project, Ring, Step, StepSide } from "../core/types";
import { newProject } from "../state/model";
import { createAngleKeeper, withAngleWritten } from "./angleShapes";
import { carried } from "./features";
import { MissingModel } from "./parts";
import { stepWaiting, waitingOf } from "./undersideWaits";

const square = (x0: number, y0: number): Ring => [[x0, y0], [x0 + 4, y0], [x0 + 4, y0 + 4], [x0, y0 + 4]];
const K = "a30:area@1.00,2.00,3.00/up+z,0,0,0,0";
const found: FoundShape[] = [{ outer: square(0, 0), holes: [], feature: { model: 1, key: K, kind: "area", top: 8, floor: 3 } }];
const part: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "flat.step", up: "+z", at: [60, 13], size: [20, 14, 10] };
const bare: Design = { sourceName: "", width: 185, height: 44, scale: 1, mirror: false, layers: [{ id: 0, name: "Layer 1" }], regions: [], models: [part] };
const design = withAngleWritten(bare, 1, 30, found, []);
const id = design.regions[0].id;
const turn: Step = { id: "t", name: "Turn", material: "hardwood", regionIds: [], task: { type: "turn", to: 30 } };
const drill: Step = { id: "d", name: "Drill", material: "hardwood", regionIds: [id], task: { type: "drill", toolId: "d", depth: 5 } };
const bar = (steps: Step[], name: string, drawing = design): Project => {
  const made = newProject("Bar");
  return { ...made, id: name, base: { ...made.base, thickness: 30, held: "axis" }, design: drawing, steps };
};

describe("a step on shapes of 30 degrees with no turn that brings them", () => {
  it("waits, with the turn deleted or suppressed", () => {
    for (const steps of [[drill], [{ ...turn, suppressed: true }, drill]]) {
      const waiting = waitingOf(bar(steps, `gone-${steps.length}`), drill)!;
      expect(waiting.line).toBe("Shapes are seen at 30°");
      expect(waiting.detail).toContain("put a turn to 30° before this step");
    }
  });

  it("waits at a quarter turn too, and says so of its own quarter shapes without sending for a turn", () => {
    const at = (angle: number): StepSide => ({ stepId: "d", side: 2, sideName: "side 2", face: "back", angle, stretch: 1, lie: null, rotation: [] });
    expect(stepWaiting(drill, design, [at(90)])!.line).toBe("Shapes are seen at 30°");
    const quarter = withAngleWritten(bare, 1, 90, [{ ...found[0], feature: { ...found[0].feature, key: K.replace("a30", "a90") } }], []);
    expect(stepWaiting({ ...drill, regionIds: [quarter.regions[0].id] }, quarter, [at(90)])!.detail).toBe(
      "Its shapes are the part's seen with the bar turned to 90°: no step cuts such shapes here. Choose the part's shapes seen from the face that is up.",
    );
  });

  it("says nothing of a turn that carries them", () => {
    expect(stepWaiting({ ...turn, regionIds: [id] }, design, [])).toBeNull();
  });
});

describe("shapes of an angle with the part's file missing", () => {
  const keeper = () => {
    const find = vi.fn(async (): Promise<FoundShape[]> => Promise.reject(new MissingModel("flat.step")));
    return { find, look: createAngleKeeper(find) };
  };
  const run = (name: string) => {
    const { find, look } = keeper();
    let now = bar([turn, drill], name);
    const see = async () => {
      await Promise.all(look(now, (update) => void (now = update(now))));
    };
    return { find, see, get: () => now, set: (next: Project) => (now = next) };
  };
  const lost = (project: Project) => project.design!.regions.find((region) => region.id === id)!.feature!.lost;

  it("are kept as they are in a project opened before the file is brought", async () => {
    const app = run("opened");
    await app.see();
    await app.see();
    expect(app.get().design).toEqual(design);
  });

  it("are marked lost once the bar is changed, the step waits naming the bar, and typed back they are as they were", async () => {
    const app = run("thicker");
    await app.see();
    const before = app.get();
    app.set({ ...before, base: { ...before.base, thickness: 34 } });
    await app.see();
    expect(lost(app.get())).toBe(true);
    const at30: StepSide = { stepId: "d", side: 2, sideName: "side 2", face: null, angle: 30, stretch: 1, lie: null, rotation: [] };
    expect(stepWaiting(drill, app.get().design, [at30])!.detail).toContain("before the bar was changed, the part moved or turned, or its file replaced");
    app.set({ ...app.get(), base: before.base });
    await app.see();
    await app.see();
    expect(lost(app.get())).toBeUndefined();
    expect(app.get().design!.regions).toEqual(design.regions);
  });

  it("are marked lost when the bar is changed before the first answer is in", async () => {
    const app = run("quick");
    const first = app.see();
    app.set({ ...app.get(), base: { ...app.get().base, bar: "round" } });
    await Promise.all([first, app.see()]);
    expect(lost(app.get())).toBe(true);
  });

  it("go with their part along the bar and stand when the bar is made longer, unmarked", async () => {
    const app = run("along");
    await app.see();
    const moved = { ...part, at: [65, 13] as [number, number] };
    const now = app.get();
    app.set({ ...now, design: { ...carried(now.design!, part, moved), width: 200, models: [moved] } });
    await app.see();
    expect(lost(app.get())).toBeUndefined();
  });
});
