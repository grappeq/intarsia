// The dashed shape in the 3D view where a cuboid or a cylinder would be added: see-through, as high as it would
// lie. It takes no clicks, and the view's clicks pass through it.

import * as THREE from "three";
import type { Ghost } from "../../model/madeGhost";
import { sceneKit, type ModeScene, type SceneParts } from "../modes/scene";

/** The solid the ghost is, lying where it would go, Z up from the stock's bottom. */
export function ghostGeometry({ placed, round, lying }: Ghost): THREE.BufferGeometry {
  const [w, h, t] = placed.size;
  let geometry: THREE.BufferGeometry;
  if (!round) geometry = new THREE.BoxGeometry(w, h, t);
  // A cylinder of three.js has its axis along Y.
  else if (lying) geometry = new THREE.CylinderGeometry(h / 2, h / 2, w, 48).rotateZ(-Math.PI / 2);
  else geometry = new THREE.CylinderGeometry(w / 2, w / 2, t, 48).rotateX(Math.PI / 2);
  return geometry.translate(placed.at[0] + w / 2, placed.at[1] + h / 2, (placed.lift ?? 0) + t / 2);
}

export function madeScene({ el, canvas, camera, world, render }: SceneParts, made: () => { ghost: Ghost | null }): ModeScene {
  const { colour, clear } = sceneKit({ el, canvas, camera });
  const group = new THREE.Group();
  world.add(group);
  const none = () => undefined;

  const draw = () => {
    clear(group);
    const { ghost } = made();
    if (ghost) {
      const ink = colour("--select", "#2447b8");
      const solid = ghostGeometry(ghost);
      const body = new THREE.Mesh(solid, new THREE.MeshBasicMaterial({ color: ink, transparent: true, opacity: 0.16, depthWrite: false }));
      const size = Math.max(...ghost.placed.size);
      const edges = new THREE.LineSegments(new THREE.EdgesGeometry(solid, 20), new THREE.LineDashedMaterial({ color: ink, depthTest: false, dashSize: size / 30, gapSize: size / 50 }));
      edges.computeLineDistances();
      edges.renderOrder = 3;
      body.raycast = none;
      edges.raycast = none;
      group.add(body, edges);
    }
    render();
  };

  return {
    draw,
    hover: () => false,
    picking: () => false,
    dispose() {
      clear(group);
      world.remove(group);
    },
  };
}
