// The meshes of a turned bar drawn round (model/roundBar.ts), in the colours of the difference from the part where asked. Free of the
// window: the colours are handed in.

import * as THREE from "three";
import type { AxisView } from "../model/axisView";
import { roundMesh, type Paint, type RoundBar } from "../model/roundBar";
import { againstColour, againstColours } from "./against";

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
