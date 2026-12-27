// The edges of the stock in the drawing's 3D view. Free of the window: the colour is handed in.

import * as THREE from "three";

/** How many straight pieces each end of a round bar is drawn with. */
const AROUND = 96;

/**
 * The edges of `block`, or, of a round bar, its two end circles and four lines along it, about the middle of the block. `dashed`: a
 * bar whose length nobody has said.
 */
export function barOutline(block: THREE.BoxGeometry, round: { length: number; diameter: number } | null, color: string, dashed: boolean): THREE.LineSegments {
  let geometry: THREE.BufferGeometry;
  if (round) {
    block.computeBoundingBox();
    const middle = block.boundingBox!.getCenter(new THREE.Vector3());
    const at = (x: number, turn: number): THREE.Vector3 => new THREE.Vector3(x, middle.y + (round.diameter / 2) * Math.sin(turn * Math.PI * 2), middle.z + (round.diameter / 2) * Math.cos(turn * Math.PI * 2));
    const points: THREE.Vector3[] = [];
    for (const x of [0, round.length]) for (let i = 0; i < AROUND; i++) points.push(at(x, i / AROUND), at(x, (i + 1) / AROUND));
    for (let quarter = 0; quarter < 4; quarter++) points.push(at(0, quarter / 4), at(round.length, quarter / 4));
    geometry = new THREE.BufferGeometry().setFromPoints(points);
  } else {
    geometry = new THREE.EdgesGeometry(block);
  }
  const look = { color, transparent: true, opacity: 0.6 };
  const lines = new THREE.LineSegments(geometry, dashed ? new THREE.LineDashedMaterial({ ...look, dashSize: 3, gapSize: 2 }) : new THREE.LineBasicMaterial(look));
  if (dashed) lines.computeLineDistances();
  return lines;
}
