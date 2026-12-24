// A part scaled in the Scale mode: typed numbers and a drag, with a core that answers when the test says so.

import { beforeEach, describe, expect, it } from "vitest";
import type { Design, PlacedModel, Project } from "../core/types";
import { scaleOf, withScale } from "../model/scaledPart";
import type { PartScaled } from "../model/scalePart";
import type { Place } from "../model/scaleSums";
import type { About } from "../model/turnPart";
import { ANCHORS } from "./anchors";
import { partBox, selectionBox } from "./arrangeParts";
import { dropDrag, holdDrag, modeForProject, setEditMode, type Sight } from "./editMode";
import { newProject } from "./model";
import { keepPivot } from "./rotateMode";
import { turnedNow } from "./rotateTurned";
import { dragHandle, stillHeld, typeSize, type ScaleHost, type ScaleNow } from "./scaleDrags";
import { endScalePreview, previewNow, scaleState } from "./scaleMode";
import { askedFactor, partNow, resetParts, scaleAt, scalingPart, type PartHost } from "./scaleParts";

const bracket: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [40, 20, 6] };

let project: Project;
let said: { kind: string; text: string }[];
let calls: { scale: number; about: About; answer: (how?: "failed" | "dropped") => Promise<void> }[];

const part = () => project.design!.models![0];
const put = (model: PlacedModel) => void (project = { ...project, design: { ...project.design!, models: [model] } });

const parts: PartHost = {
  turned: (target) => partNow(project, target),
  say: (notice) => void said.push(notice),
  scalePart: (_id, scale, about) =>
    new Promise<PartScaled>((resolve) => {
      calls.push({
        scale,
        about,
        async answer(how) {
          if (how) resolve(how === "failed" ? { how, why: "The core says no." } : { how });
          else {
            const was = part();
            const f = scale / scaleOf(was);
            const next = withScale({ ...was, at: [about[0] + (was.at[0] - about[0]) * f, about[1] + (was.at[1] - about[1]) * f] as [number, number], size: was.size.map((v) => v * f) as [number, number, number] }, scale);
            put(next);
            resolve({ how: "scaled", placed: next, about, what: { changed: [], inSteps: [], same: [], added: [], lost: [], gone: [] }, notes: [], text: "bracket.step: part now larger." });
          }
          await new Promise((r) => setTimeout(r));
        },
      });
    }),
};
const host: ScaleHost = { edit: () => expect.fail("a part is not stretched by the page"), parts };

function now(anchor = 6): ScaleNow {
  const design = project.design!;
  const box = selectionBox(design, [], [1])!;
  const s = scaleOf(part());
  return {
    project: project.id,
    design,
    shapes: [],
    parts: [1],
    part: partNow(project, { project: project.id, shapes: [], parts: [1], anchor, zRef: "top" }),
    box,
    anchor: ANCHORS[anchor].at,
    linked: true,
    base: [box.width / s, box.height / s],
  };
}

const sight: Sight = { project: (p) => [p[0], 100 - p[1]], ray: ([x, y]) => ({ origin: [x, 100 - y, 1e6], direction: [0, 0, -1] }) };
const place: Place = { u: 1, v: 1, out: [1, 1], off: 17, shift: [0, 0] };
const take = (of = now()) => dragHandle(host, of, { handle: "both", place, pointer: [0, 0], sight, top: 0, slop: 1 });

beforeEach(() => {
  setEditMode(null);
  resetParts();
  endScalePreview();
  modeForProject("first");
  setEditMode("scale");
  const design: Design = { sourceName: "t", width: 200, height: 100, scale: 1, mirror: false, layers: [{ id: 0, name: "Layer 1" }], regions: [], models: [bracket] };
  project = { ...newProject(), design };
  said = [];
  calls = [];
});

describe("a size typed for a part", () => {
  it("is of the size in its file, whichever field it is typed in and however the part is scaled already", async () => {
    typeSize(host, now(), "percent", 120);
    expect(calls.map((c) => c.scale)).toEqual([1.2]);
    await calls[0].answer();
    expect(said).toEqual([{ kind: "info", text: "bracket.step: part now larger." }]);
    expect([scaleAt(part(), "w", 40), scaleAt(part(), "h", 10), scaleAt(part(), "percent", 100)]).toEqual([1, 0.5, 1]);
    typeSize(host, now(), "w", 20);
    await calls[1].answer();
    expect(scaleOf(part())).toBe(0.5);
    typeSize(host, now(), "percent", 100);
    await calls[2].answer();
    expect(scaleOf(part())).toBe(1);
  });

  it("is of the box as shown for a part turned aslant", () => {
    put({ ...bracket, turn: 30 });
    const [x0, , x1] = partBox(part());
    expect(scaleAt(part(), "w", (x1 - x0) * 2)).toBe(2);
  });

  it("is shown at that size until the core has answered, and scaled about the reference point", async () => {
    typeSize(host, now(8), "percent", 200);
    expect(calls[0].about).toEqual([60, 30, 6]);
    expect(scaleState().preview).toMatchObject({ part: { id: 1, was: 1 }, fx: 2, fy: 2, handle: null });
    await calls[0].answer();
    expect(scaleState()).toMatchObject({ preview: null, ended: "kept", settled: { percent: 1 } });
    expect(partBox(part())).toEqual([-20, 30, 60, 70]);
  });

  it("is about the box's reference point, wherever the point is that Rotate kept", () => {
    const target = { project: project.id, shapes: [], parts: [1], anchor: 6, zRef: "top" as const };
    const turned = turnedNow(project, target)!;
    keepPivot(turned.key, turned.stamp, [25, 33, 2]);
    expect(turnedNow(project, target)!.pivot).toEqual([25, 33, 2]);
    typeSize(host, now(), "percent", 200);
    expect(calls[0].about).toEqual([20, 30, 6]);
  });

  it("counts each of several typed quickly, one after another", async () => {
    const first = now();
    typeSize(host, first, "percent", 150);
    typeSize(host, first, "w", 80);
    typeSize(host, first, "percent", 50);
    expect(calls).toHaveLength(1);
    expect(askedFactor(first.part!.key, 1)).toBe(0.5);
    await calls[0].answer();
    await calls[1].answer();
    await calls[2].answer();
    expect(calls.map((c) => c.scale)).toEqual([1.5, 2, 0.5]);
    expect(scaleState().asked).toEqual([]);
    expect(scalingPart()).toBe(false);
  });

  it("back to the size there was, while another is being made, is made too", async () => {
    const first = now();
    typeSize(host, first, "percent", 150);
    typeSize(host, first, "percent", 100);
    await calls[0].answer();
    expect(calls.map((c) => c.scale)).toEqual([1.5, 1]);
  });

  it("out of the limits is refused in the row, and nothing is asked of the core", () => {
    for (const [field, value] of [["percent", 9], ["percent", 1001], ["w", 3]] as const) {
      typeSize(host, now(), field, value);
      expect(scaleState().fault?.text).toBe("10% to 1000% only");
    }
    expect(calls).toHaveLength(0);
    expect(scaleState()).toMatchObject({ preview: null, asked: [], settled: { percent: 2, w: 1 } });
    typeSize(host, now(), "w", 400);
    expect(calls[0].scale).toBe(10);
    expect(scaleState().fault).toBeNull();
  });

  it("at which a part off the bottom would reach it is refused in the row, and a drag stops short of it", async () => {
    // 6 high, its top 24 up: at 400 % it would lie on the bottom.
    put({ ...bracket, lift: 18 });
    for (const value of [400, 1000]) typeSize(host, now(), "percent", value);
    expect(scaleState().fault?.text).toBe("Up to 399%: larger reaches the stock's bottom");
    expect(calls).toHaveLength(0);
    const drag = take()!;
    drag.move([4000, -2000], {});
    expect(scaleState().preview!.label).toBe("399%");
    drag.release();
    expect(calls.map((c) => c.scale)).toEqual([3.99]);
    await calls[0].answer();
  });

  it("of what it is already changes nothing", () => {
    typeSize(host, now(), "percent", 100);
    typeSize(host, now(), "h", 20.001);
    expect(calls).toHaveLength(0);
  });

  it("that fails is said in a notice, whatever is selected or on by then, with the old size back", async () => {
    typeSize(host, now(), "percent", 150);
    await calls[0].answer("failed");
    expect(scaleState()).toMatchObject({ preview: null, ended: "back", fault: null });
    expect(said).toEqual([{ kind: "error", text: "The core says no." }]);
    said = [];
    typeSize(host, now(), "percent", 150);
    setEditMode(null);
    await calls[1].answer("failed");
    expect(said).toEqual([{ kind: "error", text: "The core says no." }]);
  });

  it("is dropped, and said so, where the part was changed or another project opened meanwhile, and what waits goes with it", async () => {
    const first = now();
    typeSize(host, first, "percent", 150);
    typeSize(host, first, "percent", 160);
    project = { ...newProject(), id: "another" };
    await calls[0].answer("dropped");
    expect(calls).toHaveLength(1);
    expect(said.map((s) => s.text)).toEqual(["Not scaled: it was changed meanwhile.", "Not scaled: it is no longer there, or another project is open."]);
    expect(scaleState().asked).toEqual([]);
  });

  it("still made as the mode ends, it is shown no more", async () => {
    typeSize(host, now(), "percent", 150);
    setEditMode(null);
    expect(scaleState().preview).toBeNull();
    await calls[0].answer();
    expect(scaleOf(part())).toBe(1.5);
  });
});

describe("a part's handle", () => {
  it("is scaled once, at the release, and shown meanwhile", async () => {
    const drag = take()!;
    drag.move([8, -4], {});
    expect(scaleState().preview).toMatchObject({ part: { id: 1 }, label: "120%" });
    expect(calls).toHaveLength(0);
    drag.release();
    expect(calls.map((c) => c.scale)).toEqual([1.2]);
    // Shown as dragged, with no handle, until the core has answered.
    expect(scaleState().preview).toMatchObject({ handle: null, fx: 1.2 });
    await calls[0].answer();
    expect(scaleState().preview).toBeNull();
  });

  it("counts on from the scale the part has: by whole percent of its file's size, tens with Shift", () => {
    put({ ...bracket, scale: 1.2, size: [48, 24, 7.2] });
    const drag = take()!;
    drag.move([5, 0], {});
    expect(scaleState().preview!.label).toBe("130%");
    drag.move([6, -3], { shift: true });
    expect(scaleState().preview!.label).toBe("140%");
    drag.release();
    expect(calls[0].scale).toBe(1.4);
  });

  it("stops at the limits", () => {
    const drag = take()!;
    drag.move([-400, 200], {});
    expect(scaleState().preview!.label).toBe("10%");
    drag.move([4000, -2000], { ctrl: true });
    expect(scaleState().preview!.label).toBe("1000%");
    drag.release();
    expect(calls[0].scale).toBe(10);
  });

  it("is not taken hold of while the part is being scaled", async () => {
    typeSize(host, now(), "percent", 150);
    expect(take()).toBeNull();
    await calls[0].answer();
    const drag = take();
    expect(drag).not.toBeNull();
    drag!.cancel();
  });

  it("is put back by the mode ending and by a change of the part, the selection or the reference point", () => {
    const changes: (() => ScaleNow)[] = [() => now(0), () => (put({ ...bracket, at: [0, 0] }), now()), () => ({ ...now(), parts: [], part: null })];
    for (const change of changes) {
      put(bracket);
      const drag = take()!;
      drag.move([8, -4], {});
      stillHeld(now());
      expect(scaleState().preview).not.toBeNull();
      stillHeld(change());
      expect(scaleState()).toMatchObject({ preview: null, ended: "back" });
      drag.release();
    }
    expect(calls).toHaveLength(0);
  });

  it("let go of where it began changes nothing, and makes what waits", () => {
    const drag = take()!;
    holdDrag(drag.cancel);
    typeSize(host, now(), "percent", 150);
    expect(calls).toHaveLength(0);
    dropDrag();
    drag.release();
    expect(calls.map((c) => c.scale)).toEqual([1.5]);
  });
});

describe("what is shown of a part being scaled", () => {
  it("ends as soon as the drawing has it at its new size, so that it is not shown twice as large", () => {
    typeSize(host, now(), "percent", 150);
    expect(previewNow([bracket])).not.toBeNull();
    expect(previewNow([{ ...bracket, scale: 1.5 }])).toBeNull();
    expect(previewNow([])).toBeNull();
  });
});
