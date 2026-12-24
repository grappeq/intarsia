// The Scale mode's changes: typed numbers and drags, made on a project that the test holds, with the flat drawing's sums.

import { beforeEach, describe, expect, it } from "vitest";
import type { Design, DesignRegion, PlacedModel, Project } from "../core/types";
import { percentOf, type Pair, type Place } from "../model/scaleSums";
import { dragHolder } from "../components/modes/drag";
import { ANCHORS } from "./anchors";
import { placedBox, rotateOnBoard } from "./arrange";
import { selectionBox } from "./arrangeParts";
import { dragKey, modeForProject, setEditMode, type Sight } from "./editMode";
import { newProject } from "./model";
import { dragHandle, stillHeld, typeSize, type ScaleHost, type ScaleNow } from "./scaleDrags";
import { baseFor, scaleState, setLinked } from "./scaleMode";

const rect = (id: number, x: number, y: number, w: number, h: number): DesignRegion => ({ id, outer: [[x, y], [x + w, y], [x + w, y + h], [x, y + h]], holes: [] });
const design = (more: Partial<Design> = {}): Design => ({ sourceName: "t", width: 200, height: 100, scale: 1, mirror: false, layers: [{ id: 0, name: "Layer 1" }], regions: [rect(1, 20, 10, 40, 20), rect(2, 100, 50, 10, 10)], ...more });

let project: Project;
let edits: number;
const host: ScaleHost = {
  edit(update) {
    const next = update(project);
    if (next !== project) edits++;
    project = next;
  },
};
const start = (more: Partial<Design> = {}) => {
  project = { ...newProject(), design: design(more) };
  edits = 0;
};

function now(more: Partial<ScaleNow> = {}): ScaleNow {
  const of = project.design!;
  const shapes = more.shapes ?? [1];
  const parts = more.parts ?? [];
  const box = selectionBox(of, shapes, parts);
  return { project: project.id, design: of, shapes, parts, box, anchor: [0, 0], linked: true, base: box ? [box.width, box.height] : [0, 0], ...more };
}
const box = (ids = [1]) => placedBox(project.design!, ids)!;
const drawn = (ids: number[]) => project.design!.regions.filter((r) => ids.includes(r.id));

/** The flat drawing's sums, for a stock 100 mm high. */
const sight: Sight = { project: (p) => [p[0], 100 - p[1]], ray: ([x, y]) => ({ origin: [x, 100 - y, 1e6], direction: [0, 0, -1] }) };
const place: Place = { u: 1, v: 1, out: [1, 1], off: 17, shift: [0, 0] };
const take = (of: ScaleNow, handle: "x" | "y" | "both" = "both") => dragHandle(host, of, { handle, place, pointer: [0, 0], sight, top: 0, slop: 1 })!;

beforeEach(() => {
  setEditMode(null);
  modeForProject("first");
  setEditMode("scale");
  start();
});

describe("a typed size", () => {
  it("is one change, and keeps each of the nine reference points where it was", () => {
    for (const { at } of ANCHORS) {
      start({ regions: [rect(1, 20.3, 10.7, 40.1, 20.9)] });
      const before = box();
      typeSize(host, now({ anchor: at }), "w", 60);
      const after = box();
      expect(edits).toBe(1);
      expect(after.width).toBeCloseTo(60, 9);
      expect(after.x + at[0] * after.width).toBeCloseTo(before.x + at[0] * before.width, 9);
      expect(after.y + at[1] * after.height).toBeCloseTo(before.y + at[1] * before.height, 9);
    }
  });

  it("scales one side with the chain open", () => {
    typeSize(host, now({ linked: false }), "h", 30);
    expect(box()).toEqual({ x: 20, y: 10, width: 40, height: 30 });
  });

  it("makes no undo step where nothing changes", () => {
    typeSize(host, now(), "w", 40);
    typeSize(host, now(), "percent", 100);
    typeSize(host, now(), "h", -1);
    expect(edits).toBe(0);
  });

  it("on a scaled and mirrored drawing is of what is seen", () => {
    start({ scale: 2, mirror: true });
    const before = box();
    typeSize(host, now({ anchor: [1, 0] }), "w", 100);
    const after = box();
    expect(after.width).toBeCloseTo(100, 9);
    expect(after.x + after.width).toBeCloseTo(before.x + before.width, 9);
    expect(after.y).toBeCloseTo(before.y, 9);
  });

  it("scales a straight line by the side it has", () => {
    start({ regions: [{ id: 1, outer: [[10, 10], [50, 10]], holes: [], open: true }] });
    typeSize(host, now(), "h", 5);
    expect(edits).toBe(0);
    typeSize(host, now(), "percent", 50);
    expect(box()).toEqual({ x: 10, y: 10, width: 20, height: 0 });
  });

  it("does nothing with a part in the selection, which keeps its size", () => {
    const part: PlacedModel = { id: 7, fingerprint: "a".repeat(64), name: "part.step", up: "+z", at: [0, 0], size: [10, 10, 5] };
    start({ models: [part] });
    typeSize(host, now({ parts: [7] }), "w", 90);
    expect(edits).toBe(0);
    expect(dragHandle(host, now({ parts: [7] }), { handle: "both", place, pointer: [0, 0], sight, top: 0, slop: 1 })).toBeNull();
  });
});

describe("the percentage", () => {
  it("counts from the size when the selection was made, and is right after an undo", () => {
    const at = (ids: number[]): Pair => [box(ids).width, box(ids).height];
    const base = baseFor("a", at([1]), drawn([1]));
    const before = project;
    typeSize(host, now({ base }), "percent", 150);
    expect(percentOf(at([1]), baseFor("a", at([1]), drawn([1])))).toBe(150);
    project = before;
    expect(percentOf(at([1]), baseFor("a", at([1]), drawn([1])))).toBe(100);
    typeSize(host, now({ base }), "percent", 150);
    // Another selection starts from how it is, and so does the same one after it.
    expect(percentOf(at([2]), baseFor("b", at([2]), drawn([2])))).toBe(100);
    expect(percentOf(at([1]), baseFor("a", at([1]), drawn([1])))).toBe(100);
  });

  it("starts anew where the shape itself was changed: 100 then leaves it as it is", () => {
    const size = (): Pair => [box().width, box().height];
    const base = () => baseFor("a", size(), drawn([1]));
    const flat = project;
    const turn = () => void (project = { ...project, design: rotateOnBoard(project.design!, [1], 30) });
    // Turned with the mode on, as by an angle still being typed when the mode was turned on.
    base();
    turn();
    expect(percentOf(size(), base())).toBe(100);
    typeSize(host, now({ base: base() }), "percent", 100);
    expect(edits).toBe(0);
    // And the turn undone.
    project = flat;
    expect(base()).toEqual([40, 20]);
    typeSize(host, now({ base: base() }), "percent", 100);
    expect([edits, size()]).toEqual([0, [40, 20]]);
    // Scaled after a turn, it is still counted from the turned shape.
    turn();
    const before = size();
    base();
    typeSize(host, now({ base: base() }), "percent", 200);
    expect(size()[0]).toBeCloseTo(2 * before[0], 6);
    expect(percentOf(size(), base())).toBe(200);
  });

  it("is forgotten when the mode ends or another project opens, and the chain closes for a new project", () => {
    baseFor("a", [10, 10], drawn([1]));
    setEditMode(null);
    expect(baseFor("a", [20, 20], drawn([1]))).toEqual([20, 20]);
    setEditMode("scale");
    baseFor("a", [10, 10], drawn([1]));
    setLinked(false);
    modeForProject("second");
    expect(baseFor("a", [30, 30], drawn([1]))).toEqual([30, 30]);
    expect(scaleState().linked).toBe(true);
    modeForProject("first");
  });
});

describe("a drag", () => {
  it("shows the stretch and makes it at the release, as one change", () => {
    const drag = take(now());
    expect(scaleState().preview).toMatchObject({ fx: 1, label: "100%" });
    // Up on the stock is up the picture's falling Y.
    drag.move([8, -4], {});
    drag.move([20, -10], {});
    expect(scaleState().preview).toMatchObject({ fx: 1.5, fy: 1.5, label: "150%" });
    expect(edits).toBe(0);
    drag.release();
    expect(edits).toBe(1);
    expect(box()).toEqual({ x: 20, y: 10, width: 60, height: 30 });
    expect(scaleState().preview).toBeNull();
  });

  it("that ends where it began makes no change", () => {
    const drag = take(now());
    drag.move([20, -10], {});
    drag.move([0, 0], {});
    drag.release();
    expect(edits).toBe(0);
    take(now({ linked: false })).release();
    expect(edits).toBe(0);
  });

  it("is put back by Escape and by the mode ending", () => {
    for (const end of [() => dragKey(() => holder.cancel())({ key: "Escape", preventDefault: () => undefined, stopImmediatePropagation: () => undefined }), () => setEditMode(null)]) {
      setEditMode("scale");
      var holder = dragHolder(() => ({ addEventListener: () => undefined, removeEventListener: () => undefined }));
      holder.take(1, null, () => take(now()));
      holder.move(1, [20, -10], {});
      end();
      expect(scaleState().preview).toBeNull();
      expect(holder.held()).toBeNull();
      expect(edits).toBe(0);
    }
  });

  it("is put back when what is dragged changes under it", () => {
    const changes: (() => ScaleNow)[] = [
      () => now({ shapes: [2] }),
      () => now({ shapes: [] }),
      () => ((project = { ...project, design: design() }), now()),
      () => ((project = { ...project, design: { ...project.design!, regions: [] } }), now()),
      () => now({ anchor: [1, 1] }),
    ];
    for (const change of changes) {
      start();
      const drag = take(now());
      drag.move([20, -10], {});
      // As the screens have it on every render: unchanged, the drag stays.
      stillHeld(now());
      expect(scaleState().preview).not.toBeNull();
      stillHeld(change());
      expect(scaleState().preview).toBeNull();
      drag.move([40, -20], {});
      drag.release();
      expect(edits).toBe(0);
    }
  });

  it("goes by the screen where the stock's top is seen from the side", () => {
    // Looking along +Y: the screen's X is the stock's X, and no ray meets the top.
    const side: Sight = { project: (p) => [p[0], -p[2]], ray: ([x, y]) => ({ origin: [x, -1e6, -y], direction: [0, 1, 0] }) };
    const drag = dragHandle(host, now({ linked: false }), { handle: "x", place, pointer: [0, 0], sight: side, top: 18, slop: 1 })!;
    drag.move([10, 0], {});
    drag.release();
    expect(box()).toEqual({ x: 20, y: 10, width: 50, height: 20 });
  });
});
