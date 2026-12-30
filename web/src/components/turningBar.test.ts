import * as THREE from "three";
import { describe, expect, it } from "vitest";
import type { PocketPreview } from "../core/types";
import { MILL_LONG } from "../model/millStands";
import { LIFT, turnTo, windOf } from "../model/woundPath";
import { buildPath, dressView } from "./pathView";
import { buildMill, buildTurning, standMill } from "./turningBar";

/** How wide the mill is at a height above its tip, and whether anything is there, by the boxes of its parts. */
const parts = (mill: THREE.Group) =>
  (mill.updateMatrixWorld(true), mill.children).map((child) => {
    if (!child.visible) return null;
    const { min, max } = new THREE.Box3().setFromObject(child);
    return [max.x - mill.position.x, min.z - mill.position.z, max.z - mill.position.z].map((v) => Math.round(v * 1e4) / 1e4);
  });

describe("the mill over a turning bar", () => {
  it("is a plain rod without a shank, and hidden where none stands", () => {
    const mill = buildMill();
    standMill(mill, { at: [5, 10, -4], radius: 1.5 });
    expect(mill.position.toArray()).toEqual([5, 10, -4]);
    expect(parts(mill)).toEqual([[1.5, 0, MILL_LONG], null, null]);
    standMill(mill, null);
    expect(mill.visible).toBe(false);
  });

  it("widens to its shank and has its ball, and changes with the tool on the same geometry", () => {
    const mill = buildMill();
    const geometries = () => mill.children.map((child) => (child as THREE.Mesh).geometry);
    const before = geometries();
    standMill(mill, { at: [0, 0, 0], radius: 0.5, ball: 0.5, shank: { from: 4, diameter: 3.175 } });
    expect(parts(mill)).toEqual([[0.5, 0.5, 4], [0.5, 0, 1], [1.5875, 4, MILL_LONG]]);
    standMill(mill, { at: [0, 0, 0], radius: 1, shank: { from: 40, diameter: 3 } });
    expect(parts(mill)).toEqual([[1, 0, MILL_LONG], null, null]);
    expect(geometries()).toEqual(before);
  });
});

describe("the bar turned under the path", () => {
  const path = new Float32Array([0, 10, -1, 50, 10, -1, 0, 1, 1, 50, 10, -1, 50, 10, 8, 1, 1, 2]);
  const axis = { y: 10, z: -5 };
  const wind = windOf(path, new Float32Array([0, 100, 100, 100]), axis, "")!;
  const preview = { path, problems: [] } as unknown as PocketPreview;

  it("brings the end of the move shown under the tool, which does not turn, and lies as drawn with no path shown", () => {
    const { turning, bar } = buildTurning(axis);
    const view = buildPath(preview, 100, "#dcbd8e", [], wind);
    bar.add(view.group);
    const all = { showRapids: true, hideStock: false, moves: 1, marks: [] };
    dressView(view, null, () => {}, path, { ...all, showPath: true, turn: turnTo(wind, 100) }, turning);
    const { lines } = view.sets[0];
    const last = new THREE.Vector3().fromBufferAttribute(lines.geometry.getAttribute("position"), lines.geometry.drawRange.count - 1);
    turning.updateMatrixWorld();
    const [x, y, z] = lines.localToWorld(last).toArray();
    expect([x, y, z].map((v) => Math.round(v * 1e3) / 1e3)).toEqual([50, 10, -1 + LIFT]);
    expect(view.marker.parent).toBeNull();
    expect(view.marker.position.toArray()).toEqual([50, 10, -1]);
    dressView(view, null, () => {}, path, { ...all, showPath: false }, turning);
    expect(turning.rotation.x).toBe(0);
  });

  it("leaves a place where it was while it is not turned, and takes one back that was read on the turned bar", () => {
    const { turning, bar } = buildTurning(axis);
    expect(bar.localToWorld(new THREE.Vector3(1, 2, 3)).toArray()).toEqual([1, 2, 3]);
    turning.rotation.x = 1.2;
    const read = bar.localToWorld(new THREE.Vector3(1, 2, 3));
    expect(bar.worldToLocal(read).distanceTo(new THREE.Vector3(1, 2, 3))).toBeLessThan(1e-9);
  });
});
