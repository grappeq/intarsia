// The side walls' meshes, on a grid that does not start at the bar's own X 0.

import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { FIRST_LIE } from "../model/lie";
import { buildFaces } from "./wallFaces";

describe("the side walls' meshes", () => {
  // A bar 8 along, 2 across and 2 thick, its front cut 0.5 deep from X 6 to 7, in the lower half.
  const seen = { nx: 8, ny: 2, cell: 1, start: [0, 0] as [number, number], thickness: 2, rotation: [[1, 0, 0], [0, 0, 1], [0, -1, 0]] as const };
  const heights = new Float32Array(16);
  heights[6] = -0.5;
  const walls = { lying: { lie: FIRST_LIE, size: [8, 2, 2] as const }, views: { front: { seen: seen as never, heights } }, note: "" };

  it("sets in the column that stands there on the bar, by the grid's start", () => {
    // The grid drawn begins at the bar's X 4: its columns are at 0.5 to 3.5.
    const [dx, dy] = [4, 2];
    const positions = new Float32Array(dx * dy * 3);
    for (let j = 0; j < dy; j++) for (let i = 0; i < dx; i++) positions.set([i + 0.5, j * 2, 0], (j * dx + i) * 3);
    const [mesh] = buildFaces(walls, ["front"], { dx, dy, positions, foots: null, thickness: 2, step: 1, start: [4, 0], side: new THREE.Color("#fff"), deep: new THREE.Color("#000"), behind: {} });
    const at = mesh.geometry.getAttribute("position");
    const deepest = new Map<number, number>();
    for (let k = 0; k < at.count; k++) deepest.set(at.getX(k), Math.max(deepest.get(at.getX(k)) ?? 0, at.getY(k)));
    // X 6 to 7 of the bar is the grid's column at 2.5.
    expect([...deepest]).toEqual([[0.5, 0], [1.5, 0], [2.5, 0.5], [3.5, 0]]);
  });
});
