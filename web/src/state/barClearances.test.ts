// What the 3D views ask for a bar's clearances: the bit, the angle the view shows, and a key that changes when the answer may.

import { describe, expect, it } from "vitest";

import type { Project, Tool } from "../core/types";
import { lieKey, lieOfAngle } from "../model/lie";
import { angleShown, clearancesAsk, clearancesKey, noteStepShown } from "./barClearances";
import { bitShown, noteStepOpen, pickBit } from "./reachBit";

const tool = (id: string) => ({ id, name: id }) as Tool;
const project = (id = "c", more: Record<string, unknown> = {}) =>
  ({
    id,
    base: { held: "axis" },
    machine: {},
    setup: { safeHeight: 5, finishAllowance: 0.1 },
    design: { width: 100, height: 20, scale: 1, regions: [] },
    tools: [tool("a"), tool("b")],
    steps: [
      { id: "turn", task: { type: "turn", to: 90 } },
      { id: "pocket", task: { type: "pocket", clearingToolIds: ["a"] } },
      { id: "off", task: { type: "part_off", model: 1, toolId: null } },
    ],
    ...more,
  }) as unknown as Project;

describe("the question for a bar's clearances", () => {
  it("is for the open step's bit, then the one looked at, and with neither for no bit", () => {
    const p = project("which");
    const asked = () => {
      const { toolId, at } = bitShown(p, []);
      const asked = clearancesAsk(p, p.tools.find((t) => t.id === toolId) as Tool | undefined, at, "").ask.tool;
      return (asked as Tool | undefined)?.id;
    };
    expect(asked()).toBeUndefined();
    noteStepOpen(p.id, "pocket");
    expect(asked()).toBe("a");
    pickBit(p.id, "b");
    expect(asked()).toBe("b");
    pickBit(p.id, null);
    expect(asked()).toBeUndefined();
  });

  it("keeps a bit picked by hand when a view of the same step is made again, and drops it for another step", () => {
    const p = project("again");
    noteStepShown(p.id, p.steps[1]);
    pickBit(p.id, "b");
    noteStepShown(p.id, p.steps[1]);
    expect(bitShown(p, []).toolId).toBe("b");
    noteStepShown(p.id, p.steps[2]);
    expect(bitShown(p, []).toolId).toBeNull();
  });

  it("is at the angle the view shows, which the depth is then of", () => {
    const p = project();
    const at = (deg: number) => lieKey(lieOfAngle(deg));
    expect(angleShown(p, "")).toBe(0);
    expect(angleShown(p, at(90))).toBe(90);
    expect(angleShown(p, at(180))).toBeNull();
    expect(clearancesAsk(p, tool("a"), 1, "")).toMatchObject({ ask: { angle: 0 }, upShown: true });
    // A view that lies as no turn of the list: the step's angle is asked, and no depth is of what is seen.
    expect(clearancesAsk(p, tool("a"), 1, at(180))).toMatchObject({ ask: { angle: 90 }, upShown: false });
  });

  it("has another key when the finishing allowance or a parting off with the bit changes", () => {
    const p = project();
    const key = (q: Project) => clearancesKey(q, clearancesAsk(q, tool("a"), 1, "").ask);
    expect(key(project())).toBe(key(p));
    expect(key(project("c", { setup: { safeHeight: 5, finishAllowance: 0.5 } }))).not.toBe(key(p));
    const parts = project("c", { steps: p.steps.map((s) => (s.id === "off" ? { ...s, task: { ...s.task, toolId: "a" } } : s)) });
    expect(key(parts)).not.toBe(key(p));
    // A pocket clears round a part where its outline has an area open to the waste.
    const outline = (open: boolean) => project("c", { design: { ...p.design!, regions: [{ id: 1, outer: [], holes: [], feature: { kind: "outline", areas: [{ open }] } }] } } as never);
    expect(key(outline(true))).not.toBe(key(outline(false)));
    // The other shapes of the drawing are not read.
    expect(key(project("c", { design: { ...p.design!, regions: [{ id: 1, outer: [], holes: [] }] } }))).toBe(key(p));
  });
});
