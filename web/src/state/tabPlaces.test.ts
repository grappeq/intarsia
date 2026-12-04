// Tabs put where they are wanted and edges kept free: places on outlines, and what keeps them true as the shapes change.

import { describe, expect, it } from "vitest";
import type { Design, DesignRegion, Project, Ring, Step, TabAt, TabFree } from "../core/types";
import { mirrorShapes, moveShapes, rotateShapes, scaleShapes, stretchShapes } from "./arrange";
import { DEFAULT_SETUP, newProject, newStep } from "./model";
import {
  corners,
  droppedWords,
  edgeAround,
  escapeOnMode,
  followPlaces,
  freeClicked,
  freeRun,
  freshTabs,
  inFree,
  isPlace,
  mirroredFree,
  mirroredPlace,
  mirrorProject,
  nearestPlace,
  placePoint,
  placesAfterUndo,
  placesNormalised,
  placesOf,
  placesWords,
  pointOnRing,
  ringFollows,
  stepOutlines,
  stepsWithPlacesKept,
  tabClicked,
  takesPlaces,
  tabsPlaceable,
  withPlaces,
  withTabsWay,
} from "./tabPlaces";

const square: Ring = [[10, 10], [30, 10], [30, 30], [10, 30]];
const region = (id: number, outer: Ring, more: Partial<DesignRegion> = {}): DesignRegion => ({ id, outer, holes: [], ...more });
const design = (regions: DesignRegion[], more: Partial<Design> = {}): Design => ({ sourceName: "", width: 100, height: 80, scale: 1, mirror: false, regions, ...more });
const near = (a: number[], b: number[]) => expect(Math.hypot(a[0] - b[0], a[1] - b[1])).toBeLessThan(1e-6);

/** A circle of `n` short segments, counter-clockwise. */
const circle = (cx: number, cy: number, r: number, n: number): Ring => Array.from({ length: n }, (_, i) => [cx + r * Math.cos((2 * Math.PI * i) / n), cy + r * Math.sin((2 * Math.PI * i) / n)] as [number, number]);

/** A slot: two straight sides joined by half circles of short segments. */
function slot(): Ring {
  const out: Ring = [];
  for (let i = 0; i <= 16; i++) out.push([60 + 10 * Math.cos(-Math.PI / 2 + (Math.PI * i) / 16), 20 + 10 * Math.sin(-Math.PI / 2 + (Math.PI * i) / 16)]);
  for (let i = 0; i <= 16; i++) out.push([20 + 10 * Math.cos(Math.PI / 2 + (Math.PI * i) / 16), 20 + 10 * Math.sin(Math.PI / 2 + (Math.PI * i) / 16)]);
  return out;
}

const contour = (regionIds: number[], places: { tabsAt?: TabAt[]; tabsFree?: TabFree[] } = {}): Step => {
  const step = newStep("contour", regionIds, [], DEFAULT_SETUP);
  return { ...step, task: withPlaces(step.task, places.tabsAt ?? [], places.tabsFree ?? []) };
};

describe("the point of a place", () => {
  it("is the edge and the fraction along it, the last edge back to the first point", () => {
    near(pointOnRing(square, 0), [10, 10]);
    near(pointOnRing(square, 0.5), [20, 10]);
    near(pointOnRing(square, 3.25), [10, 25]);
    near(pointOnRing(square, 3.999999), [10, 10.00002]);
  });

  it("is placed on the board as the canvas places the shape: scaled and mirrored, a model's shape as it is", () => {
    const d = design([region(0, square)], { scale: 2, mirror: true });
    near(placePoint(d, d.regions[0], 0.5), [(100 - 20) * 2, 20]);
    const model = region(1, square, { feature: { model: 0, key: "k", kind: "outline", floor: 0 } });
    near(placePoint(d, model, 0.5), [20, 10]);
  });

  it("is a place only from 0 to below the number of points; an open line has none, as the core leaves no tabs on it", () => {
    const shape = region(0, square);
    expect([0, 3.99, 4, -0.1, NaN].map((at) => isPlace(shape, at))).toEqual([true, true, false, false, false]);
    const line = region(1, [[0, 0], [10, 0], [10, 10]], { open: true });
    expect([0, 0.5, 1, 2].map((at) => isPlace(line, at))).toEqual([false, false, false, false]);
  });
});

describe("the nearest place to a point", () => {
  it("is the shape, the place and the distance, among the shapes given", () => {
    const d = design([region(0, square), region(1, [[50, 10], [70, 10], [70, 30], [50, 30]])]);
    const found = nearestPlace(d, d.regions, [20, 7])!;
    expect(found.shape).toBe(0);
    expect(found.at).toBeCloseTo(0.5);
    expect(found.distance).toBeCloseTo(3);
    expect(nearestPlace(d, [d.regions[1]], [20, 7])!.shape).toBe(1);
    expect(nearestPlace(d, [], [20, 7])).toBeNull();
  });

  it("is measured on the board, where the drawing is scaled and mirrored", () => {
    const d = design([region(0, square)], { scale: 2, mirror: true });
    // On the board the bottom side runs from x 140 to 180 at y 20.
    const found = nearestPlace(d, d.regions, [170, 18])!;
    expect(found.distance).toBeCloseTo(2);
    near(placePoint(d, d.regions[0], found.at), [170, 20]);
  });

  it("is never on an open line, though it is nearer", () => {
    const line = region(1, [[10, 8], [30, 8]], { open: true });
    const d = design([region(0, square), line]);
    const found = nearestPlace(d, d.regions, [20, 7])!;
    expect(found.shape).toBe(0);
    expect(found.distance).toBeCloseTo(3);
    expect(nearestPlace(d, [line], [20, 7])).toBeNull();
  });

  it("on the closing point of a ring is place 0, not the number of points", () => {
    const d = design([region(0, square)]);
    expect(nearestPlace(d, d.regions, [9, 9])!.at).toBe(0);
  });
});

describe("the edge round a place", () => {
  it("of a square is its side", () => {
    expect(edgeAround(region(0, square), 1.5)).toEqual({ from: 1, to: 2 });
    expect(edgeAround(region(0, square), 3.5)).toEqual({ from: 3, to: 0 });
  });

  it("of a smooth arc of short segments is the whole arc, from corner to corner", () => {
    const shape = region(0, slot());
    // Each point of a half circle of 16 segments turns by about 11 degrees, and so does each where it meets a straight side: the slot has no corner.
    expect(corners(shape)).toEqual([]);
    // A D: a half circle closed by a straight side has two corners, where the side meets the arc.
    const d: Ring = Array.from({ length: 17 }, (_, i) => [20 * Math.cos(-Math.PI / 2 + (Math.PI * i) / 16), 20 * Math.sin(-Math.PI / 2 + (Math.PI * i) / 16)] as [number, number]);
    const half = region(1, d);
    expect(corners(half)).toEqual([0, 16]);
    expect(edgeAround(half, 3.4)).toEqual({ from: 0, to: 16 });
    expect(edgeAround(half, 16.5)).toEqual({ from: 16, to: 0 });
    // A straight side of the slot, and an arc of it, each from where it meets the other: no corner, so the whole outline.
    expect(edgeAround(shape, 20)).toEqual({ from: 0, to: 0 });
  });

  it("of a shape with no corner is the whole outline", () => {
    const round = region(0, circle(0, 0, 10, 48));
    expect(edgeAround(round, 17.3)).toEqual({ from: 0, to: 0 });
    expect(inFree({ from: 0, to: 0 }, 30)).toBe(true);
  });

  it("holds the places from one end to the other, round past the last point", () => {
    expect([0.5, 1, 2, 2.5].map((at) => inFree({ from: 1, to: 2 }, at))).toEqual([false, true, true, false]);
    expect([3.5, 0.2, 1.5].map((at) => inFree({ from: 3, to: 1 }, at))).toEqual([true, true, false]);
  });
});

describe("a mirrored shape's places", () => {
  it("are the mirror images of their points", () => {
    for (const axis of ["x", "y"] as const) {
      const d = design([region(0, square), region(1, [[40, 10], [55, 12], [50, 30]])]);
      const mirrored = mirrorShapes(d, [0, 1], axis);
      for (const r of d.regions) {
        const after = mirrored.regions.find((m) => m.id === r.id)!;
        const n = r.outer.length;
        for (const at of [0, 0.25, 1.5, n - 0.5]) {
          const p = pointOnRing(r.outer, at);
          // The box of both shapes together is x 10 to 55, y 10 to 30.
          const image = axis === "x" ? [65 - p[0], p[1]] : [p[0], 40 - p[1]];
          near(pointOnRing(after.outer, mirroredPlace(n, at)), image);
        }
      }
    }
  });

  it("come back as they were when mirrored twice", () => {
    for (const at of [0, 0.25, 2.5, 3.75]) expect(mirroredPlace(4, mirroredPlace(4, at))).toBeCloseTo(at, 9);
    expect(mirroredFree(4, mirroredFree(4, { shape: 0, from: 3.5, to: 1.25 }))).toEqual({ shape: 0, from: 3.5, to: 1.25 });
    // A free stretch keeps its stretch of the outline: its ends change places.
    const free = mirroredFree(4, { shape: 0, from: 1, to: 2 });
    expect(free).toEqual({ shape: 0, from: 1, to: 2 });
  });

  it("are rewritten with the shapes in mirrorProject, an open line mirrored beside them", () => {
    const line = region(1, [[40, 10], [50, 10], [60, 20]], { open: true });
    const project: Project = { ...newProject("T"), design: design([region(0, square), line]), steps: [contour([0, 1], { tabsAt: [{ shape: 0, at: 0.25 }], tabsFree: [{ shape: 0, from: 1, to: 2.5 }] })] };
    const after = mirrorProject(project, [0, 1], "x");
    expect(placesOf(after.steps[0].task)).toEqual({ tabsAt: [{ shape: 0, at: 2.75 }], tabsFree: [{ shape: 0, from: 0.5, to: 2 }] });
    // The tab's point is the mirror image of where it was.
    const p = pointOnRing(square, 0.25);
    near(pointOnRing(after.design!.regions[0].outer, 2.75), [10 + 60 - p[0], p[1]]);
    // Nothing to mirror: the same project.
    expect(mirrorProject(project, [], "x")).toBe(project);
  });

  it("follow a drawing an older app mirrored as a whole, once normalised", () => {
    const d = design([region(0, square)], { mirror: true });
    const steps = placesNormalised([contour([0], { tabsAt: [{ shape: 0, at: 0.25 }] })], d);
    expect(placesOf(steps[0].task).tabsAt).toEqual([{ shape: 0, at: 2.75 }]);
    const plain = [contour([0], { tabsAt: [{ shape: 0, at: 0.25 }] })];
    expect(placesNormalised(plain, design([region(0, square)]))).toBe(plain);
  });
});

describe("moving, scaling, stretching and turning", () => {
  it("keep a place on the same spot of the shape: the same fraction along the same side", () => {
    const d = design([region(0, [[10, 10], [30, 10], [35, 30], [10, 25]])]);
    const at = 1.4;
    const before = pointOnRing(d.regions[0].outer, at);
    const changes = [moveShapes(d, [0], 7, -3), scaleShapes(d, [0], 2, "left"), stretchShapes(d, [0], 3, 0.5, [0, 0]), rotateShapes(d, [0], 37)];
    for (const after of changes) {
      const ring = after.regions[0].outer;
      expect(ring.length).toBe(4);
      // Still 40% of the way from the shape's second corner to its third, wherever those went.
      const [a, b] = [ring[1], ring[2]];
      near(pointOnRing(ring, at), [a[0] + 0.4 * (b[0] - a[0]), a[1] + 0.4 * (b[1] - a[1])]);
    }
    expect(before).toEqual([32, 18]);
  });
});

describe("places a step no longer has", () => {
  it("go: of a shape it has not, or the drawing has not, or past the end of an outline", () => {
    const d = design([region(0, square), region(1, [[40, 10], [50, 10], [45, 20]])]);
    const step = contour([0], { tabsAt: [{ shape: 0, at: 1 }, { shape: 1, at: 1 }, { shape: 0, at: 4 }], tabsFree: [{ shape: 2, from: 0, to: 1 }] });
    const [kept] = stepsWithPlacesKept([step], d);
    expect(placesOf(kept.task)).toEqual({ tabsAt: [{ shape: 0, at: 1 }], tabsFree: [] });
    expect("tabsFree" in kept.task).toBe(false);
    const fine = [contour([0], { tabsAt: [{ shape: 0, at: 1 }] })];
    expect(stepsWithPlacesKept(fine, d)).toBe(fine);
  });

  it("go from an open line, which takes no tabs", () => {
    const d = design([region(0, square), region(1, [[40, 10], [50, 10], [60, 20]], { open: true })]);
    const step = contour([0, 1], { tabsAt: [{ shape: 0, at: 1 }, { shape: 1, at: 0.5 }], tabsFree: [{ shape: 1, from: 0, to: 2 }] });
    const [kept] = stepsWithPlacesKept([step], d);
    expect(placesOf(kept.task)).toEqual({ tabsAt: [{ shape: 0, at: 1 }], tabsFree: [] });
  });
});

describe("a ring written anew", () => {
  const model = (outer: Ring): DesignRegion => region(5, outer, { feature: { model: 0, key: "k", kind: "outline", floor: 0 } });

  it("is followed where it holds the same points, perhaps starting at another one", () => {
    const old = [[0, 0], [20, 0], [20, 10], [0, 10]] as Ring;
    expect(ringFollows(old, old.map(([x, y]) => [x + 0.0001, y]))).toBe(0);
    expect(ringFollows(old, [old[2], old[3], old[0], old[1]])).toBe(2);
    // Other points, another number of them, the same points the other way round, an open line from its other end: none of it.
    expect(ringFollows(old, [[0, 0], [21, 0], [21, 10], [0, 10]])).toBeNull();
    expect(ringFollows(old, old.slice(0, 3))).toBeNull();
    expect(ringFollows(old, [...old].reverse())).toBeNull();
    expect(ringFollows(old, [old[1], old[2], old[3], old[0]], true)).toBeNull();
  });

  it("is followed where the part was turned: a place stays on its spot of the part, though the outline looks the same either way", () => {
    // A part 20 by 10 at the stock's corner, its outline as the core gives it; then turned half round about the middle of its box.
    const part = { id: 0, fingerprint: "f", name: "p", up: "+z" as const, at: [0, 0] as [number, number], size: [20, 10, 5] as [number, number, number] };
    const old = model([[0, 0], [20, 0], [20, 10], [0, 10]]);
    const before: Project = { ...newProject("T"), design: design([old], { models: [part] }), steps: [contour([5], { tabsAt: [{ shape: 5, at: 0.25 }] })] };
    const turned = { ...part, turn: 180 };
    // Written anew for the turned part, starting at its lower left: the old point 2 is now first.
    const fresh = model([[0, 0], [20, 0], [20, 10], [0, 10]]);
    const after = followPlaces(before, { ...before, design: design([fresh], { models: [turned] }) });
    // The tab was 5 mm along the bottom from the lower left; turned with the part, it is 5 mm from the upper right along the top.
    const [tab] = placesOf(after.project.steps[0].task).tabsAt;
    near(pointOnRing(fresh.outer, tab.at), [15, 10]);
  });

  it("takes the places with it, or drops them, and says how many", () => {
    const old = model([[0, 0], [20, 0], [20, 10], [0, 10]]);
    const before: Project = { ...newProject("T"), design: design([old]), steps: [contour([5], { tabsAt: [{ shape: 5, at: 0.5 }], tabsFree: [{ shape: 5, from: 3, to: 0 }] })] };
    const shifted = model([old.outer[2], old.outer[3], old.outer[0], old.outer[1]]);
    const followed = followPlaces(before, { ...before, design: design([shifted]) });
    expect(placesOf(followed.project.steps[0].task)).toEqual({ tabsAt: [{ shape: 5, at: 2.5 }], tabsFree: [{ shape: 5, from: 1, to: 2 }] });
    expect(followed.dropped).toEqual({ tabs: 0, free: 0 });
    near(pointOnRing(shifted.outer, 2.5), [10, 0]);

    const other = model([[0, 0], [25, 0], [25, 10], [0, 10]]);
    const dropped = followPlaces(before, { ...before, design: design([other]) });
    expect(placesOf(dropped.project.steps[0].task)).toEqual({ tabsAt: [], tabsFree: [] });
    expect(dropped.dropped).toEqual({ tabs: 1, free: 1 });
    expect(droppedWords(dropped.dropped)).toBe("1 placed tab and 1 free edge dropped: their outlines changed. Undo puts them back.");
    expect(droppedWords({ tabs: 1, free: 0 })).toBe("1 placed tab dropped: its outline changed. Undo puts it back.");
    expect(droppedWords({ tabs: 0, free: 0 })).toBeNull();
  });

  it("leaves a drawn shape's places to the change that made it", () => {
    const before: Project = { ...newProject("T"), design: design([region(0, square)]), steps: [contour([0], { tabsAt: [{ shape: 0, at: 0.5 }] })] };
    const after = { ...before, design: design([region(0, [[0, 0], [5, 0], [5, 5]])]) };
    expect(followPlaces(before, after).project).toBe(after);
  });
});

describe("clicks on the drawing", () => {
  const d = design([region(0, square)]);

  it("put a tab at the nearest point of an outline, and a click on it takes it away", () => {
    const one = tabClicked(d, contour([0]), [20, 11], 3);
    expect(placesOf(one.task).tabsAt).toEqual([{ shape: 0, at: 0.5 }]);
    expect(tabClicked(d, contour([0]), [20, 20], 3).task).toEqual(contour([0]).task);
    const none = tabClicked(d, one, [20.5, 10.5], 3);
    expect(placesOf(none.task).tabsAt).toEqual([]);
  });

  it("keep an edge free, and a click on a free edge takes it away", () => {
    const one = freeClicked(d, contour([0]), [29, 20], 3);
    expect(placesOf(one.task).tabsFree).toEqual([{ shape: 0, from: 1, to: 2 }]);
    expect(placesOf(freeClicked(d, one, [30, 25], 3).task).tabsFree).toEqual([]);
  });

  it("pass an open line by: a click beside it places nothing, or places on the nearest outline", () => {
    const line = region(1, [[10, 40], [30, 40]], { open: true });
    const both = design([region(0, square), line]);
    const step = contour([0, 1]);
    expect(stepOutlines(both, step).map((r) => r.id)).toEqual([0]);
    expect(tabClicked(both, step, [20, 41], 3)).toBe(step);
    expect(freeClicked(both, step, [20, 41], 3)).toBe(step);
    expect(placesOf(tabClicked(both, step, [20, 32], 3).task).tabsAt).toEqual([{ shape: 0, at: 2.5 }]);
  });

  it("do nothing on a step that takes no places", () => {
    const backer = newStep("flat", [0], [], DEFAULT_SETUP);
    const plug = { ...backer, task: { ...backer.task, insertStyle: "backer" as const } };
    expect(takesPlaces(plug.task)).toBe(false);
    expect(tabClicked(d, plug, [20, 10], 3)).toBe(plug);
  });
});

describe("what is said and kept", () => {
  it("says what is set in short, of what the tabs use as they are set", () => {
    const both = contour([0], { tabsAt: [{ shape: 0, at: 1 }, { shape: 0, at: 2 }], tabsFree: [{ shape: 0, from: 0, to: 1 }] }).task;
    expect(placesWords(both)).toBe("1 edge free");
    expect(placesWords(withTabsWay(both, "hand"))).toBe("2 placed");
    expect(placesWords(withTabsWay(both, "none"))).toBe("");
    expect(placesWords(contour([0]).task)).toBe("");
  });

  it("puts back, on an undo, the places the change taken back rewrote, as long as nothing was done to them since", () => {
    const task = (tabsAt: TabAt[], tabsFree: TabFree[] = []) => contour([0, 1], { tabsAt, tabsFree }).task;
    // Mirrored: the tab on shape 0 went from 0.25 to 2.75; shape 1's was not touched.
    const old = task([{ shape: 0, at: 0.25 }, { shape: 1, at: 1 }]);
    const left = task([{ shape: 0, at: 2.75 }, { shape: 1, at: 1 }]);
    expect(placesOf(placesAfterUndo(left, old, left)).tabsAt).toEqual([{ shape: 0, at: 0.25 }, { shape: 1, at: 1 }]);
    // Since then a tab was set on shape 1: it stays, and shape 0's goes back.
    const now = task([{ shape: 0, at: 2.75 }, { shape: 1, at: 2 }], [{ shape: 1, from: 0, to: 1 }]);
    expect(placesOf(placesAfterUndo(now, old, left))).toEqual({ tabsAt: [{ shape: 0, at: 0.25 }, { shape: 1, at: 2 }], tabsFree: [{ shape: 1, from: 0, to: 1 }] });
    // Since then the tab on shape 0 was moved by hand: it stays where it was put.
    const moved = task([{ shape: 0, at: 1.5 }, { shape: 1, at: 1 }]);
    expect(placesAfterUndo(moved, old, left)).toBe(moved);
  });

  it("keeps the places as they are where the change taken back did not touch them, or is not known", () => {
    // A move: the places stayed as they were and are still true.
    const old = contour([0], { tabsAt: [{ shape: 0, at: 1 }] }).task;
    const now = contour([0], { tabsAt: [{ shape: 0, at: 1 }, { shape: 0, at: 3 }] }).task;
    expect(placesAfterUndo(now, old, old)).toBe(now);
    expect(placesAfterUndo(now, old, undefined)).toBe(now);
    // A step of another type then than now.
    const pocket = newStep("pocket", [0], [], DEFAULT_SETUP).task;
    expect(placesAfterUndo(now, pocket, now)).toBe(now);
  });
});

describe("the tabs a step's made files leave", () => {
  const tab = (placed: boolean) => ({ outline: [[0, 0], [1, 0], [1, 1]] as [number, number][], at: [0.5, 0] as [number, number], placed });
  const project = newProject("T");

  it("are told while the files were made of the project as it is, by part", () => {
    const output = { stepId: "s", project, parts: { pocket: { built: { tabs: [tab(true)] } }, plug: { built: { tabs: [tab(false), tab(false)] } } } };
    expect(freshTabs(output, "s", project)).toEqual([{ part: "pocket", tab: tab(true) }, { part: "plug", tab: tab(false) }, { part: "plug", tab: tab(false) }]);
    // An empty list is told: the files leave none.
    expect(freshTabs({ stepId: "s", project, parts: { pocket: { built: { tabs: [] } } } }, "s", project)).toEqual([]);
  });

  it("are not told of another step, of a project changed since, or where the core gave none", () => {
    const output = { stepId: "s", project, parts: { pocket: { built: { tabs: [tab(true)] } } } };
    expect(freshTabs(output, "other", project)).toBeNull();
    expect(freshTabs(output, "s", { ...project })).toBeNull();
    expect(freshTabs({ stepId: "s", project, parts: { pocket: { built: {} } } }, "s", project)).toBeNull();
    expect(freshTabs(null, "s", project)).toBeNull();
    expect(freshTabs(undefined, "s", project)).toBeNull();
  });
});

describe("Escape while placing tabs", () => {
  const field = { closest: (sel: string) => (sel.includes("input") ? ({} as Element) : null) };
  const elsewhere = { closest: () => null };

  it("ends the mode, and is the drawing's alone, outside a field", () => {
    expect(escapeOnMode("Escape", elsewhere)).toBe("end");
    expect(escapeOnMode("Escape", null)).toBe("end");
  });

  it("in an input, select or text area ends the mode and is the field's too", () => {
    expect(escapeOnMode("Escape", field)).toBe("share");
  });

  it("other keys are not the mode's", () => {
    expect(escapeOnMode("Enter", elsewhere)).toBe("pass");
    expect(escapeOnMode("a", field)).toBe("pass");
  });
});

describe("a free stretch drawn on the outline", () => {
  it("runs from its first place along the points to its last, round past the last point", () => {
    const shape = region(0, square);
    expect(freeRun(shape, { from: 1, to: 2 })).toEqual([[30, 10], [30, 30]]);
    expect(freeRun(shape, { from: 0.5, to: 2.5 })).toEqual([[20, 10], [30, 10], [30, 30], [20, 30]]);
    expect(freeRun(shape, { from: 3.5, to: 0.5 })).toEqual([[10, 20], [10, 10], [20, 10]]);
  });

  it("is the whole outline, closed, where its ends are one", () => {
    expect(freeRun(region(0, square), { from: 0, to: 0 })).toEqual([...square, square[0]]);
  });
});

describe("whether a click can place tabs", () => {
  it("only on a contour or loose inserts with tabs on", () => {
    const step = contour([0]);
    expect(tabsPlaceable(step.task)).toBe(true);
    expect(tabsPlaceable({ ...step.task, tabs: false } as Step["task"])).toBe(false);
    const flat = newStep("flat", [0], [], DEFAULT_SETUP).task;
    expect(tabsPlaceable(flat)).toBe(false);
    expect(tabsPlaceable({ ...flat, tabs: true } as Step["task"])).toBe(true);
    expect(tabsPlaceable(newStep("pocket", [0], [], DEFAULT_SETUP).task)).toBe(false);
  });
});
