import { describe, expect, it } from "vitest";
import type { Project, Tool } from "../core/types";
import { bitShown, hearBit, lastStepOpen, noteStepOpen, pickBit, pickedBit, reachAsk, reachKey } from "./reachBit";

const tool = (id: string) => ({ id, name: id }) as Tool;
const project = (id: string) =>
  ({
    id,
    base: { held: "axis" },
    machine: {},
    setup: { safeHeight: 5 },
    tools: [tool("a"), tool("b")],
    steps: [
      { id: "turn", task: { type: "turn", to: 90 } },
      { id: "pocket", task: { type: "pocket", clearingToolIds: ["a"] }, setup: { safeHeight: 8 }, cutOverrides: { a: { stepdown: 2 } } },
      { id: "glue", task: { type: "glue" } },
    ],
  }) as unknown as Project;

describe("the bit whose reach is shown", () => {
  it("is none before a step was open", () => {
    expect(bitShown(project("new"), [])).toEqual({ toolId: null, at: -1 });
  });

  it("is the tool of the step last open, until another is picked, until a step is opened again", () => {
    const p = project("p1");
    noteStepOpen(p.id, "pocket");
    expect(bitShown(p, [])).toEqual({ toolId: "a", at: 1 });
    pickBit(p.id, "b");
    expect(bitShown(p, [])).toEqual({ toolId: "b", at: 1 });
    pickBit(p.id, null);
    expect(bitShown(p, []).toolId).toBeNull();
    noteStepOpen(p.id, "pocket");
    expect(bitShown(p, []).toolId).toBe("a");
  });

  it("is none for a step with no tool, and for a tool that is gone", () => {
    const p = project("p2");
    noteStepOpen(p.id, "glue");
    expect(bitShown(p, []).toolId).toBeNull();
    pickBit(p.id, "gone");
    expect(bitShown(p, []).toolId).toBeNull();
  });
});

describe("the step and the bit the picture and the bands share", () => {
  it("keeps a pick among the step's own tools when the step is opened again, and tells of each change once", () => {
    let told = 0;
    const off = hearBit(() => told++);
    noteStepOpen("p3", "pocket", ["a", "b"]);
    pickBit("p3", "b");
    noteStepOpen("p3", "pocket", ["a", "b"]);
    expect([lastStepOpen("p3"), pickedBit("p3"), told]).toEqual(["pocket", "b", 2]);
    noteStepOpen("p3", "other", ["a"]);
    expect([lastStepOpen("p3"), pickedBit("p3"), told]).toEqual(["other", null, 3]);
    off();
    pickBit("p3", "a");
    expect(told).toBe(3);
  });
});

describe("what is asked of the core", () => {
  it("takes the step's angle, safe height and pass, as bar_reach does", () => {
    expect(reachAsk(project("p"), tool("a"), 1)).toEqual({ tool: tool("a"), angle: 90, safeHeight: 8, pass: 2 });
    expect(reachAsk(project("p"), tool("b"), -1)).toEqual({ tool: tool("b"), angle: 0 });
  });

  it("is another question when the bar, the machine, the tool or the face changes", () => {
    const p = project("p");
    const key = (of: Project, t = tool("a")) => reachKey(of, reachAsk(of, t, -1));
    expect(key(project("p"))).toBe(key(p));
    expect(key(p, tool("b"))).not.toBe(key(p));
    expect(key({ ...p, base: { ...p.base, heldOn: "inner" } })).not.toBe(key(p));
    expect(key({ ...p, machine: { ...p.machine, holderDiameter: 20 } })).not.toBe(key(p));
  });
});
