// The Rotate mode in the 3D view: the thin rings round the reference point, whose far side fades, their round handles, the part
// turned live, the drawn shapes selected as lines on the stock's top, and the face to sit on. The sums are in `model/`; this draws
// them and takes the pointer.

import * as THREE from "three";
import type { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import type { Design, PlacedModel } from "../../core/types";
import { faceAt } from "../../model/pickFace";
import type { PartFace } from "../../model/reader";
import { placeHandles } from "../../model/handlePlaces";
import { about, degreesLabel, faceNormal, radiusOf, seenNormal, sitAngles } from "../../model/rotateSums";
import { handleAt, ringFrame, turnedBy, type RingFrame, type Spot } from "../../model/turnAngles";
import { pressTracker, type Axis, type Quat, type V3 } from "../../model/turnRings";
import { resetSlid, rotateState, setSitting, subscribeRotate, takeClick } from "../../state/rotateMode";
import { dragKey, dragRing, sitOn, type RingDrag } from "../../state/rotateTurns";
import { blockersOf, watchRoom } from "./room";
import type { Rotate } from "./useRotate";
import "./rotate.css";

/** What the scene reads of the page, as it is now. */
export interface RotateLive {
  rotate: Rotate;
  design: Design;
  /** The stock's thickness, mm, and its size for the least radius of a ring. */
  stock: [number, number, number];
  /** A part's faces and its file's triangles, when the file is read. */
  facesOf: (id: number) => { faces?: PartFace[]; file: Float32Array } | undefined;
}

export interface RotateSceneParts {
  el: HTMLElement;
  canvas: HTMLCanvasElement;
  camera: THREE.PerspectiveCamera;
  controls: OrbitControls;
  world: THREE.Group;
  meshes: ReadonlyMap<number, THREE.Mesh>;
  /** The line of words that follows the pointer. */
  tip: () => HTMLDivElement | null;
  live: () => RotateLive;
  render: () => void;
}

export interface RotateScene {
  /** Draws the rings and what is turned as they are now. */
  draw(): void;
  /** True where the pointer is on a handle or a face is being picked: the view does nothing of its own with the move. */
  hover(e: PointerEvent): boolean;
  /** True while a face is being picked: a click is not the view's. */
  picking(): boolean;
  dispose(): void;
}

const AXES: Axis[] = ["x", "y", "z"];
const COLOURS: Record<Axis, [string, string]> = { x: ["--axis-x", "#c0392b"], y: ["--axis-y", "#1d8a4c"], z: ["--axis-z", "#2f5fd0"] };
/** How near a handle's middle the pointer takes hold of it, px. */
const REACH = 24;

export function rotateScene({ el, canvas, camera, controls, world, meshes, tip, live, render }: RotateSceneParts): RotateScene {
  const group = new THREE.Group();
  world.add(group);
  const lines = new THREE.Group();
  world.add(lines);
  const glow = new THREE.Mesh(new THREE.BufferGeometry(), new THREE.MeshBasicMaterial({ transparent: true, opacity: 0.75, side: THREE.DoubleSide, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 }));
  glow.visible = false;
  glow.raycast = () => undefined;
  world.add(glow);
  const label = document.createElement("div");
  label.className = "rotate-label";
  label.hidden = true;
  label.setAttribute("aria-hidden", "true");
  el.appendChild(label);
  // Where each mesh lies as the drawing has it: moved on by a turn that is kept, until the scene is made anew.
  const rest = new Map([...meshes].map(([id, mesh]) => [id, { at: mesh.position.clone(), turned: mesh.quaternion.toArray() as Quat }]));
  let posed = false;
  const style = getComputedStyle(el);
  const colour = (name: string, fallback: string) => new THREE.Color(style.getPropertyValue(name).trim() || fallback);

  let spots: { axis: Axis; at: V3; frame: RingFrame; degrees: number; radius: number }[] = [];
  let hot: Axis | null = null;
  let drag: { ring: RingDrag; pointer: number; frame: RingFrame; axis: Axis; radius: number } | null = null;
  let ringR = 0;

  const local = (e: { clientX: number; clientY: number }): Spot => {
    const rect = canvas.getBoundingClientRect();
    return [e.clientX - rect.left, e.clientY - rect.top];
  };
  const project = (p: V3): Spot => {
    camera.updateMatrixWorld();
    const v = new THREE.Vector3(...p).project(camera);
    return [((v.x + 1) / 2) * canvas.clientWidth, ((1 - v.y) / 2) * canvas.clientHeight];
  };
  const raycaster = new THREE.Raycaster();
  const aim = ([x, y]: Spot) => {
    raycaster.setFromCamera(new THREE.Vector2((x / canvas.clientWidth) * 2 - 1, 1 - (y / canvas.clientHeight) * 2), camera);
    return raycaster;
  };
  const sight = {
    project,
    ray: (pointer: Spot) => {
      const { origin, direction } = aim(pointer).ray;
      return { origin: origin.toArray() as V3, direction: direction.toArray() as V3 };
    },
  };
  const eyeFrom = (pivot: V3): V3 => camera.position.clone().sub(new THREE.Vector3(...pivot)).normalize().toArray() as V3;

  const clear = (from: THREE.Group) => {
    for (const child of [...from.children]) {
      from.remove(child);
      const item = child as THREE.Mesh;
      item.geometry?.dispose();
      (item.material as THREE.Material | undefined)?.dispose();
    }
  };

  /** A colour that fades on the far side of the pivot, from the eye: `back` is how much of it is left there. */
  const paint = (c: THREE.Color, opacity: number, eye: V3, pivot: V3, back: number) =>
    new THREE.ShaderMaterial({
      transparent: true,
      depthTest: false,
      depthWrite: false,
      side: THREE.DoubleSide,
      uniforms: { c: { value: c }, o: { value: opacity }, b: { value: back }, v: { value: new THREE.Vector3(...eye) }, m: { value: new THREE.Vector3(...pivot) } },
      vertexShader: "varying vec3 p;uniform vec3 m;void main(){vec4 w=modelMatrix*vec4(position,1.);p=w.xyz-m;gl_Position=projectionMatrix*viewMatrix*w;}",
      fragmentShader: "uniform vec3 c,v;uniform float o,b;varying vec3 p;void main(){gl_FragColor=vec4(c,o*mix(b,1.,smoothstep(-.35,.35,dot(normalize(p),v))));\n#include <colorspace_fragment>\n}",
    });

  const add = (geometry: THREE.BufferGeometry, material: THREE.Material, order: number) => {
    const mesh = new THREE.Mesh(geometry, material);
    mesh.renderOrder = order;
    mesh.raycast = () => undefined;
    group.add(mesh);
    return mesh;
  };

  /** Turns the meshes and the shapes' lines as the preview says; puts them back where one came to nothing. */
  const pose = () => {
    const { preview, ended } = rotateState();
    if (preview) {
      posed = true;
      const ids = preview.part !== null ? [preview.part] : preview.parts;
      for (const id of ids) {
        const mesh = meshes.get(id);
        const from = rest.get(id);
        if (!mesh || !from) continue;
        mesh.quaternion.set(...turnedBy(from.turned, preview.turn));
        mesh.position.set(...about(preview.turn, preview.pivot, from.at.toArray() as V3));
      }
      return;
    }
    if (!posed) return;
    posed = false;
    for (const [id, mesh] of meshes) {
      const from = rest.get(id)!;
      if (ended === "back") {
        mesh.quaternion.set(...from.turned);
        mesh.position.copy(from.at);
      } else rest.set(id, { at: mesh.position.clone(), turned: mesh.quaternion.toArray() as Quat });
    }
  };

  /** The drawn shapes selected, as lines on the stock's top, so that their turn is seen in 3D. */
  const drawLines = () => {
    clear(lines);
    const { rotate, design, stock } = live();
    const { turned } = rotate;
    const { preview } = rotateState();
    if (!rotateState().on || !turned || turned.shapes.length === 0) return;
    const chosen = new Set(turned.shapes);
    const select = colour("--select", "#2447b8");
    for (const region of design.regions) {
      if (!chosen.has(region.id)) continue;
      for (const ring of [region.outer, ...region.holes]) {
        const points = ring.map(([x, y]) => {
          const p: V3 = [(design.mirror ? design.width - x : x) * design.scale, y * design.scale, stock[2] + 0.05];
          return new THREE.Vector3(...(preview ? about(preview.turn, preview.pivot, p) : p));
        });
        if (!region.open && points.length) points.push(points[0]);
        const line = new THREE.Line(new THREE.BufferGeometry().setFromPoints(points), new THREE.LineBasicMaterial({ color: select, depthTest: false }));
        line.renderOrder = 2;
        line.raycast = () => undefined;
        lines.add(line);
      }
    }
  };

  const drawRings = () => {
    clear(group);
    spots = [];
    label.hidden = true;
    const { rotate, design, stock } = live();
    const { on, sitting, preview, slid } = rotateState();
    const { turned, off } = rotate;
    if (!on || sitting || !turned || off || (preview && preview.axis === null)) return;
    const pivot = preview?.pivot ?? turned.pivot;
    ringR = Math.max(radiusOf(design, turned.shapes, turned.parts), Math.hypot(...stock) * 0.11);
    const eye = eyeFrom(pivot);
    const background = colour("--surface-2", "#f4f6f8");
    const axes: Axis[] = preview ? [preview.axis!] : turned.part ? AXES : ["z"];
    const places = preview ? null : placesOf(axes, eye, pivot, slid);
    axes.forEach((axis, i) => {
      const ink = colour(...COLOURS[axis]);
      const me = (preview?.axis ?? hot) === axis;
      const dim = hot && !me && !preview ? 0.45 : 1;
      const frame = drag && drag.axis === axis ? drag.frame : ringFrame(axis, eye);
      const radius = places ? places[axis].radius : (drag?.radius ?? ringR);
      const [b, c] = [new THREE.Vector3(...frame.b), new THREE.Vector3(...frame.c)];
      const normal = new THREE.Vector3(axis === "x" ? 1 : 0, axis === "y" ? 1 : 0, axis === "z" ? 1 : 0);
      const basis = new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().makeBasis(b, c, normal));
      const ring = add(new THREE.TorusGeometry(radius, ringR * (me ? 0.0075 : 0.0055), 10, 120), paint(ink, dim, eye, pivot, 0.35), 3);
      ring.quaternion.copy(basis);
      ring.position.set(...pivot);
      const from = preview ? preview.from : places![axis].degrees;
      if (preview && Math.abs(preview.degrees) > 0.05) {
        const wedge = add(new THREE.CircleGeometry(radius, 64, (from * Math.PI) / 180, (preview.degrees * Math.PI) / 180), paint(ink, 0.16, eye, pivot, 1), 2);
        wedge.quaternion.copy(basis);
        wedge.position.set(...pivot);
      }
      const { point, tangent } = handleAt(frame, from + (preview?.degrees ?? 0));
      const at: V3 = [pivot[0] + radius * point[0], pivot[1] + radius * point[1], pivot[2] + radius * point[2]];
      // The handle faces the eye, its arrows along the way the ring turns.
      const toEye = camera.position.clone().sub(new THREE.Vector3(...at)).normalize();
      const along = new THREE.Vector3(...tangent);
      const up = along.clone().addScaledVector(toEye, -along.dot(toEye));
      if (up.lengthSq() < 0.0025) up.set(0, 1, 0).addScaledVector(toEye, -toEye.y);
      up.normalize();
      const face = new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().makeBasis(up.clone().cross(toEye), up, toEye));
      // Two heads pointing each way along the tangent.
      const arrow = new THREE.ShapeGeometry(
        [1, -1].map((k) => new THREE.Shape([new THREE.Vector2(-0.036, 0.013 * k), new THREE.Vector2(0.036, 0.013 * k), new THREE.Vector2(0, 0.056 * k)])),
      );
      const parts: [THREE.BufferGeometry, THREE.Material][] = [
        [new THREE.CircleGeometry(0.09, 40), paint(me ? ink : background, 1, eye, pivot, 1)],
        [new THREE.RingGeometry(0.082, 0.093, 40), paint(ink, dim, eye, pivot, 1)],
        [arrow, paint(me ? background : ink, dim, eye, pivot, 1)],
      ];
      parts.forEach(([geometry, material], n) => {
        const handle = add(geometry, material, 10 + i * 3 + n);
        handle.position.set(...at);
        handle.quaternion.copy(face);
        handle.scale.setScalar(ringR * (me ? 1.4 : 1.25));
      });
      spots.push({ axis, at, frame, degrees: from, radius });
      if (preview && preview.degrees !== 0) {
        const [x, y] = project(at);
        label.hidden = false;
        label.textContent = degreesLabel(preview.degrees);
        label.style.transform = `translate(${Math.min(canvas.clientWidth - 70, x + 18).toFixed(1)}px, ${Math.max(4, y - 34).toFixed(1)}px)`;
      }
    });
    const dot = add(new THREE.CircleGeometry(0.03, 24), paint(colour("--text", "#1a1f25"), 1, eye, pivot, 1), 30);
    dot.position.set(...pivot);
    dot.quaternion.copy(camera.quaternion);
    dot.scale.setScalar(ringR * 0.9);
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
      reach: REACH,
    });
  };

  const draw = () => {
    pose();
    drawLines();
    if (!rotateState().sitting) glow.visible = false;
    drawRings();
    render();
  };

  const handleUnder = (p: Spot) => {
    let best: (typeof spots)[number] | null = null;
    let nearest = REACH;
    for (const spot of spots) {
      const [x, y] = project(spot.at);
      const d = Math.hypot(x - p[0], y - p[1]);
      if (d < nearest) {
        nearest = d;
        best = spot;
      }
    }
    return best;
  };

  /** The flat face of the part under the pointer, or why it is none; null off the part. */
  const flatUnder = (p: Spot): { face: PartFace; mesh: THREE.Mesh; model: PlacedModel; normal: V3 } | string | null => {
    const { rotate, facesOf } = live();
    const model = rotate.alone;
    const mesh = model && meshes.get(model.id);
    if (!model || !mesh) return null;
    const hit = aim(p).intersectObject(mesh, false)[0];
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
    if (drag) return true;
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
    const over = handleUnder(p)?.axis ?? null;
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

  // Before the view's own listeners, which are on the same canvas: a press on a handle is not an orbit and not a click.
  const press = pressTracker();
  const onDown = (e: PointerEvent) => {
    if (drag) {
      // A second finger does nothing while a handle is held.
      e.stopImmediatePropagation();
      return;
    }
    const { on, sitting } = rotateState();
    const now = live();
    if (!on) return;
    if (sitting) return void press.down(e.pointerId, e.clientX, e.clientY, e.button);
    const spot = e.button === 0 ? handleUnder(local(e)) : null;
    // A number still being typed is taken first, as by any press elsewhere; its own turn then goes before this one.
    if (spot) (document.activeElement as HTMLElement | null)?.blur?.();
    const host = spot && now.rotate.turnHost();
    if (!spot || !host || !now.rotate.turned) return;
    const pivot = now.rotate.turned.pivot;
    const onKey = dragKey(() => drag?.ring.cancel());
    const ended = () => {
      window.removeEventListener("keydown", onKey, true);
      drag = null;
      hot = null;
      controls.enabled = true;
      canvas.style.cursor = "";
    };
    const ring = dragRing(host, now.rotate.turned, { axis: spot.axis, frame: spot.frame, radius: spot.radius, from: spot.degrees, toEye: eyeFrom(pivot), pointer: local(e), sight, ended });
    if (!ring) return;
    e.stopImmediatePropagation();
    e.preventDefault();
    controls.enabled = false;
    window.addEventListener("keydown", onKey, true);
    drag = { ring, pointer: e.pointerId, frame: spot.frame, axis: spot.axis, radius: spot.radius };
    canvas.setPointerCapture(e.pointerId);
    canvas.style.cursor = "grabbing";
    const words = tip();
    if (words) words.hidden = true;
    draw();
  };
  const onMove = (e: PointerEvent) => {
    if (drag && drag.pointer === e.pointerId) drag.ring.move(local(e), { shift: e.shiftKey, ctrl: e.ctrlKey || e.metaKey });
  };
  const onUp = (e: PointerEvent) => {
    if (drag) {
      if (drag.pointer === e.pointerId) drag.ring.release();
      return;
    }
    if (!rotateState().sitting) return;
    const ended = press.up(e.pointerId, e.clientX, e.clientY);
    if (!ended || ended.moved) return;
    // The click is the pick's, also once the pick is over: it selects nothing.
    takeClick(e);
    const found = flatUnder(local(e));
    if (found === null || typeof found === "string") return say(e, found);
    const { rotate } = live();
    const host = rotate.turnHost();
    if (!host || !rotate.turned) return;
    say(e, null);
    setSitting(false);
    sitOn(host, rotate.turned, sitAngles(rotate.turned.exact, found.normal));
  };
  const onCancel = (e: PointerEvent) => {
    press.cancel(e.pointerId);
    if (drag && drag.pointer === e.pointerId) drag.ring.cancel();
  };
  const onLeave = () => {
    if (drag) return;
    glow.visible = false;
    if (hot) hot = null;
    if (rotateState().on) draw();
  };
  const onContext = (e: MouseEvent) => {
    // Ctrl with a drag is free turning, and on some machines it is a right click too.
    if (drag) e.preventDefault();
  };
  // Looked at from another way by the user, the handles lie where they first did. The camera that is set up with the view, as
  // after a turn, is no such look: the direction is read from where the user takes hold.
  let facing: THREE.Quaternion | null = null;
  const onLook = () => {
    facing ??= camera.quaternion.clone();
  };
  const onCamera = () => {
    if (!drag && facing && facing.angleTo(camera.quaternion) > 1e-3) {
      facing = null;
      resetSlid();
    }
    if (rotateState().on) draw();
  };

  canvas.addEventListener("pointerdown", onDown, true);
  canvas.addEventListener("pointermove", onMove);
  canvas.addEventListener("pointerup", onUp);
  canvas.addEventListener("pointercancel", onCancel);
  canvas.addEventListener("lostpointercapture", onCancel);
  canvas.addEventListener("pointerleave", onLeave);
  canvas.addEventListener("contextmenu", onContext);
  controls.addEventListener("change", onCamera);
  controls.addEventListener("start", onLook);
  const unsubscribe = subscribeRotate(draw);
  const unwatch = watchRoom(el.closest(".canvas-wrap"), () => rotateState().on && !drag && draw());

  return {
    draw,
    hover,
    picking: () => rotateState().sitting,
    dispose() {
      // Made anew in the middle of a drag, the drag is put back.
      drag?.ring.cancel();
      unwatch();
      unsubscribe();
      controls.removeEventListener("change", onCamera);
      controls.removeEventListener("start", onLook);
      canvas.removeEventListener("pointerdown", onDown, true);
      canvas.removeEventListener("pointermove", onMove);
      canvas.removeEventListener("pointerup", onUp);
      canvas.removeEventListener("pointercancel", onCancel);
      canvas.removeEventListener("lostpointercapture", onCancel);
      canvas.removeEventListener("pointerleave", onLeave);
      canvas.removeEventListener("contextmenu", onContext);
      clear(group);
      clear(lines);
      glow.geometry.dispose();
      (glow.material as THREE.Material).dispose();
      world.remove(group, lines, glow);
      label.remove();
    },
  };
}
