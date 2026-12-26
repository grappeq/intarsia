// The tool path of the 3D view: its lines, the marker of the tool, and what the view's ticks and slider say of it. No window here.

import * as THREE from "three";
import type { PocketPreview } from "../core/types";
import { PIECE, type ProblemPiece } from "../model/pathLine";
import type { Mark } from "./dimensions";
import { PROBLEM_COLOR, rapidColor, toolColor } from "./pathColours";

/** Moves above this height are drawn at it: the descent from the tool-change height would dwarf the model. */
export const CEILING = 15;

/** The tool path as drawn: one set of lines per tool, one for the rapids, and a marker for the tool. */
export interface PathView {
  group: THREE.Group;
  /** Each set of lines with the positions its pieces have in the file's order. */
  sets: { lines: THREE.LineSegments; order: number[]; rapid: boolean }[];
  marker: THREE.Mesh;
  /** The rapid moves through material, red, each whole whatever the slider says, with a point where it went deepest. */
  problems: THREE.Group;
  /** A ring round the place of the move in hand. */
  ring: THREE.Mesh;
}

/** What the ticks and the slider say: the path, its moves in the air, the stock, how far it is drawn, and the move in hand. */
export interface ViewShown {
  showPath: boolean;
  showRapids: boolean;
  hideStock: boolean;
  /** How many moves of the file are drawn, from the first. */
  moves: number;
  /** Where the move in hand went deepest, ringed. */
  place?: { x: number; y: number; bit: number };
  /** The mill of a step that turns the bar is drawn where it stands: the marker would stand in it. */
  mill?: boolean;
  /** The lines from the stock's edges to the moves drawn; none where they are not shown. */
  marks: Mark[];
}

/**
 * Puts what is chosen onto a view. A view made anew has its path hidden, its stock shown and no lines to the edges, so this is
 * done as it is made and again as anything of `shown` changes.
 */
export function dressView(view: PathView | null, stock: THREE.Object3D | null, edges: (marks: Mark[]) => void, path: ArrayLike<number>, shown: ViewShown): void {
  const { showPath, showRapids, hideStock, moves, place, mill, marks } = shown;
  if (view) {
    view.ring.visible = place !== undefined;
    if (place) view.ring.position.set(place.x, place.y, place.bit);
    view.group.visible = showPath;
    for (const set of view.sets) {
      set.lines.visible = !set.rapid || showRapids;
      // The pieces of this set that come before the last move shown.
      let n = 0;
      while (n < set.order.length && set.order[n] < moves) n++;
      set.lines.geometry.setDrawRange(0, n * 2);
    }
    // The tool stands where the last move shown ends.
    view.marker.visible = moves > 0 && moves < path.length / PIECE && !mill;
    if (view.marker.visible) {
      const i = (moves - 1) * PIECE;
      view.marker.position.set(path[i + 3], path[i + 4], Math.min(path[i + 5], CEILING));
    }
  }
  if (stock) stock.visible = !(showPath && hideStock);
  edges(marks);
}

/** Cutting moves, a set of lines per tool, and the moves in the air; with a marker for the tool. */
export function buildPath(preview: PocketPreview, reach: number, stock: string, hot: readonly ProblemPiece[]): PathView {
  const { path } = preview;
  const cuts = new Map<number, { points: number[]; order: number[] }>();
  const rapids = { points: [] as number[], order: [] as number[] };
  // A move through material is drawn by the problem lines below, in their own colour: no plain rapid line under it.
  const through = new Set(hot.map((h) => h.piece));
  for (let i = 0; i < path.length; i += PIECE) {
    if (through.has(i / PIECE)) continue;
    let set = rapids;
    if (path[i + 6] !== 1) {
      if (!cuts.has(path[i + 7])) cuts.set(path[i + 7], { points: [], order: [] });
      set = cuts.get(path[i + 7])!;
    }
    set.points.push(path[i], path[i + 1], Math.min(path[i + 2], CEILING), path[i + 3], path[i + 4], Math.min(path[i + 5], CEILING));
    set.order.push(i / PIECE);
  }
  const lines = (points: number[], color: string, opacity: number) => {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(points), 3));
    return new THREE.LineSegments(geometry, new THREE.LineBasicMaterial({ color, transparent: opacity < 1, opacity }));
  };
  const group = new THREE.Group();
  const sets: PathView["sets"] = [];
  // Maps keep the order of first use, which is the order the tools are loaded.
  [...cuts.values()].forEach((set, index) => {
    sets.push({ lines: lines(set.points, toolColor(index, stock), 1), order: set.order, rapid: false });
  });
  sets.push({ lines: lines(rapids.points, rapidColor(stock), 0.55), order: rapids.order, rapid: true });
  for (const set of sets) group.add(set.lines);

  // A cone standing on its point, where the tool's tip is.
  const tall = reach * 0.07;
  const cone = new THREE.ConeGeometry(tall * 0.22, tall, 24);
  cone.rotateX(-Math.PI / 2);
  cone.translate(0, 0, tall / 2);
  const marker = new THREE.Mesh(cone, new THREE.MeshStandardMaterial({ color: 0x2b2f33, roughness: 0.5, metalness: 0.3 }));
  marker.visible = false;
  group.add(marker);

  // The moves through material, whole, red, over what is drawn: through the stock too, where they lie in it.
  const problems = new THREE.Group();
  const [lineAt, places]: [number[], number[]] = [[], []];
  for (const { piece, problem } of hot) {
    const i = piece * PIECE;
    lineAt.push(path[i], path[i + 1], Math.min(path[i + 2], CEILING), path[i + 3], path[i + 4], Math.min(path[i + 5], CEILING));
    if (problem.at) places.push(problem.at.x, problem.at.y, problem.at.bit);
  }
  const over = (object: THREE.Line | THREE.Points) => {
    object.renderOrder = 6;
    return object;
  };
  const hotGeometry = new THREE.BufferGeometry();
  hotGeometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(lineAt), 3));
  problems.add(over(new THREE.LineSegments(hotGeometry, new THREE.LineBasicMaterial({ color: PROBLEM_COLOR, transparent: false, opacity: 1, depthTest: false }))));
  const placesGeometry = new THREE.BufferGeometry();
  placesGeometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(places), 3));
  problems.add(over(new THREE.Points(placesGeometry, new THREE.PointsMaterial({ color: PROBLEM_COLOR, size: 7, sizeAttenuation: false, depthTest: false }))));
  group.add(problems);
  // A ring in the plane of the board round the place of the move in hand.
  const ring = new THREE.Mesh(new THREE.RingGeometry(reach * 0.022, reach * 0.03, 40), new THREE.MeshBasicMaterial({ color: PROBLEM_COLOR, side: THREE.DoubleSide, depthTest: false }));
  ring.renderOrder = 6;
  ring.visible = false;
  group.add(ring);
  // Shown only as dressed (`dressView`).
  group.visible = false;
  return { group, sets, marker, problems, ring };
}
