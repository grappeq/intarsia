// The names over the chucks, the tailstock and the tool in the 3D view of a bar on the 4th axis: laid over the canvas as the dimensions'
// labels are, and shown whether the dimensions are or not.

import * as THREE from "three";
import type { AxisView } from "../model/axisView";

export function addAxisLabels(el: HTMLElement, labels: AxisView["labels"]): { place(camera: THREE.Camera): void; remove(): void } {
  const layer = document.createElement("div");
  layer.className = "dim-labels axis-labels";
  el.appendChild(layer);
  const tags = labels.map(({ at, text }) => {
    const tag = document.createElement("span");
    tag.className = "dim-label quiet";
    tag.textContent = text;
    layer.appendChild(tag);
    return { tag, at: new THREE.Vector3(...at) };
  });
  const seen = new THREE.Vector3();
  return {
    place(camera) {
      const { clientWidth: w, clientHeight: h } = el;
      for (const { tag, at } of tags) {
        seen.copy(at).project(camera);
        const inFront = seen.z > -1 && seen.z < 1;
        tag.style.display = inFront ? "" : "none";
        if (inFront) tag.style.transform = `translate(${((seen.x + 1) / 2) * w}px, ${((1 - seen.y) / 2) * h}px) translate(-50%, -50%)`;
      }
    },
    remove: () => layer.remove(),
  };
}
