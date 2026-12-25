// stock_set putting the material on the 4th axis with no face named starts the bar on the face the page would: the core's offer,
// which is stood in for here.
import { describe, expect, it, vi } from "vitest";

const offer = vi.hoisted(() => ({ startsOn: "outer" }));
vi.mock("../core/client", () => ({ core: { call: () => Promise.resolve(offer) } }));

import type { Project, ToolLists } from "../core/types";
import { emptyDesign, newProject } from "../state/model";
import { AXIS_SAID } from "./axis";
import { stockWithStartFace } from "./jawsStart";

const JAWS = { steps: [{ wide: 6, out: 20 }, { wide: 7, out: 12 }], thick: 10 };

function start(): Project {
  const made = newProject();
  return { ...made, design: { ...emptyDesign(), width: 100, height: 20, scale: 1 }, machine: { ...made.machine, axis: { jaws: JAWS } } };
}

const stocked = async (project: Project, input: Record<string, unknown>): Promise<Project> => {
  const asked = await stockWithStartFace(project, input, () => ({}) as ToolLists);
  if ("refused" in asked) throw new Error(asked.refused);
  const made = asked.make(project);
  if ("refused" in made) throw new Error(made.refused);
  return made.project;
};

describe("stock_set onto the axis", () => {
  const onto = { held: "axis", bar: "round", diameter: 20, width: 100 };

  it("starts on the face the core offers", async () => {
    expect((await stocked(start(), onto)).base.heldOn).toBe("outer");
  });

  it("keeps a face named, tip too, and leaves a bar already on the axis as it was", async () => {
    expect((await stocked(start(), { ...onto, heldOn: "inner" })).base.heldOn).toBe("inner");
    expect((await stocked(start(), { ...onto, heldOn: "tip" })).base.heldOn).toBeUndefined();
    const on = await stocked(start(), { ...onto, heldOn: "tip" });
    expect((await stocked(on, { diameter: 24 })).base.heldOn).toBeUndefined();
  });
});

describe("what an agent is told of a side not checked on the axis", () => {
  it("says a step that could not be made as one of the reasons", () => {
    expect(AXIS_SAID.stepTurn).toContain("a step there could not be made, which it names");
  });
});
