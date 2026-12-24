// The Scale mode in the 3D view: the frame of the selection on the stock's top, the drawn shapes selected as lines there, the round
// handles, the reference point's dot, and while a handle is dragged, the frame it had at the start and the label. The sums are in
// `model/scaleSums.ts`; this draws them, with what `modes/scene.ts` gives every mode.

import * as THREE from "three";
import { grownAbout, handlesOf, placeScaleHandles, spotOf, stretchedBox, type Box, type HandleId, type Place, type ToView } from "../../model/scaleSums";
import type { Spot } from "../../model/turnAngles";
import type { V3 } from "../../model/turnRings";
import { dragHandle } from "../../state/scaleDrags";
import { previewNow, scaleState, subscribeScale } from "../../state/scaleMode";
import { blockersOf, watchRoom } from "../modes/room";
import { AXIS_COLOURS, handlePointer, sceneKit, type ModeScene, type SceneParts } from "../modes/scene";
import { NAMES } from "./Handles2D";
import type { Scale } from "./useScale";

type HandleSpot = { id: HandleId; at: V3; place: Place };

/** The radius of a handle's disc and of the dot on the screen, px, and as the kit draws them for a size of 1, mm. */
const DISC = 12;
const DOT = 4.5;
const DISC_MADE = 0.09;
const DOT_MADE = 0.03;

/** `scaling` is the mode as the page has it now. */
export function scaleScene({ el, canvas, camera, controls, world, poser, tip, page, render }: SceneParts, scaling: () => Scale): ModeScene {
  const kit = sceneKit({ el, canvas, camera });
  const { colour, local, sight, eyeFrom, clear, paint, add } = kit;
  const group = new THREE.Group();
  world.add(group);
  const label = kit.label();
  let spots: HandleSpot[] = [];
  let hot: HandleId | null = null;

  /** How many millimetres one pixel of the screen shows at `at`. */
  const perPixel = (at: V3) => (2 * camera.position.distanceTo(new THREE.Vector3(...at)) * Math.tan((camera.fov * Math.PI) / 360)) / Math.max(1, canvas.clientHeight);

  const outline = (box: Box, z: number, ink: THREE.Color, dashed: boolean) => {
    const corners = [[0, 0], [1, 0], [1, 1], [0, 1], [0, 0]].map(([u, v]) => new THREE.Vector3(box.x + u * box.width, box.y + v * box.height, z));
    const material = dashed
      ? new THREE.LineDashedMaterial({ color: ink, depthTest: false, dashSize: 2 * perPixel([box.x, box.y, z]) * 2, gapSize: 2 * perPixel([box.x, box.y, z]) * 2 })
      : new THREE.LineBasicMaterial({ color: ink, depthTest: false });
    const line = new THREE.Line(new THREE.BufferGeometry().setFromPoints(corners), material);
    if (dashed) line.computeLineDistances();
    line.renderOrder = 3;
    line.raycast = () => undefined;
    group.add(line);
  };

  let posed = false;
  /** The part being scaled as large as it will be, until the scene is made anew of it; put back where it came to nothing. */
  const pose = () => {
    const { preview, ended } = scaleState();
    if (preview?.part) {
      const { id, pivot, lift } = preview.part;
      // Written at its new size already: the mesh is left as it is.
      if (!previewNow(page().design.models)) return;
      posed = true;
      poser.pose([id], (from) => ({ at: grownAbout(from.at, pivot, preview.fx, lift), size: from.size.map((v) => v * preview.fx) as V3 }));
      return;
    }
    if (!posed) return;
    posed = false;
    poser.end(ended);
  };

  const draw = () => {
    pose();
    clear(group);
    spots = [];
    label.hide();
    const { design, stock } = page();
    const { on, now } = scaling();
    // Only where it is of what is selected.
    const live = previewNow(design.models);
    const preview = live?.part && live.part.id !== now.part?.part?.id ? null : live;
    if (!on || !now.box) return render();
    const top = stock[2] + 0.05;
    const box = preview ? stretchedBox(preview.box, preview.anchor, preview.fx, preview.fy) : now.box;
    const [ax, ay] = now.anchor;
    const pivot: V3 = [box.x + ax * box.width, box.y + ay * box.height, top];
    if (now.shapes.length > 0)
      kit.shapeLines(group, design, now.shapes, stock[2], (p) => (preview ? [pivot[0] + (p[0] - pivot[0]) * preview.fx, pivot[1] + (p[1] - pivot[1]) * preview.fy, p[2]] : p));
    if (preview) outline(preview.box, top, colour("--muted", "#5a6470"), true);
    outline(box, top, colour("--select", "#2447b8"), false);
    if (now.parts.length > 0 && !now.part) return render();

    camera.updateMatrixWorld();
    const forward = camera.getWorldDirection(new THREE.Vector3());
    const toView: ToView = (x, y) => (new THREE.Vector3(x, y, top).sub(camera.position).dot(forward) > 0 ? kit.project([x, y, top]) : [NaN, NaN]);
    const handles = preview ? (preview.handle ? [preview.handle] : []) : handlesOf([box.width, box.height], now.linked);
    const view = canvas.getBoundingClientRect();
    const places: Partial<Record<HandleId, Place>> = preview
      ? preview.handle && preview.place
        ? { [preview.handle]: preview.place }
        : {}
      : placeScaleHandles({
          handles,
          box,
          anchor: now.anchor,
          toView,
          unit: 1,
          inside: [0, 0, canvas.clientWidth, canvas.clientHeight],
          blocked: blockersOf(el.closest(".canvas-wrap")).map(([x0, y0, x1, y1]) => [x0 - view.left, y0 - view.top, x1 - view.left, y1 - view.top]),
          reach: kit.reach,
        });
    const eye = eyeFrom(pivot);
    handles.forEach((id, i) => {
      const place = places[id]!;
      const [x, y] = spotOf(box, place, toView, 1);
      if (!Number.isFinite(x) || !Number.isFinite(y)) return;
      // Back from the screen to the depth of the point of the frame it is by, so that it is drawn exactly there.
      const by = new THREE.Vector3(box.x + place.u * box.width, box.y + place.v * box.height, top).project(camera);
      const at = new THREE.Vector3((x / canvas.clientWidth) * 2 - 1, 1 - (y / canvas.clientHeight) * 2, by.z).unproject(camera).toArray() as V3;
      const ink = id === "both" ? colour("--text", "#1a1f25") : colour(...AXIS_COLOURS[id]);
      const me = !!preview || hot === id;
      const free = id === "both" && !now.linked;
      const way: V3 = id === "y" ? [0, 1, 0] : id === "x" || free ? [1, 0, 0] : [place.out[0] * box.width, place.out[1] * box.height, 0];
      const along = new THREE.Vector3(...way).normalize().toArray() as V3;
      const size = (perPixel(at) * DISC) / DISC_MADE;
      const order = 10 + i * 4;
      const dim = hot && !me && !preview ? 0.5 : 1;
      kit.roundHandle(group, { at, along, ink, me, dim, eye, pivot, size, order });
      if (free) {
        const arrow = group.children[group.children.length - 1] as THREE.Mesh;
        const other = add(group, arrow.geometry.clone().rotateZ(Math.PI / 2), paint(me ? colour("--surface-2", "#f4f6f8") : ink, dim, eye, pivot, 1), order + 3);
        other.position.copy(arrow.position);
        other.quaternion.copy(arrow.quaternion);
        other.scale.copy(arrow.scale);
      }
      spots.push({ id, at, place });
      if (preview) label.show(at, preview.label);
    });
    kit.dot(group, pivot, eye, (perPixel(pivot) * DOT) / DOT_MADE);
    render();
  };

  const say = (e: PointerEvent, text: string | null) => {
    const words = tip();
    if (!words) return;
    words.hidden = text === null;
    if (text === null) return;
    words.textContent = text;
    const rect = el.getBoundingClientRect();
    words.style.left = `${e.clientX - rect.left + 14}px`;
    words.style.top = `${e.clientY - rect.top + 14}px`;
  };

  let warmed = false;
  const hover = (e: PointerEvent): boolean => {
    if (pointer.held()) return true;
    if (!scaling().on) return false;
    const found = kit.under(spots, local(e))?.id ?? null;
    if (found !== hot) {
      hot = found;
      draw();
    }
    if (found) {
      canvas.style.cursor = "grab";
      say(e, NAMES[found](scaling().now.linked));
      warmed = true;
      return true;
    }
    if (warmed) say(e, null);
    warmed = false;
    return false;
  };

  const pointer = handlePointer<HandleSpot>({
    canvas,
    controls,
    mode: "scale",
    tip,
    local,
    over: (p: Spot) => kit.under(spots, p),
    take(spot, at, ended) {
      const { now, host } = scaling().settled();
      return dragHandle(host, now, { handle: spot.id, place: spot.place, pointer: at, sight, top: page().stock[2], slop: 3, ended });
    },
    began: () => draw(),
    ended: () => void (hot = null),
  });
  const onLeave = () => {
    if (pointer.held() || !hot) return;
    hot = null;
    draw();
  };
  const onCamera = () => {
    if (scaling().on) draw();
  };

  canvas.addEventListener("pointerleave", onLeave);
  controls.addEventListener("change", onCamera);
  const unsubscribe = subscribeScale(draw);
  const unwatch = watchRoom(el.closest(".canvas-wrap"), () => scaling().on && !pointer.held() && draw());

  return {
    draw,
    hover,
    picking: () => false,
    dispose() {
      pointer.dispose();
      unwatch();
      unsubscribe();
      controls.removeEventListener("change", onCamera);
      canvas.removeEventListener("pointerleave", onLeave);
      clear(group);
      world.remove(group);
      label.remove();
    },
  };
}
