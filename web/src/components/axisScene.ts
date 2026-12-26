// The meshes of what `axisView` says: the chuck, the tailstock or a second chuck, the marks on the bar, the dotted circle and the tool over it. Free of the
// window: the colours are handed in.

import * as THREE from "three";
import type { JawBlock } from "../model/axisJawBlocks";
import type { AxisView, Band, Span } from "../model/axisView";

/** The colours of the metal and of the lines, from the page's tokens (`axis3d.css`, app.css). */
export interface AxisColours {
  metal: string;
  metalDark: string;
  line: string;
  /** The mark of the face first up. */
  mark: string;
}

export const AXIS_METAL: AxisColours = { metal: "#b4b9c1", metalDark: "#8b929c", line: "#9aa4af", mark: "#2447b8" };

const SEGMENTS = 48;

/** A cylinder along x from `span.from` to `span.to`, about the axis of the group it is put in. */
function cylinder(span: Span, material: THREE.Material): THREE.Mesh {
  const geometry = new THREE.CylinderGeometry(span.radius, span.radius, span.to - span.from, SEGMENTS);
  geometry.rotateZ(Math.PI / 2);
  geometry.translate((span.from + span.to) / 2, 0, 0);
  return new THREE.Mesh(geometry, material);
}

/** The rim at each end of a cylinder, so that two of a colour are told apart and the edge reads against the background. */
function rims(span: Span, color: string): THREE.LineSegments[] {
  return [span.from, span.to].map((x) => {
    const points: number[] = [];
    for (let i = 0; i < SEGMENTS; i++) {
      for (const j of [i, i + 1]) {
        const a = (j / SEGMENTS) * Math.PI * 2;
        points.push(x, span.radius * Math.cos(a), span.radius * Math.sin(a));
      }
    }
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(points), 3));
    return new THREE.LineSegments(geometry, new THREE.LineBasicMaterial({ color }));
  });
}

/** A step of a jaw: a box from `inner` to `outer` above the axis, then turned about it by `angle`. */
function jawMesh(block: JawBlock, thick: number, angle: number, material: THREE.Material, edge: string): THREE.Mesh {
  const geometry = new THREE.BoxGeometry(block.to - block.from, thick, block.outer - block.inner);
  geometry.translate((block.from + block.to) / 2, 0, (block.inner + block.outer) / 2);
  geometry.rotateX(angle);
  const mesh = new THREE.Mesh(geometry, material);
  mesh.add(new THREE.LineSegments(new THREE.EdgesGeometry(geometry), new THREE.LineBasicMaterial({ color: edge })));
  return mesh;
}

/** The dark mark over a stretch of the bar in a chuck's jaws. */
function bandMesh(band: Band): THREE.Mesh {
  const material = new THREE.MeshBasicMaterial({ color: "#000000", transparent: true, opacity: 0.3, depthWrite: false });
  const from = band.from ?? 0;
  let mark: THREE.Mesh;
  if (band.round) mark = cylinder({ from, to: band.to, radius: band.radius }, material);
  else {
    const geometry = new THREE.BoxGeometry(band.to - from, band.deep, band.high);
    geometry.translate((from + band.to) / 2, 0, 0);
    if (band.tilt !== undefined) geometry.rotateX(band.tilt);
    mark = new THREE.Mesh(geometry, material);
  }
  mark.renderOrder = 1;
  return mark;
}

/**
 * The scene's parts of a bar on the axis, placed about the axis: `fixed` is what stands whatever is shown (the chucks, the tailstock,
 * the circle), `onStock` goes with the stock and is hidden with it (the marks over the stretches in the jaws and that of the face first
 * up).
 */
export function buildAxis(view: AxisView, colours: AxisColours): { fixed: THREE.Group; onStock: THREE.Group } {
  const fixed = new THREE.Group();
  const onStock = new THREE.Group();
  for (const group of [fixed, onStock]) group.position.set(0, view.y, view.z);

  const metal = () => new THREE.MeshStandardMaterial({ color: colours.metal, roughness: 0.55, metalness: 0.25 });
  // Over the bar the chuck is seen through, so that the bar in it and the mark on it show.
  const through = () => new THREE.MeshStandardMaterial({ color: colours.metal, roughness: 0.55, metalness: 0.25, transparent: true, opacity: 0.4, depthWrite: false });
  const body = (span: Span, material: THREE.Material) => fixed.add(cylinder(span, material), ...rims(span, colours.metalDark));
  for (const chuck of [view.chuck, view.secondChuck]) {
    if (!chuck) continue;
    body(chuck.body, metal());
    if (chuck.over) body(chuck.over, through());
  }
  if (view.tailstock) body(view.tailstock, metal());
  if (view.jaws) {
    const steel = () => new THREE.MeshStandardMaterial({ color: colours.metalDark, roughness: 0.55, metalness: 0.25 });
    for (const chuck of [view.jaws.first, view.jaws.second]) {
      if (!chuck) continue;
      // Four jaws alike, a quarter turn from one another, standing as the bar first lay.
      for (let quarter = 0; quarter < 4; quarter++) for (const block of chuck.blocks) fixed.add(jawMesh(block, view.jaws.thick, view.jaws.tilt + (quarter * Math.PI) / 2, steel(), colours.line));
    }
  }

  if (view.circle) {
    const points = Array.from({ length: SEGMENTS * 2 + 1 }, (_, i) => {
      const a = (i / (SEGMENTS * 2)) * Math.PI * 2;
      return new THREE.Vector3(view.circle!.x, view.circle!.radius * Math.cos(a), view.circle!.radius * Math.sin(a));
    });
    const circle = new THREE.Line(new THREE.BufferGeometry().setFromPoints(points), new THREE.LineDashedMaterial({ color: colours.line, dashSize: 2, gapSize: 2, depthTest: false, transparent: true }));
    circle.computeLineDistances();
    circle.renderOrder = 5;
    fixed.add(circle);
  }

  if (view.tool) {
    const { from, to, radius } = view.tool;
    const tool = new THREE.CylinderGeometry(radius, radius, to[2] - from[2], 16);
    tool.rotateX(Math.PI / 2);
    tool.translate(from[0], from[1] - view.y, (from[2] + to[2]) / 2 - view.z);
    fixed.add(new THREE.Mesh(tool, metal()));
  }

  {
    // A rod, since a line is a pixel wide whatever is asked of it; thicker on a longer bar, so that it reads from further off.
    const { from, to } = view.mark;
    const long = to[0] - from[0];
    const radius = Math.max(0.6, to[0] / 300);
    const rod = new THREE.CylinderGeometry(radius, radius, long, 8);
    rod.rotateZ(Math.PI / 2);
    rod.translate((from[0] + to[0]) / 2, from[1] - view.y, from[2] - view.z);
    const laid = new THREE.Mesh(rod, new THREE.MeshBasicMaterial({ color: colours.mark }));
    laid.name = "mark";
    onStock.add(laid);
  }

  for (const band of [view.band, view.farBand]) if (band) onStock.add(bandMesh(band));
  return { fixed, onStock };
}
