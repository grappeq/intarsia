import { describe, expect, it, vi } from "vitest";

// The store is loaded for new steps alone: its client of the core starts no worker here.
vi.mock("../core/client", () => ({ core: { call: async () => [] } }));
import type { DrawnThread, GrooveList, PlacedModel, Project, Tool } from "../core/types";
import { newProject } from "../state/model";
import { addedBarThread } from "./barThreadNew";
import type { P3 } from "./grooves";

const groove = (at: number): GrooveList["grooves"][number] => ({ at: [at, 0, 0], from: 4, to: 14, length: 10, width: 1, depth: 0.6, alike: 0 });
const thread = (grooves: number[], at: number): DrawnThread => ({ at: [at, 0, 0], grooves, from: 0, to: 12, lead: 1, pitch: 1, starts: grooves.length, hand: "right", root: 4.77, crest: 5.9, name: "M6×1" });
const LIST: GrooveList = { grooves: [groove(10), groove(80), groove(81), groove(90)], of: [], cannot: [], threads: [thread([1, 2], 80), thread([3], 90)] };
const listOf = async () => ({ list: LIST });
const setup = newProject("x").setup;
const part = (id: number) => ({ id, name: `peg${id}.stl` }) as PlacedModel;
const bar = (): Project => ({ ...newProject("Peg"), base: { thickness: 12, material: "hardwood", held: "axis" }, design: { sourceName: "", width: 60, height: 12, scale: 1, mirror: false, regions: [], models: [part(1), part(2)] }, steps: [] });
const vee = { id: "v", kind: "v_bit", tipAngle: 60 } as Tool;
const at = (i: number): P3 => LIST.grooves[i].at;
const taskOf = (made: Awaited<ReturnType<typeof addedBarThread>>) => ("step" in made && made.step.task.type === "bar_thread" ? made.step.task : null);

describe("the step the Thread on the bar button adds", () => {
  const picked = (project: Project, points: P3[]) => ({ project: project.id, model: 2, picked: points });

  it("cuts the drawn thread picked in 3D, of its part, with the only V cutter", async () => {
    const project = bar();
    const made = await addedBarThread(project, setup, [], [vee], picked(project, [at(1), at(2)]), listOf);
    expect(taskOf(made)).toMatchObject({ model: 2, drawn: [80, 0, 0], toolId: "v" });
    expect("used" in made && made.used).toBe(true);
  });

  it("cuts the thread picked last where two are picked", async () => {
    const project = bar();
    expect(taskOf(await addedBarThread(project, setup, [], [], picked(project, [at(1), at(2), at(3)]), listOf))!.drawn).toEqual([90, 0, 0]);
    expect(taskOf(await addedBarThread(project, setup, [], [], picked(project, [at(3), at(1), at(2)]), listOf))!.drawn).toEqual([80, 0, 0]);
  });

  it("is as any other button adds it with no whole thread picked, and keeps the choice", async () => {
    const project = { ...bar(), design: { ...bar().design!, models: [part(1)] } };
    for (const choice of [null, { project: project.id, model: 1, picked: [at(0)] }, { project: project.id, model: 1, picked: [at(1)] }]) {
      const made = await addedBarThread(project, setup, [], [], choice, listOf);
      expect(taskOf(made)!.drawn).toBeUndefined();
      expect("used" in made).toBe(false);
    }
  });

  it("asks for no list where nothing is picked", async () => {
    const asked = vi.fn(listOf);
    await addedBarThread(bar(), setup, [], [], null, asked);
    expect(asked).not.toHaveBeenCalled();
  });
});
