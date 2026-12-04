// The three ways a step's tabs are set, None, Evenly and By hand, as the tiles of its Tabs section set them; what each uses of the
// places; a click on a placed tab; and "Start from the even ones".

import { describe, expect, it } from "vitest";
import type { BuiltTab, Design, DesignRegion, Project, Ring, Step, TabAt, TabFree } from "../core/types";
import { DEFAULT_SETUP, newProject, newStep } from "./model";
import {
  asEvenly,
  evenShown,
  modeOffered,
  placesOf,
  placesOfTabs,
  placesUsed,
  startFromEven,
  tabClicked,
  tabsByUsed,
  tabsShown,
  tabsWay,
  withEvenStart,
  withPlaces,
  withTabsWay,
  withUsedCleared,
} from "./tabPlaces";

const square: Ring = [[10, 10], [30, 10], [30, 30], [10, 30]];
const region = (id: number, outer: Ring): DesignRegion => ({ id, outer, holes: [] });
const design = (regions: DesignRegion[]): Design => ({ sourceName: "", width: 100, height: 80, scale: 1, mirror: false, regions });
const at: TabAt[] = [{ shape: 0, at: 0.5 }, { shape: 0, at: 1.5 }];
const free: TabFree[] = [{ shape: 0, from: 2, to: 3 }];
function contour(places = true): Step {
  const step = newStep("contour", [0], [], DEFAULT_SETUP);
  return { ...step, id: "c", task: places ? withPlaces({ ...step.task, tabs: true } as Step["task"], at, free) : ({ ...step.task, tabs: true } as Step["task"]) };
}

describe("the tiles", () => {
  it("each set tabs and tabsBy, and keep what is placed and what is kept free", () => {
    const task = contour().task;
    expect(tabsWay(task)).toBe("evenly");
    const none = withTabsWay(task, "none");
    expect(none).toMatchObject({ tabs: false });
    expect(tabsWay(none)).toBe("none");
    const hand = withTabsWay(none, "hand");
    expect(hand).toMatchObject({ tabs: true, tabsBy: "hand" });
    expect(tabsWay(hand)).toBe("hand");
    // Evenly leaves tabsBy out, as the file does.
    const even = withTabsWay(hand, "evenly");
    expect(even).toMatchObject({ tabs: true });
    expect("tabsBy" in even).toBe(false);
    for (const t of [none, hand, even]) expect(placesOf(t)).toEqual({ tabsAt: at, tabsFree: free });
  });

  it("set a plug's blank and a V-carve inlay's evenly at most: they take no places", () => {
    const backer = newStep("flat", [0], [], DEFAULT_SETUP);
    const plug = { ...backer.task, insertStyle: "backer" as const };
    expect(withTabsWay(plug, "hand")).toMatchObject({ tabs: true });
    expect("tabsBy" in withTabsWay(plug, "hand")).toBe(false);
    expect(tabsWay({ ...plug, tabs: true, tabsBy: "hand" } as Step["task"])).toBe("evenly");
    const vcarve = newStep("vcarve", [0], [], DEFAULT_SETUP).task;
    expect(tabsWay(withTabsWay(vcarve, "evenly"))).toBe("evenly");
    expect(tabsWay(withTabsWay(vcarve, "none"))).toBe("none");
    // A task without tabs is as it was.
    const pocket = newStep("pocket", [0], [], DEFAULT_SETUP).task;
    expect(withTabsWay(pocket, "hand")).toBe(pocket);
    expect(tabsWay(pocket)).toBe("none");
  });

  it("offer the mode of the drawing their way uses only", () => {
    const even = contour().task;
    expect([modeOffered(even, "free"), modeOffered(even, "place")]).toEqual([true, false]);
    const hand = withTabsWay(even, "hand");
    expect([modeOffered(hand, "free"), modeOffered(hand, "place")]).toEqual([false, true]);
    const none = withTabsWay(even, "none");
    expect([modeOffered(none, "free"), modeOffered(none, "place")]).toEqual([false, false]);
  });
});

describe("what each way uses of the places", () => {
  it("by hand those placed, evenly the edges kept free, none without tabs; Clear takes only those", () => {
    const even = contour().task;
    const hand = withTabsWay(even, "hand");
    expect(placesUsed(even)).toEqual({ tabsAt: [], tabsFree: free });
    expect(placesUsed(hand)).toEqual({ tabsAt: at, tabsFree: [] });
    expect(placesUsed(withTabsWay(even, "none"))).toEqual({ tabsAt: [], tabsFree: [] });
    expect(placesOf(withUsedCleared(even))).toEqual({ tabsAt: at, tabsFree: [] });
    expect(placesOf(withUsedCleared(hand))).toEqual({ tabsAt: [], tabsFree: free });
  });
});

describe("a click in Place a tab", () => {
  it("on a placed tab takes that one off, and the others stay", () => {
    const d = design([region(0, square)]);
    const step = { ...contour(), task: withTabsWay(withPlaces(contour().task, [...at, { shape: 0, at: 2.5 }], free), "hand") };
    // On the tab at 1.5: (30, 20), clicked 1 mm off it.
    const off = tabClicked(d, step, [31, 20], 3);
    expect(placesOf(off.task).tabsAt).toEqual([{ shape: 0, at: 0.5 }, { shape: 0, at: 2.5 }]);
    expect(placesOf(off.task).tabsFree).toEqual(free);
    // Elsewhere on the outline: one more.
    expect(placesOf(tabClicked(d, step, [10, 20], 3).task).tabsAt).toHaveLength(4);
  });
});

describe("Start from the even ones", () => {
  const d = design([region(0, square), region(1, [[50, 10], [70, 10], [60, 30]])]);
  const project = (step: Step): Project => ({ ...newProject("T"), design: d, steps: [step] });
  const tab = (x: number, y: number): BuiltTab => ({ outline: [], at: [x, y], placed: false });

  it("puts each tab the core leaves evenly at the nearest point of an outline, as an agent's x, y is", () => {
    // Tabs as a 3.175 mm tool leaves them, 1.5875 mm out from the square's sides.
    const tabs = [tab(20, 10 - 1.5875), tab(30 + 1.5875, 20), tab(20, 30 + 1.5875)];
    expect(placesOfTabs(d, { regionIds: [0] }, tabs)).toEqual([{ shape: 0, at: 0.5 }, { shape: 0, at: 1.5 }, { shape: 0, at: 2.5 }]);
    // Two that come to one place are one; the step's own shapes only.
    expect(placesOfTabs(d, { regionIds: [0] }, [tab(20, 9), tab(20, 8.5), tab(60, 9)])).toHaveLength(2);
  });

  it("builds the step evenly, with its free edges, and replaces what is placed with what that leaves", async () => {
    const step = { ...contour(), task: withTabsWay(contour().task, "hand") };
    let asked: { project: Project; stepId: string; part: string } | null = null;
    const got = await startFromEven(project(step), step, async (p, stepId, part) => {
      asked = { project: p, stepId, part };
      return { built: { tabs: [tab(20, 8.4125), tab(31.5875, 20)] } };
    });
    expect(got).toEqual({ tabsAt: [{ shape: 0, at: 0.5 }, { shape: 0, at: 1.5 }] });
    expect(asked!.stepId).toBe("c");
    expect(asked!.part).toBe("pocket");
    const built = asked!.project.steps[0].task;
    expect(tabsWay(built)).toBe("evenly");
    expect(placesUsed(built).tabsFree).toEqual(free);
    // The project itself is not changed.
    expect(tabsWay(step.task)).toBe("hand");
    expect(asEvenly(project(step), "other").steps[0]).toBe(step);
  });

  it("builds a flat inlay's inserts, and says in a short line when it cannot", async () => {
    const flat = newStep("flat", [0], [], DEFAULT_SETUP);
    const step = { ...flat, task: withTabsWay({ ...flat.task, tabs: true } as Step["task"], "hand") };
    let part = "";
    await startFromEven(project(step), step, async (_p, _id, which) => {
      part = which;
      return { built: { tabs: [] } };
    });
    expect(part).toBe("plug");
    expect(await startFromEven(project(step), step, async () => ({ built: { tabs: [] } }))).toEqual({ failed: "Evenly leaves no tabs." });
    // The core's first reason says what to mend.
    const short = new Error('The cut goes 18.2 mm deep, but the cutting edges of "T1" are only 12 mm long.\nNo V-bit is chosen.');
    expect(await startFromEven(project(step), step, async () => Promise.reject(short))).toEqual({
      failed: 'Could not work them out: The cut goes 18.2 mm deep, but the cutting edges of "T1" are only 12 mm long.',
    });
    expect(await startFromEven(project(step), step, async () => Promise.reject(new Error("")))).toEqual({ failed: "Could not work them out." });
    expect(await startFromEven({ ...project(step), design: null }, step, async () => ({ built: { tabs: [] } }))).toEqual({ failed: "No outlines to place on." });
  });
});

describe("the Tabs section", () => {
  it("of a contour and of loose inserts: three tiles, and under the one chosen its size and what it sets on the drawing", () => {
    const even = contour().task;
    expect(tabsShown(even)).toEqual({ ways: ["none", "evenly", "hand"], chosen: "evenly", size: true, spacing: true, places: true, vbit: false });
    expect(tabsShown(withTabsWay(even, "hand"))).toEqual({ ways: ["none", "evenly", "hand"], chosen: "hand", size: true, spacing: false, places: true, vbit: false });
    expect(tabsShown(withTabsWay(even, "none"))).toMatchObject({ chosen: "none", size: false, places: false });
    const flat = newStep("flat", [0], [], DEFAULT_SETUP).task;
    expect(tabsShown(withTabsWay(flat, "hand"))).toMatchObject({ ways: ["none", "evenly", "hand"], chosen: "hand", places: true });
  });

  it("of a contour tied to a model: the same, By hand with its controls", () => {
    const tied = { ...withTabsWay(contour().task, "hand"), fromModel: {} } as Step["task"];
    expect(tabsShown(tied)).toEqual({ ways: ["none", "evenly", "hand"], chosen: "hand", size: true, spacing: false, places: true, vbit: false });
    expect(modeOffered(tied, "place")).toBe(true);
  });

  it("of a plug's blank: None and Evenly, never By hand", () => {
    const flat = newStep("flat", [0], [], DEFAULT_SETUP).task;
    const blank = { ...flat, insertStyle: "backer", tabs: true, tabsBy: "hand" } as Step["task"];
    expect(tabsShown(blank)).toEqual({ ways: ["none", "evenly"], chosen: "evenly", size: true, spacing: true, places: false, vbit: false });
  });

  it("of a contour cut with a V-bit: None and Evenly, no fields, nothing on the drawing, and the warning while tabs are on", () => {
    const even = contour().task;
    const warned = { ways: ["none", "evenly"], chosen: "evenly", size: false, spacing: false, places: false, vbit: true };
    expect(tabsShown(even, true)).toEqual(warned);
    // Set by hand before the V-bit was chosen: shown as on, to be turned off.
    expect(tabsShown(withTabsWay(even, "hand"), true)).toEqual(warned);
    expect(tabsShown(withTabsWay(even, "none"), true)).toEqual({ ways: ["none", "evenly"], chosen: "none", size: false, spacing: false, places: false, vbit: false });
  });
});

describe("tabsByUsed", () => {
  it("is hand only where the step takes places and is set so: a flat inlay since made on a backer is cut evenly", () => {
    expect(tabsByUsed(withTabsWay(contour().task, "hand"))).toBe("hand");
    expect(tabsByUsed(contour().task)).toBe("spacing");
    // Turned off, it is still set so for when it is turned on.
    expect(tabsByUsed({ ...withTabsWay(contour().task, "hand"), tabs: false } as Step["task"])).toBe("hand");
    const flat = newStep("flat", [0], [], DEFAULT_SETUP).task;
    const hand = withTabsWay({ ...flat, tabs: true } as Step["task"], "hand");
    expect(tabsByUsed(hand)).toBe("hand");
    expect(tabsByUsed({ ...hand, insertStyle: "backer" } as Step["task"])).toBe("spacing");
  });
});

describe("what Start from the even ones comes to", () => {
  const d = design([region(0, square)]);
  const got: TabAt[] = [{ shape: 0, at: 0.25 }];
  const with_ = (step: Step): Project => ({ ...newProject("T"), design: d, steps: [step] });

  it("is put while the step is there and by hand, keeping what it keeps free", () => {
    const hand = { ...contour(), task: withTabsWay(contour().task, "hand") };
    const after = withEvenStart(with_(hand), "c", got);
    expect(placesOf(after.steps[0].task)).toEqual({ tabsAt: got, tabsFree: free });
  });

  it("is dropped when the step has gone, or its tabs are no longer by hand", () => {
    const hand = { ...contour(), task: withTabsWay(contour().task, "hand") };
    const gone = with_(hand);
    expect(withEvenStart(gone, "other", got)).toBe(gone);
    for (const way of ["evenly", "none"] as const) {
      const p = with_({ ...hand, task: withTabsWay(hand.task, way) });
      expect(withEvenStart(p, "c", got)).toBe(p);
    }
  });

  it("shows its line only on the step, set the way, it was pressed on", () => {
    const failed = { stepId: "c", way: "hand" as const, busy: false, failed: "Evenly leaves no tabs." };
    expect(evenShown(failed, "c", "hand")).toEqual({ busy: false, failed: "Evenly leaves no tabs." });
    expect(evenShown(failed, "c", "evenly")).toEqual({ busy: false, failed: null });
    expect(evenShown(failed, "d", "hand")).toEqual({ busy: false, failed: null });
    expect(evenShown({ stepId: "c", way: "hand", busy: true }, "c", "hand")).toEqual({ busy: true, failed: null });
    expect(evenShown({ stepId: "c", way: "hand", busy: true }, "d", "hand")).toEqual({ busy: false, failed: null });
    expect(evenShown(null, "c", "hand")).toEqual({ busy: false, failed: null });
  });
});

describe("Place a tab on a contour tied to a model", () => {
  it("puts a tab on the model's shape, in the stock's millimetres, also in a drawing mirrored", () => {
    const shape: DesignRegion = { ...region(5, square), feature: { model: 1, key: "o", kind: "outline", floor: 0 } };
    const d = { ...design([shape]), mirror: true, scale: 2 };
    const tied: Step = { ...contour(false), regionIds: [5], task: { ...withTabsWay(contour(false).task, "hand"), fromModel: {} } as Step["task"] };
    const placed = tabClicked(d, tied, [20, 9], 3);
    expect(placesOf(placed.task).tabsAt).toEqual([{ shape: 5, at: 0.5 }]);
    // From the tabs the core leaves on it.
    expect(placesOfTabs(d, tied, [{ at: [31.5875, 20] }])).toEqual([{ shape: 5, at: 1.5 }]);
  });
});
