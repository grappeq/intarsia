// Tabs put where they are wanted and edges kept free of tabs, through the commands: step_add and step_update take them by place or
// by a point on the stock, step_settings names them, project_get and step_build give them back, and mirroring keeps them true.
import { describe, expect, it, vi } from "vitest";
vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));
import type { Design, Project, Ring, Tool } from "../core/types";
import { initial, reducer, type Action, type AppState, type Output } from "../state/store";
import { placesOf } from "../state/tabPlaces";
import { runCommand } from "./commands";
import type { Host } from "./host";

const endMill = { id: "m", name: "End mill", kind: "flat_end", diameter: 3.175, shankDiameter: 3.175, flutes: 1, cutting: [] } as unknown as Tool;
function app(holes: Ring[] = [], more: Design["regions"] = []) {
  const design: Design = {
    sourceName: "",
    width: 100,
    height: 80,
    scale: 1,
    mirror: false,
    regions: [
      { id: 0, outer: [[10, 10], [30, 10], [30, 30], [10, 30]], holes },
      { id: 1, outer: [[50, 10], [70, 10], [60, 30]], holes: [] },
      // An open line, beside the square's top.
      { id: 2, outer: [[10, 34], [30, 34]], holes: [], open: true },
      ...more,
    ],
  };
  let state: AppState = { ...initial, ready: true, tools: [endMill], project: { ...initial.project, design } as Project };
  const host: Host & { now(): AppState } = { state: () => state, now: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
  return host;
}
async function refused(host: Host, name: string, input: Record<string, unknown>): Promise<string | null> {
  try {
    await runCommand(name, input, host);
    return null;
  } catch (e) {
    return (e as Error).message;
  }
}
async function contour(host: Host, task: Record<string, unknown> = {}) {
  await runCommand("step_add", { type: "contour", shapeIds: [0, 1], task }, host);
  return (host as Host & { now(): AppState }).now().project.steps.at(-1)!;
}
type Described = { tabsAt?: { shape: number; at: number; x: number; y: number }[]; tabsFree?: { shape: number; from: number; to: number; fromPoint: { x: number; y: number }; toPoint: { x: number; y: number } }[]; tabsLeft?: unknown[] };

describe("step_add and step_update take tabs placed", () => {
  it("as a shape and a place on its outline, stored as given", async () => {
    const host = app();
    const step = await contour(host, { tabsBy: "hand", tabsAt: [{ shape: 0, at: 0.5 }, { shape: 1, at: 2.25 }] });
    expect(placesOf(step.task).tabsAt).toEqual([{ shape: 0, at: 0.5 }, { shape: 1, at: 2.25 }]);
  });

  it("as a point on the stock, put at the nearest point of an outline of the step's shapes", async () => {
    const host = app();
    const step = await contour(host, { tabsBy: "hand", tabsAt: [{ x: 20, y: 8 }, { x: 31, y: 25 }] });
    expect(placesOf(step.task).tabsAt).toEqual([{ shape: 0, at: 0.5 }, { shape: 0, at: 1.75 }]);
  });

  it("refuses a point further than 5 mm from every outline, naming the distance", async () => {
    const host = app();
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0], task: { tabsAt: [{ x: 20, y: 3 }] } })).toBe(
      "task.tabsAt[0]: (20, 3) is 7 mm from the nearest outline of the step's shapes (shape 0); give a point within 5 mm of one.",
    );
    // Only the step's own shapes count: shape 1 is near, but not the step's.
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0], task: { tabsAt: [{ x: 60, y: 8 }] } })).toMatch(/is 30\.\d+ mm from the nearest outline/);
  });

  it("refuses a shape the step has not, a place past the outline, and an entry of neither form", async () => {
    const host = app();
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0], task: { tabsAt: [{ shape: 1, at: 0 }] } })).toBe("task.tabsAt[0].shape: shape 1 is not one of this step's shapes (0).");
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0], task: { tabsAt: [{ shape: 0, at: 4 }] } })).toMatch(/task\.tabsAt\[0\]\.at must be a number from 0 to below 4: shape 0 has 4 points/);
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0], task: { tabsAt: [{ shape: 0, place: 1 }] } })).toBe("task.tabsAt[0] must be { shape, ring, at } or { x, y }.");
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0], task: { tabsAt: [{ x: 1 }] } })).toMatch(/must be \{ x, y \} as two numbers/);
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0], task: { tabsAt: { shape: 0, at: 1 } } })).toBe("task.tabsAt must be a list, or null.");
  });

  it("refuses them on an open line, which takes no tabs, and never puts a point given as x, y on one", async () => {
    const host = app();
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0, 2], task: { tabsAt: [{ shape: 2, at: 0.5 }] } })).toBe("task.tabsAt[0].shape: shape 2 is an open line, which takes no tabs.");
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0, 2], task: { tabsFree: [{ shape: 2, from: 0, to: 1 }] } })).toBe("task.tabsFree[0].shape: shape 2 is an open line, which takes no tabs.");
    // On the line, 4 mm from the square: put on the square.
    await runCommand("step_add", { type: "contour", shapeIds: [0, 2], task: { tabsBy: "hand", tabsAt: [{ x: 20, y: 34 }] } }, host);
    await runCommand("step_update", { id: host.now().project.steps[0].id, task: { tabsBy: "spacing", tabsFree: [{ x: 20, y: 34 }] } }, host);
    expect(placesOf(host.now().project.steps[0].task)).toEqual({ tabsAt: [{ shape: 0, at: 2.5 }], tabsFree: [{ shape: 0, from: 2, to: 3 }] });
    // Beside the line, far from the square: refused.
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0, 2], task: { tabsAt: [{ x: 20, y: 37 }] } })).toMatch(/is 7 mm from the nearest outline of the step's shapes \(shape 0\)/);
    // A step of the line alone has no outline to place on.
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [2], task: { tabsAt: [{ x: 20, y: 34 }] } })).toBe("task.tabsAt[0]: the step has no shapes with an outline to place it on.");
  });

  it("refuses them on a step that places no tabs, plainly", async () => {
    const host = app();
    expect(await refused(host, "step_add", { type: "pocket", shapeIds: [0], task: { tabsAt: [{ shape: 0, at: 1 }] } })).toBe(
      "task.tabsAt is for a contour or a flat inlay, which hold what they cut free with tabs on their shapes' outlines. A pocket has no tabs to place.",
    );
    expect(await refused(host, "step_add", { type: "vcarve", shapeIds: [0], task: { tabsFree: [] } })).toMatch(/^task\.tabsFree is for a contour or a flat inlay/);
    expect(await refused(host, "step_add", { type: "flat", shapeIds: [0], task: { insertStyle: "backer", tabsAt: [{ shape: 0, at: 1 }] } })).toMatch(/^task\.tabsAt is for loose inserts\. A flat inlay made as one plug on a backer/);
  });

  it("on a flat inlay of loose inserts", async () => {
    const host = app();
    await runCommand("step_add", { type: "flat", shapeIds: [1], task: { tabsBy: "hand", tabsAt: [{ x: 60, y: 9 }] } }, host);
    expect(placesOf(host.now().project.steps[0].task).tabsAt).toEqual([{ shape: 1, at: 0.5 }]);
  });

  it("a new step has none", async () => {
    const host = app();
    const step = await contour(host);
    expect("tabsAt" in step.task || "tabsFree" in step.task).toBe(false);
  });

  it("a list given replaces the one there; [] or null clears it, and the other list stays", async () => {
    const host = app();
    const step = await contour(host, { tabsBy: "hand", tabsAt: [{ shape: 0, at: 1 }] });
    await runCommand("step_update", { id: step.id, task: { tabsBy: "spacing", tabsFree: [{ shape: 1, from: 0, to: 1 }] } }, host);
    await runCommand("step_update", { id: step.id, task: { tabsBy: "hand", tabsAt: [{ shape: 1, at: 2 }] } }, host);
    expect(placesOf(host.now().project.steps[0].task)).toEqual({ tabsAt: [{ shape: 1, at: 2 }], tabsFree: [{ shape: 1, from: 0, to: 1 }] });
    await runCommand("step_update", { id: step.id, task: { tabsAt: [] } }, host);
    expect("tabsAt" in host.now().project.steps[0].task).toBe(false);
    await runCommand("step_update", { id: step.id, task: { tabsFree: null } }, host);
    expect("tabsFree" in host.now().project.steps[0].task).toBe(false);
  });

  it("are read against the shapes named in the same call", async () => {
    const host = app();
    const step = await contour(host);
    await runCommand("step_update", { id: step.id, shapeIds: [1], task: { tabsBy: "hand", tabsAt: [{ x: 60, y: 8 }] } }, host);
    expect(placesOf(host.now().project.steps[0].task).tabsAt).toEqual([{ shape: 1, at: 0.5 }]);
  });

  it("go when their shape is taken out of the step", async () => {
    const host = app();
    const step = await contour(host, { tabsBy: "hand", tabsAt: [{ shape: 0, at: 1 }, { shape: 1, at: 1 }] });
    await runCommand("step_update", { id: step.id, shapeIds: [1] }, host);
    expect(placesOf(host.now().project.steps[0].task).tabsAt).toEqual([{ shape: 1, at: 1 }]);
  });
});

describe("step_add and step_update take edges kept free", () => {
  it("as a stretch, or as a point on the stock: the edge there, from corner to corner", async () => {
    const host = app();
    const step = await contour(host, { tabsFree: [{ shape: 0, from: 3.5, to: 0.5 }, { x: 31, y: 20 }] });
    expect(placesOf(step.task).tabsFree).toEqual([{ shape: 0, from: 3.5, to: 0.5 }, { shape: 0, from: 1, to: 2 }]);
  });

  it("refuses a stretch whose end is past the outline", async () => {
    const host = app();
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [1], task: { tabsFree: [{ shape: 1, from: 0, to: 3 }] } })).toMatch(/task\.tabsFree\[0\]\.to must be a number from 0 to below 3/);
  });
});

describe("project_get gives them back", () => {
  it("with the x, y of each tab and of both ends of each free stretch", async () => {
    const host = app();
    const step = await contour(host, { tabsBy: "hand", tabsAt: [{ shape: 0, at: 0.5 }] });
    await runCommand("step_update", { id: step.id, task: { tabsBy: "spacing", tabsFree: [{ shape: 1, from: 0, to: 1 }] } }, host);
    const got = (await runCommand("project_get", {}, host)) as { steps: Described[] };
    expect(got.steps[0].tabsAt).toEqual([{ shape: 0, at: 0.5, x: 20, y: 10 }]);
    expect(got.steps[0].tabsFree).toEqual([{ shape: 1, from: 0, to: 1, fromPoint: { x: 50, y: 10 }, toPoint: { x: 70, y: 10 } }]);
  });

  it("and nothing for a step with none", async () => {
    const host = app();
    await contour(host);
    const got = (await runCommand("project_get", {}, host)) as { steps: Described[] };
    expect(got.steps[0]).not.toHaveProperty("tabsAt");
    expect(got.steps[0]).not.toHaveProperty("tabsFree");
    expect(got.steps[0]).not.toHaveProperty("tabsLeft");
  });

  it("with every tab the step's last files leave, while the project is as when they were made", async () => {
    const host = app();
    const step = await contour(host);
    const built = { fileName: "c.nc", tabs: [{ outline: [], at: [20, 10], placed: true }, { outline: [], at: [10.0004, 20], placed: false }] };
    const output = { stepId: step.id, project: host.now().project, parts: { pocket: { built } }, errors: [], fit: null, fitErrors: [] } as unknown as Output;
    await host.apply({ type: "setOutput", output });
    const got = (await runCommand("project_get", {}, host)) as { steps: Described[] };
    expect(got.steps[0].tabsLeft).toEqual([
      { file: "contour", x: 20, y: 10, placed: true },
      { file: "contour", x: 10, y: 20, placed: false },
    ]);
    // Changed since: not said, as it may be so no more.
    await runCommand("step_update", { id: step.id, name: "Other" }, host);
    const later = (await runCommand("project_get", {}, host)) as { steps: Described[] };
    expect(later.steps[0]).not.toHaveProperty("tabsLeft");
  });
});

describe("step_settings names them", () => {
  it("for a contour and a flat inlay, as optional settings with what an at is", async () => {
    const answer = (await runCommand("step_settings", {}, app())) as { types: { type: string; optional: string[]; settings: Record<string, string> }[] };
    for (const type of ["contour", "flat"]) {
      const one = answer.types.find((t) => t.type === type)!;
      expect(one.optional).toEqual(expect.arrayContaining(["tabsBy", "tabsAt", "tabsFree"]));
      expect(one.settings.tabsAt).toMatch(/3\.25 is a quarter of the way along the fourth edge/);
      expect(one.settings.tabsAt).toMatch(/\{ x, y \}/);
      expect(one.settings.tabsAt).toMatch(/the only tabs while tabsBy is "hand"/);
      expect(one.settings.tabsFree).toMatch(/moves off a free stretch/);
      expect(one.settings.tabsBy).toMatch(/"spacing" \(default\)/);
      expect(one.settings.tabsBy).toMatch(/"hand": only the tabs of tabsAt/);
      // What is refused is what a call gives; what is kept stays.
      expect(one.settings.tabsAt).toMatch(/A call that gives a list that is not empty is refused unless tabsBy is "hand" after that call; a list already kept is left as it is/);
      expect(one.settings.tabsFree).toMatch(/A call that gives a list that is not empty is refused if tabsBy is "hand" after that call; a list already kept is left as it is/);
      expect(one.settings.tabsBy).toMatch(/a call that gives it "hand" is refused, and "hand" kept from before it was put on a backer is left in the task, not used/);
    }
    expect(answer.types.find((t) => t.type === "pocket")!.optional).not.toContain("tabsAt");
  });
});

describe("shapes_mirror", () => {
  it("rewrites the places on the shapes mirrored, and history_undo puts both back", async () => {
    const host = app();
    const step = await contour(host, { tabsBy: "hand", tabsAt: [{ shape: 0, at: 0.25 }, { shape: 1, at: 1 }] });
    await runCommand("step_update", { id: step.id, task: { tabsBy: "spacing", tabsFree: [{ shape: 0, from: 1, to: 2 }] } }, host);
    const before = host.now().project;
    await runCommand("shapes_mirror", { ids: [0], axis: "x" }, host);
    expect(placesOf(host.now().project.steps[0].task)).toEqual({ tabsAt: [{ shape: 0, at: 2.75 }, { shape: 1, at: 1 }], tabsFree: [{ shape: 0, from: 1, to: 2 }] });
    // The tab is still 5 mm from the corner it was beside, which is now on the right.
    const got = (await runCommand("project_get", {}, host)) as { steps: Described[] };
    expect(got.steps[0].tabsAt![0]).toMatchObject({ x: 25, y: 10 });
    await runCommand("history_undo", {}, host);
    expect(host.now().project.design).toBe(before.design);
    expect(placesOf(host.now().project.steps[0].task)).toEqual(placesOf(before.steps[0].task));
  });
});

describe("history_undo", () => {
  it("of a move keeps the tabs placed since", async () => {
    const host = app();
    const step = await contour(host);
    await runCommand("shapes_move", { ids: [0], dx: 5, dy: 0 }, host);
    await runCommand("step_update", { id: step.id, task: { tabsBy: "hand", tabsAt: [{ shape: 0, at: 0.5 }] } }, host);
    await runCommand("history_undo", {}, host);
    expect(host.now().project.design!.regions[0].outer[0]).toEqual([10, 10]);
    expect(placesOf(host.now().project.steps[0].task).tabsAt).toEqual([{ shape: 0, at: 0.5 }]);
  });

  it("of a mirroring puts back the places it rewrote, and keeps those set since on another shape", async () => {
    const host = app();
    const step = await contour(host, { tabsBy: "hand", tabsAt: [{ shape: 0, at: 0.25 }] });
    await runCommand("shapes_mirror", { ids: [0], axis: "x" }, host);
    await runCommand("step_update", { id: step.id, task: { tabsAt: [{ shape: 0, at: 2.75 }, { shape: 1, at: 1 }] } }, host);
    await runCommand("history_undo", {}, host);
    expect(placesOf(host.now().project.steps[0].task).tabsAt).toEqual([{ shape: 0, at: 0.25 }, { shape: 1, at: 1 }]);
  });
});

describe("tabsBy", () => {
  it("is taken by step_add and step_update, \"spacing\" left out of the task as in the file, \"hand\" kept", async () => {
    const host = app();
    const step = await contour(host, { tabsBy: "hand" });
    expect(step.task).toMatchObject({ tabs: true, tabsBy: "hand" });
    await runCommand("step_update", { id: step.id, task: { tabsBy: "spacing" } }, host);
    expect("tabsBy" in host.now().project.steps[0].task).toBe(false);
    await runCommand("step_update", { id: step.id, task: { tabsBy: "hand" } }, host);
    await runCommand("step_update", { id: step.id, task: { tabsBy: null } }, host);
    expect("tabsBy" in host.now().project.steps[0].task).toBe(false);
    await runCommand("step_add", { type: "flat", shapeIds: [1], task: { tabsBy: "hand" } }, host);
    expect(host.now().project.steps.at(-1)!.task).toMatchObject({ tabsBy: "hand" });
  });

  it("refuses tabs placed unless by hand, and edges kept free by hand, saying what to set", async () => {
    const host = app();
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0], task: { tabsAt: [{ shape: 0, at: 1 }] } })).toBe('task.tabsAt places tabs by hand: give task.tabsBy "hand" with it.');
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0], task: { tabsBy: "hand", tabsFree: [{ shape: 0, from: 0, to: 1 }] } })).toBe(
      'task.tabsFree keeps edges free of tabs worked out, and the tabs are put by hand: give task.tabsBy "spacing" with it.',
    );
    // By what the step has after the call: set by hand before, places are taken alone; set back, they are refused.
    const step = await contour(host, { tabsBy: "hand" });
    await runCommand("step_update", { id: step.id, task: { tabsAt: [{ shape: 0, at: 1 }] } }, host);
    expect(placesOf(host.now().project.steps.at(-1)!.task).tabsAt).toEqual([{ shape: 0, at: 1 }]);
    expect(await refused(host, "step_update", { id: step.id, task: { tabsBy: "spacing", tabsAt: [{ shape: 0, at: 2 }] } })).toMatch(/give task\.tabsBy "hand"/);
    expect(await refused(host, "step_update", { id: step.id, task: { tabsFree: [{ shape: 0, from: 0, to: 1 }] } })).toMatch(/give task\.tabsBy "spacing"/);
    // Empty lists clear, whichever way.
    await runCommand("step_update", { id: step.id, task: { tabsFree: [] } }, host);
    await runCommand("step_update", { id: step.id, task: { tabsBy: "spacing", tabsAt: [] } }, host);
    expect("tabsAt" in host.now().project.steps.at(-1)!.task).toBe(false);
    // Switching the way keeps the places.
    await runCommand("step_update", { id: step.id, task: { tabsBy: "hand", tabsAt: [{ shape: 0, at: 1 }] } }, host);
    await runCommand("step_update", { id: step.id, task: { tabsBy: "spacing" } }, host);
    expect(placesOf(host.now().project.steps.at(-1)!.task).tabsAt).toEqual([{ shape: 0, at: 1 }]);
  });

  it("refuses a value that is none of the two, and by hand on a plug on a backer", async () => {
    const host = app();
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0], task: { tabsBy: "even" } })).toBe('task.tabsBy must be "spacing" or "hand".');
    expect(await refused(host, "step_add", { type: "flat", shapeIds: [0], task: { insertStyle: "backer", tabsBy: "hand" } })).toMatch(/^task\.tabsBy "hand" is for loose inserts/);
    expect(await refused(host, "step_add", { type: "pocket", shapeIds: [0], task: { tabsBy: "hand" } })).toMatch(/^task\.tabsBy is not a setting of a pocket/);
  });

  it("is given by project_get for a contour and a flat inlay, \"spacing\" where the task leaves it out", async () => {
    const host = app();
    const step = await contour(host);
    await runCommand("step_add", { type: "pocket", shapeIds: [1] }, host);
    let got = (await runCommand("project_get", {}, host)) as { steps: { tabsBy?: string }[] };
    expect(got.steps[0].tabsBy).toBe("spacing");
    expect(got.steps[1]).not.toHaveProperty("tabsBy");
    await runCommand("step_update", { id: step.id, task: { tabsBy: "hand" } }, host);
    got = (await runCommand("project_get", {}, host)) as { steps: { tabsBy?: string }[] };
    expect(got.steps[0].tabsBy).toBe("hand");
  });

  it("of a flat inlay set by hand and since made on a backer: given as spacing, and kept by later calls that do not give it", async () => {
    const host = app();
    await runCommand("step_add", { type: "flat", shapeIds: [1], task: { tabsBy: "hand" } }, host);
    const id = host.now().project.steps[0].id;
    await runCommand("step_update", { id, task: { insertStyle: "backer" } }, host);
    expect(host.now().project.steps[0].task).toMatchObject({ insertStyle: "backer", tabsBy: "hand" });
    const got = (await runCommand("project_get", {}, host)) as { steps: { tabsBy?: string }[] };
    // Cut evenly, as the page has it.
    expect(got.steps[0].tabsBy).toBe("spacing");
    // A call with a task that does not give tabsBy is not refused for the one kept.
    await runCommand("step_update", { id, task: { pocketDepth: 2.5 } }, host);
    expect(host.now().project.steps[0].task).toMatchObject({ pocketDepth: 2.5 });
    // One that gives "hand" still is.
    expect(await refused(host, "step_update", { id, task: { tabsBy: "hand" } })).toMatch(/^task\.tabsBy "hand" is for loose inserts/);
    // Made loose again, it is by hand.
    await runCommand("step_update", { id, task: { insertStyle: "loose" } }, host);
    const again = (await runCommand("project_get", {}, host)) as { steps: { tabsBy?: string }[] };
    expect(again.steps[0].tabsBy).toBe("hand");
  });

  it("by hand on a contour tied to a model's shapes is taken, as on drawn ones", async () => {
    const host = app();
    const design = host.now().project.design!;
    const model = { id: 1, fingerprint: "a".repeat(64), name: "part.step", up: "+z" as const, at: [0, 40] as [number, number], size: [40, 40, 12] as [number, number, number] };
    const tiedShape = { id: 7, outer: [[10, 50], [30, 50], [30, 70], [10, 70]] as [number, number][], holes: [], feature: { model: 1, key: "o", kind: "outline" as const, floor: 0 } };
    await host.apply({ type: "updateProject", update: (p) => ({ ...p, design: { ...design, models: [model], regions: [...design.regions, tiedShape] } }) });
    await runCommand("step_add", { type: "contour", shapeIds: [7], task: { tabsBy: "hand", tabsAt: [{ x: 20, y: 49 }] } }, host);
    const step = host.now().project.steps.at(-1)!;
    expect(step.task).toMatchObject({ tabsBy: "hand", tabsAt: [{ shape: 7, at: 0.5 }] });
  });
});

describe("tabs on a hole of a step's shape", () => {
  // The square with a hole 15 to 25, its first edge its left side, from (15, 15) up to (15, 25).
  const hole: Ring = [[15, 15], [15, 25], [25, 25], [25, 15]];

  it("are put by a point near the hole, and by the hole's number, and given back with it and their point", async () => {
    const host = app([hole]);
    const step = await contour(host, { tabsBy: "hand", tabsAt: [{ x: 16, y: 20 }, { shape: 0, ring: 1, at: 2.5 }, { shape: 0, ring: 0, at: 0.5 }] });
    expect(placesOf(step.task).tabsAt).toEqual([{ shape: 0, ring: 1, at: 0.5 }, { shape: 0, ring: 1, at: 2.5 }, { shape: 0, at: 0.5 }]);
    const got = (await runCommand("project_get", {}, host)) as { steps: Described[] };
    expect(got.steps[0].tabsAt).toEqual([
      { shape: 0, ring: 1, at: 0.5, x: 15, y: 20 },
      { shape: 0, ring: 1, at: 2.5, x: 25, y: 20 },
      { shape: 0, at: 0.5, x: 20, y: 10 },
    ]);
  });

  it("keep a hole's edge free by a point near it, given back with the ring", async () => {
    const host = app([hole]);
    const step = await contour(host, { tabsFree: [{ x: 24, y: 20 }] });
    expect(placesOf(step.task).tabsFree).toEqual([{ shape: 0, ring: 1, from: 2, to: 3 }]);
    const got = (await runCommand("project_get", {}, host)) as { steps: Described[] };
    expect(got.steps[0].tabsFree).toEqual([{ shape: 0, ring: 1, from: 2, to: 3, fromPoint: { x: 25, y: 25 }, toPoint: { x: 25, y: 15 } }]);
  });

  it("refuse a hole the shape has not, and a place past the hole's points", async () => {
    const host = app([hole]);
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0], task: { tabsBy: "hand", tabsAt: [{ shape: 0, ring: 2, at: 0.5 }] } })).toBe(
      "task.tabsAt[0].ring must be 0 for the outline or a hole's number from 1: shape 0 has 1 hole.",
    );
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0], task: { tabsBy: "hand", tabsAt: [{ shape: 0, ring: 0.5, at: 0.5 }] } })).toMatch(/ring must be 0/);
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0], task: { tabsBy: "hand", tabsAt: [{ shape: 0, ring: 1, at: 4 }] } })).toBe(
      "task.tabsAt[0].at must be a number from 0 to below 4: hole 1 of shape 0 has 4 points and 4 edges, edge i from point i to the next.",
    );
  });

  it("refuse a point by a hole another shape of the step fills, naming the hole the step does not cut", async () => {
    const host = app([hole], [{ id: 3, outer: [...hole].reverse(), holes: [] }]);
    expect(await refused(host, "step_add", { type: "contour", shapeIds: [0, 3], task: { tabsBy: "hand", tabsAt: [{ x: 16, y: 20 }] } })).toBe(
      "task.tabsAt[0]: (16, 20) is by hole 1 of shape 0, which the step does not cut, as it cuts its shapes as one area; give a point by an outline it cuts.",
    );
    // The frame alone: its hole is cut.
    const step = await runCommand("step_add", { type: "contour", shapeIds: [0], task: { tabsBy: "hand", tabsAt: [{ x: 16, y: 20 }] } }, host);
    expect(step).toBeTruthy();
    expect(placesOf(host.now().project.steps.at(-1)!.task).tabsAt).toEqual([{ shape: 0, ring: 1, at: 0.5 }]);
  });
});
