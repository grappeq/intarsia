// What the page says of a bar on the 4th axis where it said words of the bed, the module's lines by their fields, and the tool in view.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { MaterialHeld } from "../core/types";
import { axisView, boxDistance } from "../model/axisView";
import { editGreyed, pageName, pageNote, pageSize } from "../model/edgeView";
import { linesAfterEntry, withLine } from "./axisSettingsRows";
import { commitNumber, entryKind, NOT_TAKEN } from "./numberEntry";

describe("an edge's page on the axis", () => {
  const page = { width: 200, depth: 40, thickness: 60 };

  it("says the side as the headings do, and the bar's sizes by their names", () => {
    expect(pageNote(2, "back", { bar: "rectangular", angle: 90 })).toBe("Side 2: back face up, from above. Drawing here comes later.");
    expect(pageSize(page, "rectangular")).toBe("200 mm long, 40 wide, 60 thick");
    expect(pageSize(page, "round")).toBe("200 mm long, 40 across");
    expect(pageName("back", true)).toBe("the back face");
    expect(editGreyed(true)).toBe("Drawing on this face comes later");
  });

  it("is said as it was on the bed", () => {
    expect(pageNote(2, "back")).toBe("Side 2: the back edge, from above as it stands. Drawing here comes later.");
    expect(pageSize(page)).toBe("200 wide, 40 deep, 60 tall as it stands");
    expect(pageName("back", false)).toBe("the back edge's page");
    expect(editGreyed(false)).toBe("Drawing on an edge's page comes later");
  });
});

describe("the module's lines", () => {
  const show = (v: number | undefined) => (v === undefined ? "" : String(v));

  it("say a negative number, which is put back without being handed on", () => {
    let handed = 0;
    expect(commitNumber("?", 50, {}, show, () => (handed++, NOT_TAKEN), true)).toEqual({ text: "50", invalid: false });
    expect(handed).toBe(0);
    expect(entryKind("?", 50, {}, show)).toBe("unusable");
    expect(entryKind("", 50, {}, show)).toBe("unusable");
    expect(linesAfterEntry({}, "chuckDiameter", "unusable")).toEqual({ chuckDiameter: "A size of the 4th axis is more than 0 and at most 1000 mm." });
  });

  it("stand each by its own field, and go when that field holds a kept value", () => {
    const two = withLine(withLine({}, "jawsFace", "a"), "chuckDiameter", "b");
    expect(linesAfterEntry(two, "jawsFace", "kept")).toEqual({ chuckDiameter: "b" });
    expect(linesAfterEntry(two, "jawsFace", "new")).toBe(two);
    expect(entryKind("50", 50, {}, show)).toBe("kept");
    expect(entryKind("", undefined, { optional: true }, show)).toBe("kept");
    expect(entryKind("60", 50, {}, show)).toBe("new");
  });
});

describe("the view of a bar with a turn open", () => {
  const held = {
    held: "axis",
    bar: "rectangular",
    length: 200,
    inChuck: 15,
    sweptDiameter: 72,
    noToolGoes: { chuck: { diameter: 50, reachesTo: 15 }, tailstock: { diameter: 70, beginsAt: 200 }, clearance: 2 },
    module: { jawsFace: { value: 44 } },
  } as unknown as MaterialHeld;
  // As it lies at 270: 40 deep, 60 tall.
  const view = axisView(held, { depth: 60, thickness: 40 }, 60, true)!;
  const inBox = (point: readonly number[]) => point.every((v, i) => Math.abs(v - view.box.centre[i]) <= view.box.size[i] / 2 + 1e-9);

  it("takes the tool and its name into the box the camera fits", () => {
    expect(inBox(view.tool!.to)).toBe(true);
    for (const label of view.labels) expect(inBox([view.box.centre[0], view.box.centre[1], label.at[2]])).toBe(true);
  });

  it("stands the camera where every corner of the box is in the view, in a wide pane and in a tall one", () => {
    const d: [number, number, number] = [0, -0.77, 0.64];
    for (const aspect of [1.8, 0.5]) {
      const distance = boxDistance(d, view.box.size, 35, aspect);
      const tall = Math.tan((35 * Math.PI) / 360);
      for (const x of [-1, 1]) {
        for (const y of [-1, 1]) {
          for (const z of [-1, 1]) {
            const p = [(x * view.box.size[0]) / 2, (y * view.box.size[1]) / 2, (z * view.box.size[2]) / 2];
            const depth = distance - (p[1] * d[1] + p[2] * d[2]) / Math.hypot(...d);
            expect(Math.abs(p[0]) / (depth * tall * aspect)).toBeLessThanOrEqual(1);
            expect(Math.abs(-p[1] * d[2] + p[2] * -d[1]) / Math.hypot(...d) / (depth * tall)).toBeLessThanOrEqual(1);
          }
        }
      }
    }
  });
});
