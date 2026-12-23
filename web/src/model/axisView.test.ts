import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { AXIS_METAL, buildAxis } from "../components/axisScene";
import type { MaterialHeld } from "../core/types";
import { axisView, CHUCK_BODY, sectionLying, TAILSTOCK_BODY } from "./axisView";

/** A bar 200 long, 15 in the jaws, on the tailstock, as `materialHeld` says it. */
function held(over: Partial<MaterialHeld> = {}): MaterialHeld {
  return {
    held: "axis",
    bar: "rectangular",
    length: 200,
    inChuck: 15,
    sweptDiameter: 72.111,
    noToolGoes: { chuck: { diameter: 50, reachesTo: 15 }, tailstock: { diameter: 70, beginsAt: 200 }, clearance: 2 },
    module: { jawsFace: { value: 44, typed: false } } as MaterialHeld["module"],
    ...over,
  };
}

const first = { depth: 60, thickness: 40 };

describe("the bar on the axis in the 3D view", () => {
  it("draws nothing on the bed, or before the core has answered", () => {
    expect(axisView(undefined, first, 40, false)).toBeNull();
    expect(axisView(held({ held: "bed", noToolGoes: undefined }), first, 40, false)).toBeNull();
    expect(axisView(held({ length: null }), first, 40, false)).toBeNull();
  });

  it("draws the chuck and the tailstock as large as the core says no tool goes", () => {
    const view = axisView(held(), first, 40, false)!;
    expect(view.chuck.body).toEqual({ from: -CHUCK_BODY, to: 0, radius: 25 });
    expect(view.chuck.over).toEqual({ from: 0, to: 15, radius: 25 });
    expect(view.tailstock).toEqual({ from: 200, to: 200 + TAILSTOCK_BODY, radius: 35 });
    expect(view.circle).toBeNull();
    expect(view.x0).toBe(15 - 44);
  });

  it("keeps the axis through the middle of the bar at every quarter angle", () => {
    for (const thickness of [40, 60]) {
      const view = axisView(held(), first, thickness, false)!;
      const { deep, high } = sectionLying(thickness, first);
      expect(high).toBe(thickness);
      expect([view.y, view.z]).toEqual([deep / 2, -thickness / 2]);
      expect(view.band).toEqual({ to: 15, round: false, deep: deep + 0.2, high: high + 0.2 });
    }
  });

  it("keeps a square bar's section", () => {
    expect(sectionLying(50, { depth: 50, thickness: 50 })).toEqual({ deep: 50, high: 50 });
  });

  it("marks a round bar's stretch round", () => {
    const view = axisView(held({ bar: "round" }), { depth: 50, thickness: 50 }, 50, false)!;
    expect(view.band).toEqual({ to: 15, round: true, radius: 25.1 });
  });

  it("has no tailstock for a free end", () => {
    const h = held();
    const view = axisView({ ...h, noToolGoes: { ...h.noToolGoes!, tailstock: null } }, first, 40, false)!;
    expect(view.tailstock).toBeNull();
    expect(view.box.size[0]).toBe(200 + CHUCK_BODY);
  });

  it("draws the chuck to the bar's end and no stretch where the stretch in the jaws is not said", () => {
    const h = held({ inChuck: null });
    const view = axisView({ ...h, noToolGoes: { ...h.noToolGoes!, chuck: { diameter: 50, reachesTo: null } } }, first, 40, false)!;
    expect(view.chuck.body.to).toBe(0);
    expect(view.chuck.over).toBeNull();
    expect(view.band).toBeNull();
    expect(view.x0).toBeNull();
  });

  it("draws the circle the bar sweeps only while a turn is open", () => {
    expect(axisView(held(), first, 40, true)!.circle).toEqual({ x: 200.5, radius: 72.111 / 2 });
    expect(axisView(held(), first, 40, false)!.circle).toBeNull();
  });

  it("has the chuck, the bar, the tailstock and the circle all in view", () => {
    const { box } = axisView(held(), first, 40, true)!;
    expect(box.size[0]).toBe(CHUCK_BODY + 200 + TAILSTOCK_BODY);
    expect(box.size[1]).toBeCloseTo(72.111);
    expect(box.centre).toEqual([(-CHUCK_BODY + 200 + TAILSTOCK_BODY) / 2, 30, -20]);
  });

  it("makes meshes about the axis, the mark going with the stock", () => {
    const { fixed, onStock } = buildAxis(axisView(held(), first, 40, true)!, AXIS_METAL);
    const size = new THREE.Box3().setFromObject(fixed);
    expect([size.min.x, size.max.x]).toEqual([-CHUCK_BODY, 200 + TAILSTOCK_BODY]);
    expect((size.min.y + size.max.y) / 2).toBeCloseTo(30);
    expect((size.min.z + size.max.z) / 2).toBeCloseTo(-20);
    expect(fixed.children.filter((o) => (o as THREE.Mesh).isMesh)).toHaveLength(3);
    expect(fixed.children.filter((o) => o.type === "Line")).toHaveLength(1);
    const mark = new THREE.Box3().setFromObject(onStock);
    expect([mark.min.x, mark.max.x]).toEqual([0, 15]);
  });
});
