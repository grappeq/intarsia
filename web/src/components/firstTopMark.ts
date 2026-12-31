// The mark of the first top of a bar on the 4th axis, the side that was up before any turn: a flat triangle laid on a surface, its
// tip along +x toward the stock. It lies on the first chuck while the chucks are shown; with them hidden, on the bar's grey end in
// those jaws, or, where how far the jaws take the bar in is not known, on the first few mm of the stock. Free of the window: the
// colours are handed in.

import * as THREE from "three";
import type { AxisView } from "../model/axisView";
import { rowEnds, type RoundBar } from "../model/roundBar";
import { chucksView } from "../state/chucksView";
import { firstTopView } from "../state/firstTopView";
import { deltaE } from "../util/colour";

export const FIRST_TOP = "first-top";
/** The one that lies on the material: on its grey end, or on the stock. */
export const ON_BAR = "first-top-bar";
export const ON_CHUCK = "first-top-chuck";

/** The mark stands this much proud of what it lies on, mm. */
const PROUD = 0.1;
/** The triangle's outline for a length of 1: how far along from its middle, and half its width there. The back corners are rounded. */
const OUTLINE: [number, number][] = (
  [[-3.2, 2.4], [-3, 2.8], [-2.7, 3], [-2.3, 2.85], [2.8, 0.4], [3.1, 0.12]] as const
).map(([x, half]) => [(x + 0.05) / 6.3, half / 6.3]);
const ACROSS = 12;
/** Of the grey end it lies on. */
const OF_GRIP = 0.45;
/** At most, of the bar's smaller side, or its diameter. */
const OF_BAR = 0.5;
/** Of the chuck's body, the shorter of its length and its radius. */
const OF_CHUCK = 0.4;
/** On the stock, where there is no grey end, mm. */
const ON_STOCK = 6;
/** Where no more than this stands from the axis, mm, a turned bar has nothing left for the mark to lie on. */
const LEAST_UNDER = 0.2;
const NEAR_BLACK = "#14181d";
const NEAR_WHITE = "#ffffff";

/** The stock the mark may lie on: its colour, and how it is turned where it is drawn round. */
export interface MarkStock {
  colour: string;
  turned?: RoundBar;
}

/** A point `across` the mark at `x`, about the axis; null where nothing is there to lie on. */
type Surface = (x: number, across: number) => [number, number, number] | null;

const flat = ({ out, side }: AxisView["mark"], distance: number): Surface => (x, across) => [
  x,
  (distance + PROUD) * out[0] + across * side[0],
  (distance + PROUD) * out[1] + across * side[1],
];

/** Bent about the axis: `radiusAt` says how far out the surface is at `x`, `angle` radians round from the mark's middle. */
const bent = ({ out, side }: AxisView["mark"], nominal: number, radiusAt: (x: number, angle: number) => number | null): Surface => (x, across) => {
  const angle = across / nominal;
  const found = radiusAt(x, angle);
  if (found === null) return null;
  const [c, s, r] = [Math.cos(angle), Math.sin(angle), found + PROUD];
  return [x, r * (c * out[0] + s * side[0]), r * (c * out[1] + s * side[1])];
};

/** How far out a turned bar stands, its rows counted from the first top. */
function turnedRadius(bar: RoundBar): (x: number, angle: number) => number | null {
  const rows = new Map<number, [Float32Array, Float32Array]>();
  const row = (k: number) => {
    let ends = rows.get(k);
    if (!ends) {
      ends = [new Float32Array(bar.columns), new Float32Array(bar.columns)];
      rowEnds(bar, k, ...ends);
      rows.set(k, ends);
    }
    return ends;
  };
  return (x, angle) => {
    const along = (x - bar.start) / bar.cell;
    const i = Math.min(bar.columns - 1, Math.floor(along));
    if (i < 0 || along > bar.columns) return null;
    const round = (angle / (Math.PI * 2)) * bar.rows;
    const k = Math.floor(round);
    const [a, b] = [k, k + 1].map((n) => {
      const [left, right] = row(((n % bar.rows) + bar.rows) % bar.rows);
      return left[i] + (right[i] - left[i]) * (along - i);
    });
    if (!(a > LEAST_UNDER && b > LEAST_UNDER)) return null;
    return a + (b - a) * (round - k);
  };
}

/** The triangle of length `long` with its middle at x `middle`, laid on `surface` in slices no longer than `step`. */
function triangle(surface: Surface, middle: number, long: number, step: number): THREE.BufferGeometry {
  const slices: [number, number][] = [];
  for (let i = 0; i + 1 < OUTLINE.length; i++) {
    const [[x0, h0], [x1, h1]] = [OUTLINE[i], OUTLINE[i + 1]];
    const parts = Math.max(1, Math.ceil(((x1 - x0) * long) / step));
    for (let p = i === 0 ? 0 : 1; p <= parts; p++) slices.push([x0 + ((x1 - x0) * p) / parts, h0 + ((h1 - h0) * p) / parts]);
  }
  const grid = slices.map(([u, half]) => Array.from({ length: ACROSS + 1 }, (_, k) => surface(middle + u * long, (-half + (2 * half * k) / ACROSS) * long)));
  const positions: number[] = [];
  for (let i = 0; i + 1 < grid.length; i++) {
    for (let k = 0; k < ACROSS; k++) {
      const [a, b, c, d] = [grid[i][k], grid[i + 1][k], grid[i + 1][k + 1], grid[i][k + 1]];
      if (a && b && c && d) positions.push(...a, ...b, ...c, ...a, ...c, ...d);
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(positions), 3));
  return geometry;
}

/** The faint one from above and from below: the undersides are dark, so that a dark mark is lost in them. */
const FAINT = { above: 0.28, below: 0.45 };

/** How the faint one is drawn for a camera at height `eye`, the bar's axis at `axis`: in `color`, or near-white from below. */
export const faintInk = (color: string, eye: number, axis: number): { color: string; opacity: number } =>
  eye < axis ? { color: NEAR_WHITE, opacity: FAINT.below } : { color, opacity: FAINT.above };

/** Drawn twice: faint through whatever hides it, and full where it is seen. */
function twice(name: string, geometry: THREE.BufferGeometry, color: string): THREE.Group {
  const group = new THREE.Group();
  group.name = name;
  for (const [depthTest, opacity, order] of [[false, FAINT.above, 8], [true, 0.85, 9]] as const) {
    const material = new THREE.MeshBasicMaterial({ color, transparent: true, opacity, depthTest, depthWrite: false, side: THREE.DoubleSide, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 });
    const mesh = new THREE.Mesh(geometry, material);
    mesh.renderOrder = order;
    if (!depthTest) {
      const [eye, axis] = [new THREE.Vector3(), new THREE.Vector3()];
      mesh.onBeforeRender = (_renderer, _scene, camera) => {
        const faint = faintInk(color, eye.setFromMatrixPosition(camera.matrixWorld).z, axis.setFromMatrixPosition(mesh.matrixWorld).z);
        material.color.set(faint.color);
        material.opacity = faint.opacity;
      };
    }
    group.add(mesh);
  }
  return group;
}

/** Near-black or near-white, whichever is further from `colour`. */
export const inkOn = (colour: string): string => (deltaE(NEAR_BLACK, colour) >= deltaE(NEAR_WHITE, colour) ? NEAR_BLACK : NEAR_WHITE);

/** The mark about the axis, for a group that stands on it: the one on the bar and the one on the chuck, of which one is shown. */
export function buildFirstTop(view: AxisView, ink: string, stock?: MarkStock): THREE.Group {
  const { mark, chuck, length } = view;
  const group = new THREE.Group();
  group.name = FIRST_TOP;

  const end = view.ends.find((e) => e.to === 0);
  const long = Math.min(end ? OF_GRIP * -end.from : Math.min(ON_STOCK, length), OF_BAR * mark.across);
  const middle = end ? end.from / 2 : long / 2;
  const turned = end ? undefined : stock?.turned;
  const surface = turned ? bent(mark, mark.face, turnedRadius(turned)) : mark.round ? bent(mark, mark.face, () => mark.face) : flat(mark, mark.face);
  // A turned surface is followed cell by cell.
  group.add(twice(ON_BAR, triangle(surface, middle, long, turned ? Math.min(turned.cell, long / 8) : long / 8), end || !stock ? ink : inkOn(stock.colour)));

  const { body } = chuck;
  const onChuck = OF_CHUCK * Math.min(body.to - body.from, body.radius);
  // Clear of the name "chuck", which from below stands over the front of a body drawn behind its jaws, and over the middle of one without.
  const chuckMiddle = view.jaws ? (body.from + body.to) / 2 : body.to - onChuck * 0.75;
  const chuckSurface = bent(mark, body.radius, () => body.radius);
  group.add(twice(ON_CHUCK, triangle(chuckSurface, chuckMiddle, onChuck, onChuck / 8), ink));
  return group;
}

/**
 * Shows the mark of `onStock` while "Show first top" is on, on the chuck or on the bar as "Show chucks" stands: now, and at each
 * change of either switch, when `draw` draws again. What is returned stops following.
 */
export function followFirstTop(
  onStock: THREE.Object3D,
  draw: () => void,
  chucks: Pick<typeof chucksView, "get" | "hear"> = chucksView,
  top: Pick<typeof firstTopView, "get" | "hear"> = firstTopView,
): () => void {
  const apply = () => {
    const [onBar, onChuck] = [onStock.getObjectByName(ON_BAR), onStock.getObjectByName(ON_CHUCK)];
    if (onBar) onBar.visible = top.get() && !chucks.get();
    if (onChuck) onChuck.visible = top.get() && chucks.get();
  };
  apply();
  const changed = () => {
    apply();
    draw();
  };
  const stops = [chucks.hear(changed), top.hear(changed)];
  return () => stops.forEach((stop) => stop());
}
