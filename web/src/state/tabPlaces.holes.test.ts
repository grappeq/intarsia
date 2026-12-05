// Tabs put on, and edges kept free along, the inner outlines of a step: a hole of one of its shapes (`ring`), and a shape of the step
// standing inside another. What a click takes, what is drawn and kept through mirroring, moving and a model written anew, and what
// "Start from the even ones" puts where.

import { describe, expect, it } from "vitest";
import type { Design, DesignRegion, Project, Ring, Step, TabAt, TabFree } from "../core/types";
import { moveShapes, removeShapes } from "./arrange";
import { DEFAULT_SETUP, newProject, newStep } from "./model";
import {
  clickRefusal,
  followPlaces,
  freeClicked,
  freeRun,
  mirrorProject,
  nearestPlace,
  placeOnBoard,
  placesOf,
  placesOfTabs,
  ringOutline,
  stepNearest,
  stepsWithPlacesKept,
  tabClicked,
  uncutNear,
  withPlaces,
} from "./tabPlaces";

const region = (id: number, outer: Ring, more: Partial<DesignRegion> = {}): DesignRegion => ({ id, outer, holes: [], ...more });
const design = (regions: DesignRegion[], more: Partial<Design> = {}): Design => ({ sourceName: "", width: 100, height: 80, scale: 1, mirror: false, regions, ...more });
const near = (a: readonly number[] | null, b: readonly number[]) => {
  expect(a).not.toBeNull();
  expect(Math.hypot(a![0] - b[0], a![1] - b[1])).toBeLessThan(1e-6);
};
const contour = (regionIds: number[], places: { tabsAt?: TabAt[]; tabsFree?: TabFree[] } = {}): Step => {
  const step = newStep("contour", regionIds, [], DEFAULT_SETUP);
  return { ...step, task: withPlaces(step.task, places.tabsAt ?? [], places.tabsFree ?? []) };
};
const reversed = (ring: Ring): Ring => [...ring].reverse();

// A frame 10 to 30 with a hole 15 to 25 across and 15 to 25 up, its points clockwise from the lower left: its first edge is the
// hole's left side, from (15, 15) up to (15, 25).
const outer: Ring = [[10, 10], [30, 10], [30, 30], [10, 30]];
const hole: Ring = [[15, 15], [15, 25], [25, 25], [25, 15]];
const frame = region(0, outer, { holes: [hole] });

describe("a click by a hole of a step's shape", () => {
  const d = design([frame]);

  it("is on the hole: the nearest place on any ring of the shape", () => {
    const found = nearestPlace(d, d.regions, [15.5, 20])!;
    expect(found).toMatchObject({ shape: 0, ring: 1 });
    expect(found.at).toBeCloseTo(0.5);
    expect(nearestPlace(d, d.regions, [10.5, 20])!.ring).toBe(0);
  });

  it("at a corner, of the outline or of the hole, is on the corner: the step cuts it", () => {
    expect(stepNearest(d, contour([0]), [9, 9])).toMatchObject({ shape: 0, ring: 0, at: 0 });
    expect(stepNearest(d, contour([0]), [14.7, 14.7])).toMatchObject({ shape: 0, ring: 1, at: 0 });
    expect(stepNearest(d, contour([0]), [25.2, 25.2])).toMatchObject({ shape: 0, ring: 1, at: 2 });
    expect(stepNearest(d, contour([0]), [30.3, 30.1])).toMatchObject({ shape: 0, ring: 0, at: 2 });
  });

  it("puts a tab on the hole, kept with its ring, and a click on that tab takes it away", () => {
    const step = contour([0]);
    const placed = tabClicked(d, step, [15.5, 20], 2);
    expect(placesOf(placed.task).tabsAt).toEqual([{ shape: 0, ring: 1, at: 0.5 }]);
    near(placeOnBoard(d, d.regions[0], 0.5, 1), [15, 20]);
    expect(placesOf(tabClicked(d, placed, [15.2, 20], 2, 1).task).tabsAt).toEqual([]);
    // On the outline, as before: no ring written.
    expect(placesOf(tabClicked(d, step, [20, 9], 2).task).tabsAt).toEqual([{ shape: 0, at: 0.5 }]);
  });

  it("keeps no edge of the hole free, as no tabs are worked out round one, and says so; one kept from before is taken away", () => {
    const step = contour([0]);
    expect(freeClicked(d, step, [15.5, 20], 2)).toBe(step);
    expect(clickRefusal(d, step, [15.5, 20], 2, "free")).toBe("No tabs are worked out round a hole.");
    expect(clickRefusal(d, step, [15.5, 20], 2, "place")).toBeNull();
    // The outline's left side beside it is kept free.
    expect(placesOf(freeClicked(d, step, [10.5, 22], 2).task).tabsFree).toEqual([{ shape: 0, from: 3, to: 0 }]);
    // A stretch of the hole kept, as an agent may keep one: drawn along the hole, and a click on it takes it away.
    const kept = contour([0], { tabsFree: [{ shape: 0, ring: 1, from: 0, to: 1 }] });
    const [free] = placesOf(kept.task).tabsFree;
    expect(freeRun(ringOutline(frame, free.ring)!, free)).toEqual([[15, 15], [15, 25]]);
    expect(placesOf(freeClicked(d, kept, [15.5, 22], 2).task).tabsFree).toEqual([]);
  });
});

describe("a shape of the step inside another", () => {
  it("standing in the other's hole, is cut, and a click by it is on it; by the hole, on the hole", () => {
    const island = region(1, [[19, 19], [21, 19], [21, 21], [19, 21]]);
    const d = design([frame, island]);
    const step = contour([0, 1]);
    expect(stepNearest(d, step, [18.6, 20])).toMatchObject({ shape: 1, ring: 0 });
    expect(stepNearest(d, step, [15.4, 20])).toMatchObject({ shape: 0, ring: 1 });
    expect(placesOf(tabClicked(d, step, [18.6, 20], 2).task).tabsAt).toEqual([{ shape: 1, at: 3.5 }]);
    expect(uncutNear(d, step, [18.6, 20], 2)).toBe(false);
  });

  it("filling the other's hole, is not cut, nor is the hole: a click there puts nothing elsewhere, and is said", () => {
    // The shape the drawing cut the hole for: its outline is the hole's, counter-clockwise.
    const filling = region(1, reversed(hole));
    const d = design([frame, filling]);
    const step = contour([0, 1]);
    expect(stepNearest(d, step, [15.5, 20])!.ring).toBe(0);
    expect(stepNearest(d, step, [15.5, 20])!.distance).toBeCloseTo(5.5);
    expect(tabClicked(d, step, [15.5, 20], 2)).toBe(step);
    expect(freeClicked(d, step, [15.5, 20], 2)).toBe(step);
    expect(uncutNear(d, step, [15.5, 20], 2)).toBe(true);
    // Far from every outline, nothing is said.
    expect(uncutNear(d, step, [20, 50], 2)).toBe(false);
    // The frame alone in the step: its hole is cut.
    expect(placesOf(tabClicked(d, contour([0]), [15.5, 20], 2).task).tabsAt).toEqual([{ shape: 0, ring: 1, at: 0.5 }]);
    expect(clickRefusal(d, step, [15.5, 20], 2, "place")).toBe("That outline is not cut by this step.");
    expect(clickRefusal(d, step, [15.5, 20], 2, "free")).toBe("That outline is not cut by this step.");
  });

  it("filling the other's hole, still lets a click take away a tab or a free stretch put on the hole before", () => {
    const d = design([frame, region(1, reversed(hole))]);
    const placed = contour([0, 1], { tabsAt: [{ shape: 0, ring: 1, at: 0.5 }] });
    expect(placesOf(tabClicked(d, placed, [15.2, 20], 2, 1).task).tabsAt).toEqual([]);
    const kept = contour([0, 1], { tabsFree: [{ shape: 0, ring: 1, from: 0, to: 1 }] });
    expect(placesOf(freeClicked(d, kept, [15.5, 20], 2).task).tabsFree).toEqual([]);
  });

  it("lying in the other's wood with no hole cut for it, is not cut", () => {
    const over = region(1, [[12, 12], [14, 12], [14, 14], [12, 14]]);
    const d = design([region(0, outer), over]);
    const step = contour([0, 1]);
    expect(tabClicked(d, step, [12.3, 13], 1)).toBe(step);
    expect(uncutNear(d, step, [12.3, 13], 1)).toBe(true);
    // Overlapping it in part: the part outside is cut.
    const across = region(2, [[25, 12], [35, 12], [35, 14], [25, 14]]);
    const d2 = design([region(0, outer), across]);
    expect(stepNearest(d2, contour([0, 2]), [33, 12.2])).toMatchObject({ shape: 2, ring: 0 });
    expect(stepNearest(d2, contour([0, 2]), [27, 12.2])!.shape).toBe(0);
  });

  it("of a contour tied to a model, is taken as it is: such a step cuts each of its shapes", () => {
    const filling = region(1, reversed(hole));
    const d = design([frame, filling]);
    const tied = contour([0, 1]);
    const task = { ...tied.task, fromModel: {} } as Step["task"];
    expect(stepNearest(d, { ...tied, task }, [15.5, 20])).toMatchObject({ shape: 0, ring: 1 });
    expect(uncutNear(d, { ...tied, task }, [15.5, 20], 2)).toBe(false);
  });
});

describe("a place on a hole kept true", () => {
  // A hole that is not square, so that mirroring shows.
  const odd: Ring = [[15, 15], [15, 25], [22, 25], [22, 15]];
  const shape = region(0, outer, { holes: [odd] });

  it("is mirrored with its shape: the point stays the mirror image of where it was", () => {
    const project: Project = { ...newProject("T"), design: design([shape]), steps: [contour([0], { tabsAt: [{ shape: 0, ring: 1, at: 0.25 }], tabsFree: [{ shape: 0, ring: 1, from: 1, to: 2.5 }] })] };
    const before = placeOnBoard(project.design!, shape, 0.25, 1)!;
    const after = mirrorProject(project, [0], "x");
    const { tabsAt, tabsFree } = placesOf(after.steps[0].task);
    expect(tabsAt).toEqual([{ shape: 0, ring: 1, at: 2.75 }]);
    expect(tabsFree).toEqual([{ shape: 0, ring: 1, from: 0.5, to: 2 }]);
    // The frame's box is x 10 to 30: mirrored about x 20.
    near(placeOnBoard(after.design!, after.design!.regions[0], 2.75, 1), [40 - before[0], before[1]]);
    // A later change to the drawing keeps them.
    expect(followPlaces(project, after).project).toBe(after);
  });

  it("goes where the shape has not that hole, and stays where it has", () => {
    const d = design([shape]);
    const step = contour([0], { tabsAt: [{ shape: 0, ring: 1, at: 3.5 }, { shape: 0, ring: 2, at: 0.5 }, { shape: 0, ring: 1, at: 4 }], tabsFree: [{ shape: 0, ring: 1, from: 0, to: 1 }] });
    const [kept] = stepsWithPlacesKept([step], d);
    expect(placesOf(kept.task)).toEqual({ tabsAt: [{ shape: 0, ring: 1, at: 3.5 }], tabsFree: [{ shape: 0, ring: 1, from: 0, to: 1 }] });
  });

  // The drawing as the page makes it: a shape inside another has a hole cut for it, its outline the other way round.
  const b: Ring = [[12, 12], [16, 12], [16, 16], [12, 16]];
  const c: Ring = [[22, 22], [27, 22], [27, 27], [22, 27]];
  const parts = (): Project => ({
    ...newProject("T"),
    design: design([region(0, outer, { holes: [reversed(b), reversed(c)] }), region(1, b), region(2, c)]),
    steps: [contour([0], { tabsAt: [{ shape: 0, ring: 2, at: 0.5 }, { shape: 0, at: 0.5 }] })],
  });

  it("follows its hole when another hole of the shape closes, and goes, said, when its own does", () => {
    const before = parts();
    const removed = removeShapes(before, [1]);
    expect(removed.design!.regions[0].holes).toHaveLength(1);
    const followed = followPlaces(before, removed);
    expect(placesOf(followed.project.steps[0].task).tabsAt).toEqual([{ shape: 0, ring: 1, at: 0.5 }, { shape: 0, at: 0.5 }]);
    expect(followed.dropped).toEqual({ tabs: 0, free: 0 });
    near(placeOnBoard(removed.design!, removed.design!.regions[0], 0.5, 1), placeOnBoard(before.design!, before.design!.regions[0], 0.5, 2)!);

    const gone = removeShapes(before, [2]);
    const dropped = followPlaces(before, gone);
    expect(placesOf(dropped.project.steps[0].task).tabsAt).toEqual([{ shape: 0, at: 0.5 }]);
    expect(dropped.dropped).toEqual({ tabs: 1, free: 0 });
  });

  it("goes with its hole when what fills it is moved within the shape, goes, said, when it is moved out, and stays when the whole part is", () => {
    const before = parts();
    const moved = { ...before, design: moveShapes(before.design!, [2], 1, 0) };
    const followed = followPlaces(before, moved);
    expect(placesOf(followed.project.steps[0].task).tabsAt).toEqual([{ shape: 0, ring: 2, at: 0.5 }, { shape: 0, at: 0.5 }]);
    near(placeOnBoard(moved.design, moved.design.regions[0], 0.5, 2), [24.5 + 1, 27]);
    expect(followed.dropped.tabs).toBe(0);

    const out = { ...before, design: moveShapes(before.design!, [2], 50, 0) };
    const gone = followPlaces(before, out);
    expect(placesOf(gone.project.steps[0].task).tabsAt).toEqual([{ shape: 0, at: 0.5 }]);
    expect(gone.dropped.tabs).toBe(1);

    const whole = { ...before, design: moveShapes(before.design!, [0, 1, 2], 5, 3) };
    expect(whole.design.regions[0].holes).toHaveLength(2);
    expect(followPlaces(before, whole).project).toBe(whole);
    near(placeOnBoard(whole.design, whole.design.regions[0], 0.5, 2), [24.5 + 5, 27 + 3]);
  });

  // A frame with a hole a shape fills, first, and one nothing fills, as an imported drawing has, second.
  const empty: Ring = [[22, 22], [22, 27], [27, 27], [27, 22]];
  const mixed = (): Project => ({
    ...newProject("T"),
    design: design([region(0, outer, { holes: [reversed(b), empty] }), region(1, b)]),
    steps: [contour([0], { tabsAt: [{ shape: 0, ring: 1, at: 0.5 }, { shape: 0, ring: 2, at: 0.5 }] })],
  });

  it("stays on its own hole when the frame alone is moved and the hole is cut again at the end of the list", () => {
    const before = mixed();
    const moved = { ...before, design: moveShapes(before.design!, [0], 0.5, 0) };
    // The filled hole is cut anew after the other.
    expect(moved.design.regions[0].holes[1]).toEqual(reversed(b));
    const followed = followPlaces(before, moved);
    expect(placesOf(followed.project.steps[0].task).tabsAt).toEqual([{ shape: 0, ring: 2, at: 0.5 }, { shape: 0, ring: 1, at: 0.5 }]);
    expect(followed.dropped.tabs).toBe(0);
    const [filled, open] = placesOf(followed.project.steps[0].task).tabsAt;
    const was = (ring: number) => placeOnBoard(before.design!, before.design!.regions[0], 0.5, ring)!;
    near(placeOnBoard(moved.design, moved.design.regions[0], filled.at, filled.ring), was(1));
    near(placeOnBoard(moved.design, moved.design.regions[0], open.at, open.ring), [was(2)[0] + 0.5, was(2)[1]]);
  });

  it("on a hole nothing fills, stays when the frame is moved off what filled another, which goes, said", () => {
    const before = mixed();
    const moved = { ...before, design: moveShapes(before.design!, [0], 50, 0) };
    expect(moved.design.regions[0].holes).toHaveLength(1);
    const followed = followPlaces(before, moved);
    expect(placesOf(followed.project.steps[0].task).tabsAt).toEqual([{ shape: 0, ring: 1, at: 0.5 }]);
    expect(followed.dropped.tabs).toBe(1);
    near(placeOnBoard(moved.design, moved.design.regions[0], 0.5, 1), [22 + 50, 24.5]);
  });

  it("on a model's shape written anew, follows its hole to wherever it is in the list, and goes where no hole is the old one", () => {
    const model = (holes: Ring[]): DesignRegion => region(5, outer, { holes, feature: { model: 0, key: "k", kind: "outline", floor: 0 } });
    const other: Ring = [[12, 26], [12, 28], [14, 28], [14, 26]];
    const before: Project = { ...newProject("T"), design: design([model([odd, other])]), steps: [contour([5], { tabsAt: [{ shape: 5, ring: 1, at: 0.5 }], tabsFree: [{ shape: 5, ring: 2, from: 0, to: 1 }] })] };
    // The holes in the other order, the first starting at another point.
    const fresh = model([other, [odd[2], odd[3], odd[0], odd[1]]]);
    const followed = followPlaces(before, { ...before, design: design([fresh]) });
    expect(placesOf(followed.project.steps[0].task)).toEqual({ tabsAt: [{ shape: 5, ring: 2, at: 2.5 }], tabsFree: [{ shape: 5, ring: 1, from: 0, to: 1 }] });
    near(placeOnBoard(design([fresh]), fresh, 2.5, 2), [15, 20]);
    // The first hole changed: its tab goes.
    const changed = model([[[15, 15], [15, 26], [22, 26], [22, 15]], other]);
    const dropped = followPlaces(before, { ...before, design: design([changed]) });
    expect(placesOf(dropped.project.steps[0].task).tabsAt).toEqual([]);
    expect(dropped.dropped).toEqual({ tabs: 1, free: 0 });
  });
});

describe("a place on a hole mirrored", () => {
  // A frame symmetric both ways, with a hole that is not, filled by a shape: the tab a quarter along the hole's first edge, (16.75, 21).
  const filler: Ring = [[15, 13], [22, 13], [22, 21], [15, 21]];
  const project = (): Project => ({
    ...newProject("T"),
    design: design([region(0, outer, { holes: [reversed(filler)] }), region(1, filler)]),
    steps: [contour([0], { tabsAt: [{ shape: 0, ring: 1, at: 0.25 }, { shape: 0, at: 0.5 }] })],
  });
  // As the store does it: the mirroring, then the places followed through the change.
  const mirrored = (ids: number[], axis: "x" | "y") => {
    const before = project();
    const after = followPlaces(before, mirrorProject(before, ids, axis));
    expect(after.dropped).toEqual({ tabs: 0, free: 0 });
    const [tab] = placesOf(after.project.steps[0].task).tabsAt;
    const d = after.project.design!;
    return placeOnBoard(d, d.regions[0], tab.at, tab.ring);
  };

  it("with what fills it, top to bottom, goes to the mirror image of where it was", () => {
    near(placeOnBoard(project().design!, project().design!.regions[0], 0.25, 1), [16.75, 21]);
    near(mirrored([0, 1], "y"), [16.75, 19]);
    near(mirrored([0, 1], "x"), [23.25, 21]);
  });

  it("with the frame alone, stays where it is, as the hole does", () => {
    near(mirrored([0], "y"), [16.75, 21]);
    near(mirrored([0], "x"), [16.75, 21]);
  });

  it("with what fills it alone, goes with it, mirrored within its own box", () => {
    near(mirrored([1], "x"), [20.25, 21]);
    near(mirrored([1], "y"), [16.75, 13]);
  });
});

describe("Start from the even ones", () => {
  it("puts a tab the file leaves round a hole on the hole, and one round a shape in the hole on that shape", () => {
    const island = region(1, [[19, 19], [21, 19], [21, 21], [19, 21]]);
    const d = design([frame, island]);
    // As a 3.175 mm tool leaves them cutting outside: in the hole, 1.5875 mm in from its side; round the island 2 mm wide in it, as far out.
    const tabs = [{ at: [15 + 1.5875, 20] as [number, number] }, { at: [21 + 1.5875, 20] as [number, number] }, { at: [20, 10 - 1.5875] as [number, number] }];
    expect(placesOfTabs(d, contour([0, 1]), tabs)).toEqual([{ shape: 0, ring: 1, at: 0.5 }, { shape: 1, at: 1.5 }, { shape: 0, at: 0.5 }]);
  });
});
