// The Rotate mode in the 3D view: the thin rings round the reference point, whose far side fades, their round handles, the part
// turned live, the drawn shapes selected as lines on the stock's top, and the face to sit on. The sums are in `model/`; this draws
// them, with what `modes/scene.ts` gives every mode.

import * as THREE from "three";
import type { PlacedModel } from "../../core/types";
import { faceAt } from "../../model/pickFace";
import type { PartFace } from "../../model/reader";
import { placeHandles } from "../../model/handlePlaces";
import { about, degreesLabel, faceNormal, radiusOf, seenNormal, sitAngles } from "../../model/rotateSums";
import { handleAt, ringFrame, turnedBy, type RingFrame, type Spot } from "../../model/turnAngles";
import { pressTracker, type Axis, type Quat, type V3 } from "../../model/turnRings";
import { takeClick } from "../../state/editMode";
import { resetSlid, rotateState, setSitting, subscribeRotate } from "../../state/rotateMode";
import { dragRing, sitOn } from "../../state/rotateTurns";
import { blockersOf, watchRoom } from "../modes/room";
import { AXIS_COLOURS, handlePointer, sceneKit, type ModeScene, type SceneParts } from "../modes/scene";
import type { Rotate } from "./useRotate";
import "./rotate.css";

const AXES: Axis[] = ["x", "y", "z"];

type RingSpot = { axis: Axis; at: V3; frame: RingFrame; degrees: number; radius: number };

/** `rotating` is the mode as the page has it now: its rings, and what they turn. */
export function rotateScene({ el, canvas, camera, controls, world, meshes, poser, tip, page, render }: SceneParts, rotating: () => Rotate): ModeScene {
  const kit = sceneKit({ el, canvas, camera });
  const { colour, local, project, aim, sight, eyeFrom, clear, paint, add } = kit;
  const group = new THREE.Group();
  world.add(group);
  const lines = new THREE.Group();
  world.add(lines);
  const glow = new THREE.Mesh(new THREE.BufferGeometry(), new THREE.MeshBasicMaterial({ transparent: true, opacity: 0.75, side: THREE.DoubleSide, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 }));
  glow.visible = false;
  glow.raycast = () => undefined;
  world.add(glow);
  const label = kit.label();
  let posed = false;

  let spots: RingSpot[] = [];
  let hot: Axis | null = null;
  let ringR = 0;

  /** Turns the meshes as the preview says; puts them back where one came to nothing. */
  const pose = () => {
    const { preview, ended } = rotateState();
    if (preview) {
      posed = true;
      poser.pose(preview.part !== null ? [preview.part] : preview.parts, (from) => ({ turned: turnedBy(from.turned, preview.turn), at: about(preview.turn, preview.pivot, from.at) }));
      return;
    }
    if (!posed) return;
    posed = false;
    poser.end(ended);
  };

  /** The drawn shapes selected, so that their turn is seen in 3D. */
  const drawLines = () => {
    clear(lines);
    const { design, stock } = page();
    const { turned } = rotating();
    const { preview } = rotateState();
    if (!rotateState().on || !turned || turned.shapes.length === 0) return;
    kit.shapeLines(lines, design, turned.shapes, stock[2], (p) => (preview ? about(preview.turn, preview.pivot, p) : p));
  };

  const drawRings = () => {
    clear(group);
    spots = [];
    label.hide();
    const { design, stock } = page();
    const { on, sitting, preview, slid } = rotateState();
    const { turned, off } = rotating();
    if (!on || sitting || !turned || off || (preview && preview.axis === null)) return;
    const pivot = preview?.pivot ?? turned.pivot;
    ringR = Math.max(radiusOf(design, turned.shapes, turned.parts), Math.hypot(...stock) * 0.11);
    const eye = eyeFrom(pivot);
    const axes: Axis[] = preview ? [preview.axis!] : turned.part ? AXES : ["z"];
    const places = preview ? null : placesOf(axes, eye, pivot, slid);
    const drag = pointer.held();
    axes.forEach((axis, i) => {
      const ink = colour(...AXIS_COLOURS[axis]);
      const me = (preview?.axis ?? hot) === axis;
      const dim = hot && !me && !preview ? 0.45 : 1;
      const frame = drag && drag.axis === axis ? drag.frame : ringFrame(axis, eye);
      const radius = places ? places[axis].radius : (drag?.radius ?? ringR);
      const [b, c] = [new THREE.Vector3(...frame.b), new THREE.Vector3(...frame.c)];
      const normal = new THREE.Vector3(axis === "x" ? 1 : 0, axis === "y" ? 1 : 0, axis === "z" ? 1 : 0);
      const basis = new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().makeBasis(b, c, normal));
      const ring = add(group, new THREE.TorusGeometry(radius, ringR * (me ? 0.0075 : 0.0055), 10, 120), paint(ink, dim, eye, pivot, 0.35), 3);
      ring.quaternion.copy(basis);
      ring.position.set(...pivot);
      const from = preview ? preview.from : places![axis].degrees;
      if (preview && Math.abs(preview.degrees) > 0.05) {
        const wedge = add(group, new THREE.CircleGeometry(radius, 64, (from * Math.PI) / 180, (preview.degrees * Math.PI) / 180), paint(ink, 0.16, eye, pivot, 1), 2);
        wedge.quaternion.copy(basis);
        wedge.position.set(...pivot);
      }
      const { point, tangent } = handleAt(frame, from + (preview?.degrees ?? 0));
      const at: V3 = [pivot[0] + radius * point[0], pivot[1] + radius * point[1], pivot[2] + radius * point[2]];
      // The arrows point along the way the ring turns.
      kit.roundHandle(group, { at, along: tangent, ink, me, dim, eye, pivot, size: ringR * (me ? 1.4 : 1.25), order: 10 + i * 3 });
      spots.push({ axis, at, frame, degrees: from, radius });
      if (preview && preview.degrees !== 0) label.show(at, degreesLabel(preview.degrees));
    });
    kit.dot(group, pivot, eye, ringR * 0.9);
  };

  /** Where each handle lies: within the view and clear of what floats over it (`placeHandles`). */
  const placesOf = (axes: Axis[], eye: V3, pivot: V3, slid: Record<Axis, number>) => {
    const view = canvas.getBoundingClientRect();
    camera.updateMatrixWorld();
    const forward = camera.getWorldDirection(new THREE.Vector3());
    return placeHandles({
      axes,
      prefer: slid,
      radius: ringR,
      dot: project(pivot),
      spot: (axis, degrees, r) => {
        const { point } = handleAt(ringFrame(axis, eye), degrees);
        const at: V3 = [pivot[0] + r * point[0], pivot[1] + r * point[1], pivot[2] + r * point[2]];
        // Behind the camera is nowhere on the screen.
        return new THREE.Vector3(...at).sub(camera.position).dot(forward) > 0 ? project(at) : [NaN, NaN];
      },
      inside: [0, 0, canvas.clientWidth, canvas.clientHeight],
      blocked: blockersOf(el.closest(".canvas-wrap")).map(([x0, y0, x1, y1]) => [x0 - view.left, y0 - view.top, x1 - view.left, y1 - view.top]),
      reach: kit.reach,
    });
  };

  const draw = () => {
    pose();
    drawLines();
    if (!rotateState().sitting) glow.visible = false;
    drawRings();
    render();
  };

  /** The flat face of the part under the pointer, or why it is none; null off the part. */
  const flatUnder = (p: Spot): { face: PartFace; mesh: THREE.Mesh; model: PlacedModel; normal: V3 } | string | null => {
    const { facesOf } = page();
    const model = rotating().alone;
    const mesh = model && meshes.get(model.id);
    if (!model || !mesh) return null;
    const raycaster = aim(p);
    const hit = raycaster.intersectObject(mesh, false)[0];
    if (!hit || hit.faceIndex === undefined || hit.faceIndex === null || !hit.face) return null;
    const faces = facesOf(model.id);
    const position = mesh.geometry.getAttribute("position") as THREE.BufferAttribute;
    if (!faces?.faces || faces.file.length !== position.count * 3) return "The part's file tells no faces";
    const face = faces.faces[faceAt(faces.faces, hit.faceIndex)];
    if (!face) return null;
    if (face.kind !== "plane" || !face.normal) return "Curved face: pick a flat one";
    // The way the face looks, toward the eye that saw it: the triangle's winding is not trusted.
    const seen = seenNormal(hit.face.normal.toArray() as V3, mesh.getWorldQuaternion(new THREE.Quaternion()).toArray() as Quat, raycaster.ray.direction.toArray() as V3);
    return { face, mesh, model, normal: faceNormal(model, face.normal, seen) };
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

  const light = (found: ReturnType<typeof flatUnder>) => {
    glow.visible = !!found && typeof found !== "string";
    if (!found || typeof found === "string") return;
    const position = found.mesh.geometry.getAttribute("position") as THREE.BufferAttribute;
    const points = (position.array as Float32Array).slice(found.face.first * 9, (found.face.first + found.face.count) * 9);
    glow.geometry.dispose();
    glow.geometry = new THREE.BufferGeometry();
    glow.geometry.setAttribute("position", new THREE.BufferAttribute(points, 3));
    glow.position.copy(found.mesh.position);
    glow.quaternion.copy(found.mesh.quaternion);
    (glow.material as THREE.MeshBasicMaterial).color.copy(colour("--focus", "#e08a00"));
  };

  let warmed = false;
  const hover = (e: PointerEvent): boolean => {
    if (pointer.held()) return true;
    const { on, sitting, preview } = rotateState();
    if (!on || preview) return false;
    const p = local(e);
    if (sitting) {
      const found = flatUnder(p);
      light(found);
      say(e, typeof found === "string" ? found : null);
      canvas.style.cursor = found === null ? "" : typeof found === "string" ? "not-allowed" : "pointer";
      render();
      return true;
    }
    const over = kit.under(spots, p)?.axis ?? null;
    if (over !== hot) {
      hot = over;
      draw();
    }
    if (over) {
      canvas.style.cursor = "grab";
      say(e, `Turn about ${over.toUpperCase()}`);
      warmed = true;
      return true;
    }
    if (warmed) say(e, null);
    warmed = false;
    return false;
  };

  const press = pressTracker();
  const pointer = handlePointer<RingSpot>({
    canvas,
    controls,
    mode: "rotate",
    tip,
    local,
    over: (p) => kit.under(spots, p),
    take(spot, at, ended) {
      const now = rotating();
      const host = now.turnHost();
      if (!host || !now.turned) return null;
      const pivot = now.turned.pivot;
      return dragRing(host, now.turned, { axis: spot.axis, frame: spot.frame, radius: spot.radius, from: spot.degrees, toEye: eyeFrom(pivot), pointer: at, sight, ended });
    },
    began: () => draw(),
    ended: () => void (hot = null),
    press(e) {
      if (!rotateState().sitting) return false;
      press.down(e.pointerId, e.clientX, e.clientY, e.button);
      return true;
    },
    release(e) {
      if (!rotateState().sitting) return;
      const ended = press.up(e.pointerId, e.clientX, e.clientY);
      if (!ended || ended.moved) return;
      // The click is the pick's, also once the pick is over: it selects nothing.
      takeClick(e);
      const found = flatUnder(local(e));
      if (found === null || typeof found === "string") return say(e, found);
      const rotate = rotating();
      const host = rotate.turnHost();
      if (!host || !rotate.turned) return;
      say(e, null);
      setSitting(false);
      sitOn(host, rotate.turned, sitAngles(rotate.turned.exact, found.normal));
    },
    cancel: (e) => press.cancel(e.pointerId),
  });
  const onLeave = () => {
    if (pointer.held()) return;
    glow.visible = false;
    if (hot) hot = null;
    if (rotateState().on) draw();
  };
  // Looked at from another way by the user, the handles lie where they first did. The camera that is set up with the view, as
  // after a turn, is no such look: the direction is read from where the user takes hold.
  let facing: THREE.Quaternion | null = null;
  const onLook = () => {
    facing ??= camera.quaternion.clone();
  };
  const onCamera = () => {
    if (!pointer.held() && facing && facing.angleTo(camera.quaternion) > 1e-3) {
      facing = null;
      resetSlid();
    }
    if (rotateState().on) draw();
  };

  canvas.addEventListener("pointerleave", onLeave);
  controls.addEventListener("change", onCamera);
  controls.addEventListener("start", onLook);
  const unsubscribe = subscribeRotate(draw);
  const unwatch = watchRoom(el.closest(".canvas-wrap"), () => rotateState().on && !pointer.held() && draw());

  return {
    draw,
    hover,
    picking: () => rotateState().sitting,
    dispose() {
      pointer.dispose();
      unwatch();
      unsubscribe();
      controls.removeEventListener("change", onCamera);
      controls.removeEventListener("start", onLook);
      canvas.removeEventListener("pointerleave", onLeave);
      clear(group);
      clear(lines);
      glow.geometry.dispose();
      (glow.material as THREE.Material).dispose();
      world.remove(group, lines, glow);
      label.remove();
    },
  };
}
