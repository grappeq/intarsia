// Where the first top's mark lies on a bar on the 4th axis, and which of the two is shown.

import * as THREE from "three";
import { describe, expect, it, vi } from "vitest";
import type { MaterialHeld } from "../core/types";
import { axisView, type AxisView } from "../model/axisView";
import { slantRotation } from "../model/slant";
import type { RoundBar } from "../model/roundBar";
import { createChucksView } from "../state/chucksView";
import { createFirstTopView } from "../state/firstTopView";
import { lieOfAngle } from "../state/axisTurn";
import { lieKey } from "../model/lie";
import { buildFirstTop, followFirstTop, inkOn, ON_BAR, ON_CHUCK } from "./firstTopMark";

const held = (over: Partial<MaterialHeld> = {}): MaterialHeld => ({
  held: "axis",
  bar: "rectangular",
  length: 200,
  farEnd: "tailstock",
  jawsGrip: { chuck: 15, secondChuck: null },
  sweptDiameter: 72,
  noToolGoes: { chuck: { diameter: 50, reachesTo: 0 }, tailstock: { diameter: 70, beginsAt: 200 }, secondChuck: null, clearance: 2 },
  module: { jawsFace: { value: 44, typed: false } } as MaterialHeld["module"],
  ...over,
});

const rect = { depth: 60, thickness: 40 };
const round = { depth: 50, thickness: 50 };

/** The points of the mark's `name`, each as x, how far out from the axis toward `out`, and how far across. */
function points(view: AxisView, name: string, turned?: RoundBar): { x: number; out: number; side: number; far: number }[] {
  const group = buildFirstTop(view, "#000000", { colour: "#c8a878", turned }).getObjectByName(name)!;
  const at = (group.children[0] as THREE.Mesh).geometry.getAttribute("position");
  const { out, side } = view.mark;
  return Array.from({ length: at.count }, (_, i) => ({
    x: at.getX(i),
    out: at.getY(i) * out[0] + at.getZ(i) * out[1],
    side: at.getY(i) * side[0] + at.getZ(i) * side[1],
    far: Math.hypot(at.getY(i), at.getZ(i)),
  }));
}

const span = (values: number[]) => [Math.min(...values), Math.max(...values)];

/** The section as it lies after `angle`, and the rotation of it. */
function lying(angle: number, first: { depth: number; thickness: number }) {
  if (angle % 90 === 0) {
    const thickness = angle % 180 === 0 ? first.thickness : first.depth;
    return { thickness, lie: angle ? lieKey(lieOfAngle(angle as 90 | 180 | 270)) : "", deep: undefined };
  }
  const [c, s] = [Math.cos((angle * Math.PI) / 180), Math.sin((angle * Math.PI) / 180)].map(Math.abs);
  return { thickness: first.depth * s + first.thickness * c, lie: slantRotation(angle).flat().join(","), deep: first.depth * c + first.thickness * s };
}

describe("the mark of the first top", () => {
  it.each(["rectangular", "round"] as const)("lies on the middle of the first chuck's grey end, on the side first up, of a %s bar turned any way", (bar) => {
    const first = bar === "round" ? round : rect;
    for (const angle of [0, 90, 180, 270, 30]) {
      const { thickness, lie, deep } = lying(angle, first);
      const view = axisView(held({ bar }), first, thickness, false, lie, deep)!;
      // The way the side looks: up, turned about X by the angle.
      expect(view.mark.out[0]).toBeCloseTo(-Math.sin((angle * Math.PI) / 180));
      expect(view.mark.out[1]).toBeCloseTo(Math.cos((angle * Math.PI) / 180));
      const at = points(view, ON_BAR);
      expect(at.length).toBeGreaterThan(0);
      const [from, to] = span(at.map((p) => p.x));
      expect((from + to) / 2).toBeCloseTo(-7.5, 0);
      expect(to - from).toBeCloseTo(0.45 * 15, 0);
      const [left, right] = span(at.map((p) => p.side));
      expect(left + right).toBeCloseTo(0);
      expect(right).toBeGreaterThan(0.4 * (to - from));
      expect(right).toBeLessThan(0.5 * (to - from));
      // Just proud of the surface, and bent with it where the bar is round.
      for (const p of at) expect((bar === "round" ? p.far : p.out) - first.thickness / 2).toBeCloseTo(0.1, 1);
      // The tip is toward the stock.
      const wide = (x: number) => Math.max(...at.filter((p) => Math.abs(p.x - x) < 0.01).map((p) => p.side));
      expect(wide(to)).toBeLessThan(wide(from) / 4);
    }
  });

  it("stays on a short grey end, and takes no more than half the bar's smaller side", () => {
    const short = points(axisView(held({ jawsGrip: { chuck: 3, secondChuck: null } }), rect, 40, false)!, ON_BAR);
    const [from, to] = span(short.map((p) => p.x));
    expect(from).toBeGreaterThanOrEqual(-3);
    expect(to).toBeLessThanOrEqual(0);
    const thin = points(axisView(held({ jawsGrip: { chuck: 40, secondChuck: null } }), { depth: 60, thickness: 10 }, 10, false)!, ON_BAR);
    const [a, b] = span(thin.map((p) => p.x));
    expect(b - a).toBeCloseTo(5, 0);
    for (const p of thin) expect(Math.abs(p.side)).toBeLessThan(30);
  });

  it("lies on the first mm of the stock where the grip is not known, the second chuck's known or not", () => {
    for (const jawsGrip of [null, { chuck: null, secondChuck: 15 }]) {
      const [from, to] = span(points(axisView(held({ jawsGrip }), rect, 40, false)!, ON_BAR).map((p) => p.x));
      expect(from).toBeGreaterThan(-1e-6);
      expect(to).toBeLessThanOrEqual(6);
    }
  });

  it("lies on a turned bar as it is turned there, and not where nothing is left", () => {
    const view = axisView(held({ bar: "round", jawsGrip: null }), round, 50, false)!;
    const turned = (radius: (column: number) => number): RoundBar => ({ columns: 20, rows: 72, cell: 1, start: 0, reaches: 25, radii: Float32Array.from({ length: 20 * 72 }, (_, k) => radius(k % 20)), against: new Float32Array(0) });
    for (const p of points(view, ON_BAR, turned(() => 12))) expect(p.far).toBeCloseTo(12.1);
    const gone = points(view, ON_BAR, turned((i) => (i < 3 ? 0 : 12)));
    expect(gone.length).toBeGreaterThan(0);
    expect(span(gone.map((p) => p.x))[0]).toBeGreaterThanOrEqual(3 - 0.5);
    expect(points(view, ON_BAR, turned(() => 0))).toHaveLength(0);
  });

  it("lies on the front of the first chuck's body, bent round it", () => {
    const view = axisView(held(), rect, 60, false, lieKey(lieOfAngle(90)))!;
    const at = points(view, ON_CHUCK);
    const { body } = view.chuck;
    const [from, to] = span(at.map((p) => p.x));
    expect(to).toBeLessThan(body.to);
    expect(from).toBeGreaterThan((body.from + body.to) / 2);
    for (const p of at) {
      expect(p.far).toBeCloseTo(body.radius + 0.1);
      expect(p.out).toBeGreaterThan(0);
    }
  });

  it("lies on the middle of the chuck's body where the jaws are drawn before it, clear of the chuck's name", () => {
    const view = axisView(held(), rect, 40, false)!;
    const behind: AxisView = { ...view, chuck: { body: { from: -66, to: -20, radius: 25 } }, jaws: { first: { face: -20, blocks: [] }, second: null, thick: 8, tilt: 0 } as unknown as AxisView["jaws"] };
    const [from, to] = span(points(behind, ON_CHUCK).map((p) => p.x));
    expect((from + to) / 2).toBeCloseTo(-43, 0);
    expect(to).toBeLessThan(view.labels[0].at[0] - 10);
  });

  it("is drawn faint through what hides it and full where seen, in near-black or near-white on the stock", () => {
    const view = axisView(held({ jawsGrip: null }), rect, 40, false)!;
    const colours = (stock: string) => {
      const group = buildFirstTop(view, "#1a1f25", { colour: stock });
      return [ON_BAR, ON_CHUCK].map((name) => (group.getObjectByName(name)!.children as THREE.Mesh[]).map((m) => m.material as THREE.MeshBasicMaterial));
    };
    const [[faint, full], [chuck]] = colours("#3a2a1e");
    expect([faint.opacity, faint.depthTest, full.opacity, full.depthTest]).toEqual([0.28, false, 0.85, true]);
    expect(`#${full.color.getHexString()}`).toBe("#ffffff");
    expect(`#${chuck.color.getHexString()}`).toBe("#1a1f25");
    expect(inkOn("#e8d3a8")).toBe("#14181d");
  });
});

describe("the faint one, seen through what hides it", () => {
  it("is near-white for a camera under the bar, whose undersides are dark, and in its own ink from above", () => {
    const group = buildFirstTop(axisView(held(), rect, 40, false)!, "#1a1f25");
    // As a view has it: the bar's axis is not at the height 0.
    group.position.z = -20;
    group.updateMatrixWorld(true);
    const [faint, full] = group.getObjectByName(ON_CHUCK)!.children as THREE.Mesh[];
    const seenFrom = (z: number) => {
      const camera = new THREE.PerspectiveCamera();
      camera.position.set(0, -100, z);
      camera.updateMatrixWorld(true);
      for (const mesh of [faint, full]) mesh.onBeforeRender(null!, null!, camera, null!, null!, null!);
      return [faint, full].map((mesh) => mesh.material as THREE.MeshBasicMaterial).map((m) => [`#${m.color.getHexString()}`, m.opacity]);
    };
    expect(seenFrom(-60)).toEqual([["#ffffff", 0.45], ["#1a1f25", 0.85]]);
    expect(seenFrom(-10)).toEqual([["#1a1f25", 0.28], ["#1a1f25", 0.85]]);
  });
});

describe("Show first top, as a view follows it", () => {
  const store = () => ({ getItem: () => null, setItem: () => undefined });

  it("shows one of the two as Show chucks stands, none while off, and draws at each change", () => {
    const [chucks, top] = [createChucksView(store), createFirstTopView(store)];
    const onStock = new THREE.Group();
    onStock.add(buildFirstTop(axisView(held(), rect, 40, false)!, "#000000"));
    const shown = () => [ON_BAR, ON_CHUCK].map((name) => onStock.getObjectByName(name)!.visible);
    const draw = vi.fn();
    const stop = followFirstTop(onStock, draw, chucks, top);
    expect(shown()).toEqual([true, false]);
    expect(draw).not.toHaveBeenCalled();
    chucks.set(true);
    expect(shown()).toEqual([false, true]);
    top.set(false);
    expect(shown()).toEqual([false, false]);
    chucks.set(false);
    expect(shown()).toEqual([false, false]);
    top.set(true);
    expect(shown()).toEqual([true, false]);
    expect(draw).toHaveBeenCalledTimes(4);
    stop();
    chucks.set(true);
    expect(shown()).toEqual([true, false]);
    expect(draw).toHaveBeenCalledTimes(4);
  });
});
