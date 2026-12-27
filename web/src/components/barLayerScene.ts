// The meshes of the clearances of a bar (`model/barLayer.ts`), put in the group `buildBarScene` keeps for a layer: x 0 at the
// first jaws' tips, y and z about the axis. It stands with the chucks, so it does not turn with the material and is not hidden with
// the stock. Free of the window.

import * as THREE from "three";
import { CLEAR_COLOURS, type BarLayer, type Section } from "../model/barLayer";

/** How wide a pair of stripes of the hatch is, mm. */
const STRIPES = 6;

/** Stripes of the two oranges, made here so that no canvas of the window is needed. */
function hatchTexture(): THREE.DataTexture {
  const size = 32;
  const data = new Uint8Array(size * size * 4);
  const tones = [CLEAR_COLOURS.never, CLEAR_COLOURS.neverLight].map((c) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16)));
  for (let v = 0; v < size; v++) for (let u = 0; u < size; u++) data.set([...tones[(u + v) % size < size / 2 ? 0 : 1], 255], (v * size + u) * 4);
  const texture = new THREE.DataTexture(data, size, size);
  texture.wrapS = texture.wrapT = THREE.RepeatWrapping;
  texture.magFilter = THREE.LinearFilter;
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.needsUpdate = true;
  return texture;
}

/** How far the hatch and the rings stand off the bar, and how thick the rings are, mm. */
function sizes(section: Section): { skin: number; off: number; tube: number; out: number } {
  const half = section.round ? section.radius : Math.max(section.deep, section.high) / 2;
  const skin = Math.max(0.35, half * 0.03);
  const tube = Math.max(0.45, half * 0.025);
  return { skin, off: skin + tube * 2, tube, out: half + skin + tube * 3 };
}

/** How far from the axis, up and down, the words stand clear of the bar, mm. */
export const labelHeight = (section: Section): number => (section.round ? section.radius : Math.hypot(section.deep, section.high) / 2) + 5;

/** A sleeve over the bar from x `from` to `to`, open at its ends, hatched. */
function sleeve(from: number, to: number, section: Section, skin: number): THREE.Mesh {
  const material = new THREE.MeshBasicMaterial({ map: hatchTexture(), side: THREE.DoubleSide });
  const length = to - from;
  if (section.round) {
    const radius = section.radius + skin;
    const geometry = new THREE.CylinderGeometry(radius, radius, length, 48, 1, true);
    const uv = geometry.getAttribute("uv") as THREE.BufferAttribute;
    const round = Math.max(4, Math.round((2 * Math.PI * radius) / STRIPES));
    for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) * round, (uv.getY(i) * length) / STRIPES);
    geometry.rotateZ(Math.PI / 2);
    geometry.translate((from + to) / 2, 0, 0);
    return new THREE.Mesh(geometry, material);
  }
  const geometry = new THREE.BoxGeometry(length, section.deep + skin * 2, section.high + skin * 2);
  geometry.translate((from + to) / 2, 0, 0);
  const at = geometry.getAttribute("position") as THREE.BufferAttribute;
  const uv = geometry.getAttribute("uv") as THREE.BufferAttribute;
  for (let i = 0; i < uv.count; i++) uv.setXY(i, at.getX(i) / STRIPES, (at.getY(i) + at.getZ(i)) / STRIPES);
  geometry.rotateX(section.tilt);
  const none = new THREE.MeshBasicMaterial({ visible: false });
  // A box's faces come two to an axis, x first: the ends stay open.
  return new THREE.Mesh(geometry, [none, none, material, material, material, material]);
}

/** A rod from one point to another. */
function rod(a: THREE.Vector3, b: THREE.Vector3, radius: number, material: THREE.Material): THREE.Mesh {
  const along = b.clone().sub(a);
  const geometry = new THREE.CylinderGeometry(radius, radius, along.length(), 8);
  geometry.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 1, 0), along.normalize()));
  const middle = a.clone().add(b).multiplyScalar(0.5);
  geometry.translate(middle.x, middle.y, middle.z);
  return new THREE.Mesh(geometry, material);
}

/** The corners of a rectangular section `off` mm outside the bar, at x. */
function corners(x: number, section: Extract<Section, { round: false }>, off: number): THREE.Vector3[] {
  const [y, z] = [section.deep / 2 + off, section.high / 2 + off];
  return [[-y, -z], [y, -z], [y, z], [-y, z]].map(([a, b]) => new THREE.Vector3(x, a, b).applyAxisAngle(new THREE.Vector3(1, 0, 0), section.tilt));
}

function ring(x: number, section: Section, colour: string): THREE.Object3D {
  const { off, tube } = sizes(section);
  const material = new THREE.MeshBasicMaterial({ color: colour });
  if (section.round) {
    const geometry = new THREE.TorusGeometry(section.radius + off, tube, 10, 64);
    geometry.rotateY(Math.PI / 2);
    geometry.translate(x, 0, 0);
    return new THREE.Mesh(geometry, material);
  }
  const at = corners(x, section, off);
  const group = new THREE.Group();
  for (let i = 0; i < 4; i++) group.add(rod(at[i], at[(i + 1) % 4], tube, material));
  return group;
}

function linesAlong(from: number, to: number, section: Section): THREE.Mesh[] {
  const { off, tube } = sizes(section);
  const material = new THREE.MeshBasicMaterial({ color: CLEAR_COLOURS.fit });
  const ends = [from, to].map((x) =>
    section.round
      ? [0, 1, 2, 3].map((q) => new THREE.Vector3(x, 0, section.radius + off).applyAxisAngle(new THREE.Vector3(1, 0, 0), Math.PI / 4 + (q * Math.PI) / 2))
      : corners(x, section, off),
  );
  return ends[0].map((a, i) => rod(a, ends[1][i], tube / 2, material));
}

/** Where a rectangular section, tilted, is `below` mm under its highest point: from which y to which, and at which z. */
function levelUnderTop(section: Extract<Section, { round: false }>, below: number): { y0: number; y1: number; z: number } | null {
  const at = corners(0, section, 0);
  const z = Math.max(...at.map((p) => p.z)) - below;
  const ys: number[] = [];
  for (let i = 0; i < 4; i++) {
    const [a, b] = [at[i], at[(i + 1) % 4]];
    if (Math.abs(b.z - a.z) > 1e-9 && (a.z - z) * (b.z - z) <= 0) ys.push(a.y + ((z - a.z) / (b.z - a.z)) * (b.y - a.y));
  }
  return ys.length < 2 ? null : { y0: Math.min(...ys), y1: Math.max(...ys), z };
}

/** What the bit does not reach: the core of a round bar, a level under the top of a rectangular one. Seen where the bar is see-through. */
function deepMesh(deep: BarLayer["deep"][number], section: Section): THREE.Mesh | null {
  const map = hatchTexture();
  const material = new THREE.MeshBasicMaterial({ map, transparent: true, opacity: 0.55, depthWrite: false, side: section.round ? THREE.FrontSide : THREE.DoubleSide });
  const length = deep.to - deep.from;
  let geometry: THREE.BufferGeometry;
  if (section.round) {
    const radius = section.radius - deep.cuts;
    if (!(radius > 0.05)) return null;
    geometry = new THREE.CylinderGeometry(radius, radius, length, 32);
    geometry.rotateZ(Math.PI / 2);
    geometry.translate((deep.from + deep.to) / 2, 0, 0);
    map.repeat.set(Math.max(4, Math.round((2 * Math.PI * radius) / STRIPES)), length / STRIPES);
  } else {
    const level = levelUnderTop(section, deep.cuts);
    if (!level) return null;
    geometry = new THREE.PlaneGeometry(length, level.y1 - level.y0);
    geometry.translate((deep.from + deep.to) / 2, (level.y0 + level.y1) / 2, level.z);
    map.repeat.set(length / STRIPES, (level.y1 - level.y0) / STRIPES);
  }
  const mesh = new THREE.Mesh(geometry, material);
  // Before the see-through stock that lies over it.
  mesh.renderOrder = 0.5;
  return mesh;
}

/** The layer's meshes, each named by what it shows. */
export function buildBarLayer(layer: BarLayer, section: Section): THREE.Group {
  const group = new THREE.Group();
  const { skin } = sizes(section);
  const put = (object: THREE.Object3D, name: string) => {
    object.name = name;
    group.add(object);
  };
  for (const stretch of layer.never) put(sleeve(stretch.from, stretch.to, section, skin), "never");
  for (const one of layer.rings) put(ring(one.x, section, one.kind === "fit" ? CLEAR_COLOURS.fit : CLEAR_COLOURS.never), `ring-${one.kind}`);
  if (layer.lines) for (const line of linesAlong(layer.lines.from, layer.lines.to, section)) put(line, "line");
  for (const one of layer.deep) {
    const deep = deepMesh(one, section);
    if (deep) put(deep, "deep");
  }
  return group;
}

/**
 * Makes the materials of an opaque `stock` see-through while something inside it is to be seen (`on`), and as they were after. Only
 * what is under `stock` as this is called is touched.
 */
export function seeThrough(stock: THREE.Object3D): (on: boolean) => void {
  const materials: THREE.Material[] = [];
  stock.traverse((object) => materials.push(...[(object as THREE.Mesh).material].flat().filter(Boolean)));
  const before = materials.map(({ transparent, opacity, depthWrite }) => ({ transparent, opacity, depthWrite }));
  return (on) =>
    materials.forEach((material, i) => {
      Object.assign(material, on ? { transparent: true, opacity: 0.5, depthWrite: false } : before[i]);
      material.needsUpdate = true;
    });
}

/** Takes the layer out of `from` and gives back what it holds. */
export function clearBarLayer(from: THREE.Object3D): void {
  for (const child of [...from.children]) {
    child.traverse((object) => {
      const item = object as THREE.Mesh;
      item.geometry?.dispose();
      for (const material of [item.material].flat()) {
        (material as THREE.MeshBasicMaterial | undefined)?.map?.dispose();
        material?.dispose();
      }
    });
    from.remove(child);
  }
}
