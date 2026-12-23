// The meshes of a rectangular bar's front and back faces in the stock view. The mapping of the views onto them is model/walls.ts.

import * as THREE from "three";
import { footAt } from "../model/underside";
import { wallMesh, type WallSide } from "../model/walls";
import type { Walls } from "../state/useWalls";

/** The front and back faces of a bar, cut as their views say, darker the deeper; along the stock's own edge rows (model/walls.ts). */
export function buildFaces(
  walls: Walls,
  faces: readonly WallSide[],
  grid: { dx: number; dy: number; positions: Float32Array; foots: Float32Array | null; thickness: number; step: number; start: readonly [number, number]; side: THREE.Color; deep: THREE.Color; behind: object },
): THREE.Mesh[] {
  const { dx, dy, positions, foots, thickness, step, start, side, deep, behind } = grid;
  const across = positions[(dy - 1) * dx * 3 + 1] - positions[1];
  const meshes = faces.map((face) => {
    const row = face === "front" ? 0 : dy - 1;
    const columns = Array.from({ length: dx }, (_, i) => {
      const k = row * dx + i;
      return { x: positions[k * 3], top: positions[k * 3 + 2], foot: footAt(foots, k, thickness) };
    });
    return wallMesh(walls.views[face]!, walls.lying, face, columns, positions[row * dx * 3 + 1], start[0], thickness, step, across);
  });
  // The deepest of both is the darkest.
  const deepest = Math.max(0, ...meshes.map((mesh) => mesh.depths.reduce((a, b) => Math.max(a, b), 0)));
  const shade = new THREE.Color();
  return meshes.map((mesh) => {
    const colors = new Float32Array(mesh.depths.length * 3);
    mesh.depths.forEach((d, k) => {
      shade.copy(side).lerp(deep, deepest > 0 ? (d / deepest) * 0.85 : 0);
      colors.set([shade.r, shade.g, shade.b], k * 3);
    });
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(mesh.positions, 3));
    geometry.setAttribute("color", new THREE.BufferAttribute(colors, 3));
    geometry.setIndex(new THREE.BufferAttribute(mesh.index, 1));
    geometry.computeVertexNormals();
    return new THREE.Mesh(geometry, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.9, metalness: 0, side: THREE.DoubleSide, flatShading: true, ...behind }));
  });
}
