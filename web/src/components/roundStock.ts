// The meshes of a turned bar drawn round (model/roundBar.ts), in the colours of the difference from the part where asked. Free of the
// window: the colours are handed in.

import * as THREE from "three";
import type { AxisView } from "../model/axisView";
import { roundMesh, rowEnds, type Paint, type RoundBar } from "../model/roundBar";
import { againstColour, againstColours } from "./against";

/** The line along the bar stands this much proud of its surface, mm. */
const PROUD = 0.1;
/** Where no more than this stands from the axis, mm, nothing is left for the line to lie on: the bar turned away down to its axis. */
const LEAST_UNDER_LINE = 0.2;

/** The material's colour, and over it the difference from the part's where `smallest` is given, as the flat stock is coloured. */
export function roundPaint(material: string, smallest: number | null): Paint {
  const base = new THREE.Color(material);
  const plain = [base.r, base.g, base.b];
  if (smallest === null) return () => plain;
  const colours = againstColours(material);
  const tones = new Map<string, THREE.Color>();
  const mixed = [0, 0, 0];
  return (difference) => {
    const said = againstColour(difference, undefined, smallest, colours);
    if (!said) return plain;
    let tone = tones.get(said.colour);
    if (!tone) tones.set(said.colour, (tone = new THREE.Color(said.colour)));
    mixed[0] = base.r + (tone.r - base.r) * said.mix;
    mixed[1] = base.g + (tone.g - base.g) * said.mix;
    mixed[2] = base.b + (tone.b - base.b) * said.mix;
    return mixed;
  };
}

/** The bar as a group, to stand in the place of the stock seen from above, no longer than the bar. `smallest` null: no difference is coloured. */
export function buildRoundStock(bar: RoundBar, axis: Pick<AxisView, "y" | "z" | "length">, lie: string, material: string, smallest: number | null): THREE.Group {
  const { positions, colors, index } = roundMesh(bar, axis, lie, roundPaint(material, smallest), [0, axis.length]);
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setAttribute("color", new THREE.BufferAttribute(colors, 3));
  geometry.setIndex(new THREE.BufferAttribute(index, 1));
  // Flat shading: the faces and facets are lit as they stand, and no normals are worked out. Pushed back a little, as the stock is.
  const surface = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.85, metalness: 0, flatShading: true, side: THREE.DoubleSide, polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 1 });
  const group = new THREE.Group();
  group.add(new THREE.Mesh(geometry, surface));
  return group;
}

/**
 * The line where the top was as the bar first lay, laid on the turned surface in the place of the straight rod (`buildAxis`, named
 * "mark"), which would stand in the air where the bar is turned down. It ends with the material, and leaves out a stretch turned
 * away or cut through. `onStock` stands on the axis.
 */
export function layRoundMark(onStock: THREE.Group, bar: RoundBar, view: AxisView, lie: string): void {
  const rod = onStock.getObjectByName("mark") as THREE.Mesh | undefined;
  if (!rod) return;
  const material = rod.material as THREE.MeshBasicMaterial;
  rod.geometry.dispose();
  onStock.remove(rod);
  const left = new Float32Array(bar.columns);
  const right = new Float32Array(bar.columns);
  rowEnds(bar, 0, left, right);
  const half = Math.max(0.6, view.mark.to[0] / 300);
  // Which way the row goes, and across it.
  const m = lie === "" ? null : lie.split(",").map(Number);
  const [y, z] = m && m.length === 9 ? [m[5], m[8]] : [0, 1];
  const points: number[] = [];
  const quad = (x0: number, r0: number, x1: number, r1: number) => {
    const at = (x: number, r: number, across: number) => [x, (r + PROUD) * y + across * z, (r + PROUD) * z - across * y];
    const [a, b, c, d] = [at(x0, r0, -half), at(x1, r1, -half), at(x1, r1, half), at(x0, r0, half)];
    points.push(...a, ...b, ...c, ...a, ...c, ...d);
  };
  let before: number | null = null;
  for (let i = 0; i < bar.columns; i++) {
    const x0 = Math.max(view.mark.from[0], bar.start + i * bar.cell);
    const x1 = Math.min(view.mark.to[0], bar.start + (i + 1) * bar.cell);
    if (!(x1 > x0) || !(bar.radii[i] > LEAST_UNDER_LINE)) {
      before = null;
      continue;
    }
    if (before !== null && before !== left[i]) quad(x0, before, x0, left[i]);
    quad(x0, left[i], x1, right[i]);
    before = right[i];
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(points), 3));
  material.side = THREE.DoubleSide;
  onStock.add(new THREE.Mesh(geometry, material));
}
