// What of the 3D view turns with the bar, and the mill that stands over it. Free of the window.

import * as THREE from "three";
import { MILL_LONG, type MillStands } from "../model/millStands";

/**
 * The group a bar is turned in, its origin on the axis, and `bar` in it, in which things are placed as in the scene while it is not turned.
 * With no axis the two are the scene's own frame.
 */
export function buildTurning(axis: { y: number; z: number } | null): { turning: THREE.Group; bar: THREE.Group } {
  const turning = new THREE.Group();
  const bar = new THREE.Group();
  turning.add(bar);
  if (axis) {
    turning.position.set(0, axis.y, axis.z);
    bar.position.set(0, -axis.y, -axis.z);
  }
  return { turning, bar };
}

const STEEL = 0xa5acb6;
/** The cutting part, told apart from the shank it widens to. */
const CUTTER = 0x4a5058;

/** A mill standing on its tip, its parts of radius 1 and length 1, to be sized and put by `standMill`: the cutting part, the ball at its tip, the shank. */
export function buildMill(): THREE.Group {
  const rod = () => {
    const geometry = new THREE.CylinderGeometry(1, 1, 1, 32);
    geometry.rotateX(Math.PI / 2);
    geometry.translate(0, 0, 0.5);
    return geometry;
  };
  const mill = new THREE.Group();
  for (const geometry of [rod(), new THREE.SphereGeometry(1, 24, 16), rod()]) {
    mill.add(new THREE.Mesh(geometry, new THREE.MeshStandardMaterial({ color: STEEL, roughness: 0.4, metalness: 0.4 })));
  }
  return mill;
}

export function standMill(mill: THREE.Group, stands: MillStands | null): void {
  mill.visible = stands !== null;
  if (!stands) return;
  mill.position.set(...stands.at);
  const [cutter, tip, shank] = mill.children as THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial>[];
  const ball = stands.ball ?? 0;
  const top = Math.min(stands.shank?.from ?? MILL_LONG, MILL_LONG);
  const size = (mesh: THREE.Mesh, radius: number, from: number, to: number) => {
    mesh.visible = radius > 0 && to > from;
    if (!mesh.visible) return;
    mesh.position.z = from;
    mesh.scale.set(radius, radius, to - from);
  };
  size(cutter, stands.radius, ball, top);
  size(shank, (stands.shank?.diameter ?? 0) / 2, top, MILL_LONG);
  tip.visible = ball > 0;
  if (tip.visible) {
    tip.position.z = ball;
    tip.scale.setScalar(ball);
  }
  for (const mesh of [cutter, tip]) mesh.material.color.set(shank.visible ? CUTTER : STEEL);
}
