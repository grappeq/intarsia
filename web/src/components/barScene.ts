// The meshes of how a bar on the 4th axis is held, for both 3D views (`Viewer3D`, `Parts3D`): what `axisScene` builds, and the one
// group a layer over the bar is hung in.

import * as THREE from "three";
import type { AxisView } from "../model/axisView";
import { AXIS_METAL, buildAxis, type AxisColours } from "./axisScene";

/** The name of the group of a layer over the bar, in `fixed`. */
export const BAR_LAYER = "bar-layer";

/** The colours of the holding as the page's tokens have them at `el`. */
export function holdingColours(el: Element): AxisColours {
  const style = getComputedStyle(el);
  const token = (name: string, plain: string) => style.getPropertyValue(name).trim() || plain;
  return { metal: token("--metal", AXIS_METAL.metal), metalDark: token("--metal-dark", AXIS_METAL.metalDark), line: token("--line-strong", AXIS_METAL.line), mark: token("--accent", AXIS_METAL.mark), stub: token("--stub", AXIS_METAL.stub) };
}

/**
 * `buildAxis`'s two groups, and `layer`: an empty group in `fixed`, its origin on the axis at the first jaws' tips (x 0), x along
 * the bar. What is drawn over the bar in both views goes in it.
 */
export function buildBarScene(view: AxisView, colours: AxisColours): { fixed: THREE.Group; onStock: THREE.Group; layer: THREE.Group } {
  const { fixed, onStock } = buildAxis(view, colours);
  const layer = new THREE.Group();
  layer.name = BAR_LAYER;
  fixed.add(layer);
  return { fixed, onStock, layer };
}
