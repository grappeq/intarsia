// What a view of a bar on the 4th axis is fitted to with "Show chucks" off, and the camera that goes with it.

import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { buildFirstTop, ON_BAR } from "../components/firstTopMark";
import type { MaterialHeld } from "../core/types";
import { axisView, boxWith, fitBox, type AxisView, type Point, type ViewBox } from "./axisView";
import { cameraPlan, copyCamera, directionOf, fittedToBox, keepAt, type CameraKept } from "./turnCamera";

const held = (farEnd: "chuck" | "tailstock"): MaterialHeld => ({
  held: "axis",
  bar: "rectangular",
  length: 200,
  farEnd,
  jawsGrip: { chuck: 15, secondChuck: farEnd === "chuck" ? 15 : null },
  sweptDiameter: 72,
  noToolGoes: {
    chuck: { diameter: 100, reachesTo: 0 },
    tailstock: farEnd === "tailstock" ? { diameter: 90, beginsAt: 200 } : null,
    secondChuck: farEnd === "chuck" ? { diameter: 100, beginsAt: 200 } : null,
    clearance: 2,
  },
  module: { jawsFace: { value: 44, typed: false } } as MaterialHeld["module"],
});

const view = (farEnd: "chuck" | "tailstock", turnOpen = false): AxisView => axisView(held(farEnd), { depth: 60, thickness: 40 }, 40, turnOpen)!;

const holds = (box: ViewBox, point: Point) => point.every((v, i) => Math.abs(v - box.centre[i]) <= box.size[i] / 2 + 1e-9);

/** Every corner of the bar and its grey ends, and of the mark on it. */
const drawn = (v: AxisView): Point[] => {
  const xs = [0, v.length, ...v.ends.flatMap((e) => [e.from, e.to])];
  const corners = xs.flatMap((x) => [-30, 30].flatMap((dy) => [-20, 20].map((dz): Point => [x, v.y + dy, v.z + dz])));
  const mark = new THREE.Box3().setFromObject(buildFirstTop(v, "#000000").getObjectByName(ON_BAR)!);
  return [...corners, ...[mark.min, mark.max].map((p): Point => [p.x, v.y + p.y, v.z + p.z])];
};

describe("the box of the bar alone", () => {
  it.each(["chuck", "tailstock"] as const)("holds the bar, its grey ends and the mark, and is smaller than the other, with a %s at the far end", (farEnd) => {
    const v = view(farEnd);
    for (const point of drawn(v)) expect(holds(v.barBox, point)).toBe(true);
    expect(v.barBox.size[0]).toBe(farEnd === "chuck" ? 230 : 215);
    expect(v.barBox.size[0]).toBeLessThan(v.box.size[0]);
    expect(v.barBox.size[1]).toBeLessThan(v.box.size[1]);
    expect(v.barBox.size[2]).toBeLessThan(v.box.size[2]);
  });

  it.each(["chuck", "tailstock"] as const)("takes in the circle, the tool and its name while a turn is open, with a %s at the far end", (farEnd) => {
    const v = view(farEnd, true);
    const { x, radius } = v.circle!;
    for (const [dy, dz] of [[radius, 0], [-radius, 0], [0, radius], [0, -radius]]) expect(holds(v.barBox, [x, v.y + dy, v.z + dz])).toBe(true);
    expect(holds(v.barBox, v.tool!.from)).toBe(true);
    expect(holds(v.barBox, v.tool!.to)).toBe(true);
    const name = v.labels.find((label) => !label.holding)!;
    expect(holds(v.barBox, name.at)).toBe(true);
  });

  it("is what the view is fitted to with the chucks hidden, and the other with them shown", () => {
    const v = view("chuck");
    expect(fitBox(v, true)).toBe(v.box);
    expect(fitBox(v, false)).toBe(v.barBox);
  });

  it("is widened by what else is in view, raised with it", () => {
    const box = boxWith([0, 0, 0], [10, 10, 10], { centre: [5, 5, 0], size: [30, 4, 4] }, 10);
    expect(box).toEqual({ centre: [5, 5, 6], size: [30, 10, 12] });
  });
});

describe("the camera and the switch", () => {
  const direction = directionOf({ position: [3, -4, 12], target: [0, 0, 0] })!;

  it("is fitted from the side it was on, aimed at the box's middle, nearer for the bar alone", () => {
    const v = view("chuck");
    const away = (chucks: boolean) => {
      const at = fittedToBox(direction, fitBox(v, chucks), 35, 1.5);
      expect(at.target).toEqual(fitBox(v, chucks).centre);
      directionOf(at)!.forEach((d, i) => expect(d).toBeCloseTo(direction[i]));
      return Math.hypot(...at.position.map((p, i) => p - at.target[i]));
    };
    expect(away(false)).toBeLessThan(away(true));
  });

  it("is kept with what it was fitted to, and fitted again where the switch has changed since", () => {
    const kept: CameraKept = {};
    keepAt(kept, [3, -4, 12], [0, 0, 0], "", true);
    expect(cameraPlan(kept, "", true).kind).toBe("keep");
    expect(cameraPlan(kept, "", false)).toMatchObject({ kind: "refit", switched: true });
    expect(cameraPlan(copyCamera(kept), "", true).kind).toBe("keep");
    // On the bed the switch says nothing.
    expect(cameraPlan(kept, "").kind).toBe("keep");
    keepAt(kept, [3, -4, 12], [0, 0, 0], "", false);
    expect(kept).not.toHaveProperty("bar");
    expect(cameraPlan(kept, "", false).kind).toBe("keep");
    expect(cameraPlan(kept, "", true)).toMatchObject({ kind: "refit", switched: true });
    expect(cameraPlan(kept, "other", false)).not.toHaveProperty("switched");
  });
});
