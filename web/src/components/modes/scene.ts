// What a mode's scene in the 3D view shares: the sums from the pointer to the stock and back, meshes that always face the eye, the
// round handle, the reference point's dot, the label of a drag, the lines of the drawn shapes selected, the parts moved while a
// change is shown, and the pointers that hold a handle or what is selected. Each mode draws with these what is its own.

import * as THREE from "three";
import { flushSync } from "react-dom";
import type { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import type { Design } from "../../core/types";
import type { PartFace } from "../../model/reader";
import type { Spot } from "../../model/turnAngles";
import type { Axis, Quat, V3 } from "../../model/turnRings";
import { editMode, takeClick, type BodyDrag, type HandleDrag, type ModeName } from "../../state/editMode";
import { dragHolder, keysOf, SLOP } from "./drag";
import "./modes.css";

/** What a scene reads of the page, as it is now. What is the mode's own, the mode keeps for itself. */
export interface ScenePage {
  design: Design;
  /** The stock's thickness, mm, and its size along X and Y. */
  stock: [number, number, number];
  /** A part's faces and its file's triangles, when the file is read. */
  facesOf: (id: number) => { faces?: PartFace[]; file: Float32Array } | undefined;
}

export interface SceneParts {
  el: HTMLElement;
  canvas: HTMLCanvasElement;
  camera: THREE.PerspectiveCamera;
  controls: OrbitControls;
  world: THREE.Group;
  meshes: ReadonlyMap<number, THREE.Mesh>;
  /** One for all the modes of a view: see `meshPoser`. */
  poser: MeshPoser;
  /** The line of words that follows the pointer. */
  tip: () => HTMLDivElement | null;
  page: () => ScenePage;
  render: () => void;
}

export interface ModeScene {
  /** Draws the handles and what the mode shows meanwhile as they are now. */
  draw(): void;
  /** True where the pointer is the mode's: the view does nothing of its own with the move. */
  hover(e: PointerEvent): boolean;
  /** True while a click is not the view's. */
  picking(): boolean;
  dispose(): void;
}

export const AXIS_COLOURS: Record<Axis, [string, string]> = { x: ["--axis-x", "#c0392b"], y: ["--axis-y", "#1d8a4c"], z: ["--axis-z", "#2f5fd0"] };
/** How near a handle's middle the pointer takes hold of it, px. */
const REACH = 24;

/** Where a mesh lies, how it is turned and how large it is, as the drawing has it. */
export interface Rest {
  at: V3;
  turned: Quat;
  size: V3;
}

/**
 * The parts' meshes while a change is shown and after. Each lies as the drawing has it until a change that is kept, which is then
 * where it lies until the scene is made anew.
 */
export function meshPoser(meshes: ReadonlyMap<number, THREE.Mesh>) {
  const as = (mesh: THREE.Mesh): Rest => ({ at: mesh.position.toArray() as V3, turned: mesh.quaternion.toArray() as Quat, size: mesh.scale.toArray() as V3 });
  const rest = new Map([...meshes].map(([id, mesh]) => [id, as(mesh)]));
  return {
    /** Puts each of `ids` where `how` says, counted from where it lies at rest. */
    pose(ids: readonly number[], how: (from: Rest) => Partial<Rest>): void {
      for (const id of ids) {
        const mesh = meshes.get(id);
        const from = rest.get(id);
        if (!mesh || !from) continue;
        const to = how(from);
        if (to.turned) mesh.quaternion.set(...to.turned);
        if (to.at) mesh.position.set(...to.at);
        if (to.size) mesh.scale.set(...to.size);
      }
    },
    /** The change shown is over: "back" puts the meshes where they were, "kept" leaves them. */
    end(how: "back" | "kept"): void {
      for (const [id, mesh] of meshes) {
        const from = rest.get(id)!;
        if (how === "kept") rest.set(id, as(mesh));
        else {
          mesh.quaternion.set(...from.turned);
          mesh.position.set(...from.at);
          mesh.scale.set(...from.size);
        }
      }
    },
  };
}

export type MeshPoser = ReturnType<typeof meshPoser>;

/** The sums and the drawing of one view's scene. */
export function sceneKit({ el, canvas, camera }: Pick<SceneParts, "el" | "canvas" | "camera">) {
  const style = getComputedStyle(el);
  const colour = (name: string, fallback: string) => new THREE.Color(style.getPropertyValue(name).trim() || fallback);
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

  /** A mesh of a mode's own in `group`, drawn over the parts, which no click of the view meets. */
  const add = (group: THREE.Group, geometry: THREE.BufferGeometry, material: THREE.Material, order: number) => {
    const mesh = new THREE.Mesh(geometry, material);
    mesh.renderOrder = order;
    mesh.raycast = () => undefined;
    group.add(mesh);
    return mesh;
  };

  /** A round handle at `at` that faces the eye, its two arrow heads pointing each way `along`. */
  const roundHandle = (
    group: THREE.Group,
    { at, along, ink, me, dim, eye, pivot, size, order }: { at: V3; along: V3; ink: THREE.Color; me: boolean; dim: number; eye: V3; pivot: V3; size: number; order: number },
  ) => {
    const background = colour("--surface-2", "#f4f6f8");
    const toEye = camera.position.clone().sub(new THREE.Vector3(...at)).normalize();
    const way = new THREE.Vector3(...along);
    const up = way.clone().addScaledVector(toEye, -way.dot(toEye));
    if (up.lengthSq() < 0.0025) up.set(0, 1, 0).addScaledVector(toEye, -toEye.y);
    up.normalize();
    const face = new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().makeBasis(up.clone().cross(toEye), up, toEye));
    const arrow = new THREE.ShapeGeometry(
      [1, -1].map((k) => new THREE.Shape([new THREE.Vector2(-0.036, 0.013 * k), new THREE.Vector2(0.036, 0.013 * k), new THREE.Vector2(0, 0.056 * k)])),
    );
    const parts: [THREE.BufferGeometry, THREE.Material][] = [
      [new THREE.CircleGeometry(0.09, 40), paint(me ? ink : background, 1, eye, pivot, 1)],
      [new THREE.RingGeometry(0.082, 0.093, 40), paint(ink, dim, eye, pivot, 1)],
      [arrow, paint(me ? background : ink, dim, eye, pivot, 1)],
    ];
    parts.forEach(([geometry, material], n) => {
      const handle = add(group, geometry, material, order + n);
      handle.position.set(...at);
      handle.quaternion.copy(face);
      handle.scale.setScalar(size);
    });
  };

  /** The reference point's dot. */
  const dot = (group: THREE.Group, at: V3, eye: V3, size: number) => {
    const mesh = add(group, new THREE.CircleGeometry(0.03, 24), paint(colour("--text", "#1a1f25"), 1, eye, at, 1), 30);
    mesh.position.set(...at);
    mesh.quaternion.copy(camera.quaternion);
    mesh.scale.setScalar(size);
  };

  /** The label of a drag, beside the point `at`. */
  const label = () => {
    const box = document.createElement("div");
    box.className = "mode-label";
    box.hidden = true;
    box.setAttribute("aria-hidden", "true");
    el.appendChild(box);
    return {
      hide: () => void (box.hidden = true),
      show(at: V3, text: string) {
        const [x, y] = project(at);
        box.hidden = false;
        box.textContent = text;
        box.style.transform = `translate(${Math.min(canvas.clientWidth - 70, x + 18).toFixed(1)}px, ${Math.max(4, y - 34).toFixed(1)}px)`;
      },
      remove: () => box.remove(),
    };
  };

  /** Draws into `lines` the drawn shapes `ids` as lines on the stock's top at `top`, each point put where `where` says. */
  const shapeLines = (lines: THREE.Group, design: Design, ids: readonly number[], top: number, where: (p: V3) => V3) => {
    const chosen = new Set(ids);
    const select = colour("--select", "#2447b8");
    for (const region of design.regions) {
      if (!chosen.has(region.id)) continue;
      for (const ring of [region.outer, ...region.holes]) {
        const points = ring.map(([x, y]) => new THREE.Vector3(...where([(design.mirror ? design.width - x : x) * design.scale, y * design.scale, top + 0.05])));
        if (!region.open && points.length) points.push(points[0]);
        const line = new THREE.Line(new THREE.BufferGeometry().setFromPoints(points), new THREE.LineBasicMaterial({ color: select, depthTest: false }));
        line.renderOrder = 2;
        line.raycast = () => undefined;
        lines.add(line);
      }
    }
  };

  /** The handle of `spots` nearest the pointer at `p`, within reach of it, or null. */
  const under = <H extends { at: V3 }>(spots: readonly H[], p: Spot): H | null => {
    let best: H | null = null;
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

  return { colour, local, project, aim, sight, eyeFrom, clear, paint, add, roundHandle, dot, label, shapeLines, under, reach: REACH };
}

// A number still being typed is taken by a press on a handle or on what is selected, as by any press elsewhere. What it changes is
// drawn before the drag begins, and where that makes the view's scene anew, the press is the new scene's. No drag is held at that
// moment: one held while the scene is made anew is put back (`dispose`).

/** What each pointer kit of a view does with a press, as the scene is now: by the view's element and the kit's name. */
const kits = new WeakMap<HTMLElement, Map<string, unknown>>();

function pressKit<P>(canvas: HTMLCanvasElement, name: string, press: P) {
  // The canvas is made anew with the scene; what holds it is not.
  const view = canvas.parentElement ?? canvas;
  const named = kits.get(view) ?? new Map<string, unknown>();
  kits.set(view, named.set(name, press));
  return {
    /** Takes what is being typed, has it drawn, and gives the press of the scene there is then: none where no 3D view is left. */
    after(): P | undefined {
      (document.activeElement as HTMLElement | null)?.blur?.();
      flushSync(() => undefined);
      return kits.get(view)?.get(name) as P | undefined;
    },
    dispose() {
      if (named.get(name) === press) named.delete(name);
    },
  };
}

export interface HandlePointer<H> {
  canvas: HTMLCanvasElement;
  controls: OrbitControls;
  /** The pointer is taken only while this mode is on. */
  mode: ModeName;
  tip: () => HTMLDivElement | null;
  local: (e: PointerEvent) => Spot;
  /** The handle under the pointer, or null. */
  over(pointer: Spot): H | null;
  /** The drag of a handle taken hold of, which calls `ended` if it ends by itself; null for none. */
  take(handle: H, pointer: Spot, ended: () => void): HandleDrag | null;
  /** A drag has begun, and has ended. */
  began(): void;
  ended(): void;
  /** A press, a release and a cancel that are not of a handle. A press answered true is the mode's, and no handle is looked for. */
  press?(e: PointerEvent): boolean;
  release?(e: PointerEvent): void;
  cancel?(e: PointerEvent): void;
}

/** The pointer on a mode's handles in 3D. Made before the view's own listeners, which are on the same canvas: a press on a handle
 * is not an orbit and not a click, also where no drag can begin, as while a typed angle is being turned to. */
export function handlePointer<H>({ canvas, controls, mode, tip, local, over, take, began, ended, press, release, cancel }: HandlePointer<H>) {
  const drag = dragHolder<H>();

  /** A handle taken hold of by the pointer `id` at `pointer`. */
  const hold = (id: number, handle: H, pointer: Spot) => {
    const taken = drag.take(
      id,
      handle,
      (done) => take(handle, pointer, done),
      () => {
        controls.enabled = true;
        canvas.style.cursor = "";
        ended();
      },
    );
    if (!taken) return;
    controls.enabled = false;
    canvas.setPointerCapture(id);
    canvas.style.cursor = "grabbing";
    const words = tip();
    if (words) words.hidden = true;
    began();
  };
  const kit = pressKit(canvas, `handle ${mode}`, hold);

  const onDown = (e: PointerEvent) => {
    if (drag.held()) {
      // A second finger does nothing while a handle is held.
      e.stopImmediatePropagation();
      return;
    }
    if (editMode() !== mode || press?.(e)) return;
    const handle = e.button === 0 ? over(local(e)) : null;
    if (!handle) return;
    e.stopImmediatePropagation();
    e.preventDefault();
    const pointer = local(e);
    kit.after()?.(e.pointerId, handle, pointer);
  };
  const onMove = (e: PointerEvent) => {
    if (drag.held()) drag.move(e.pointerId, local(e), keysOf(e));
  };
  const onUp = (e: PointerEvent) => {
    if (drag.held()) {
      drag.release(e.pointerId);
      return;
    }
    release?.(e);
  };
  const onCancel = (e: PointerEvent) => {
    cancel?.(e);
    drag.cancel(e.pointerId);
  };
  const onContext = (e: MouseEvent) => {
    // Ctrl with a drag is free moving, and on some machines it is a right click too.
    if (drag.held()) e.preventDefault();
  };

  canvas.addEventListener("pointerdown", onDown, true);
  canvas.addEventListener("pointermove", onMove);
  canvas.addEventListener("pointerup", onUp);
  canvas.addEventListener("pointercancel", onCancel);
  canvas.addEventListener("lostpointercapture", onCancel);
  canvas.addEventListener("contextmenu", onContext);

  return {
    /** The handle held, or null. */
    held: (): H | null => drag.held()?.tag ?? null,
    dispose() {
      // Made anew in the middle of a drag, the drag is put back.
      drag.cancel();
      kit.dispose();
      canvas.removeEventListener("pointerdown", onDown, true);
      canvas.removeEventListener("pointermove", onMove);
      canvas.removeEventListener("pointerup", onUp);
      canvas.removeEventListener("pointercancel", onCancel);
      canvas.removeEventListener("lostpointercapture", onCancel);
      canvas.removeEventListener("contextmenu", onContext);
    },
  };
}

export interface BodyPointer {
  canvas: HTMLCanvasElement;
  controls: OrbitControls;
  camera: THREE.PerspectiveCamera;
  el: HTMLElement;
  /** The pointer is taken only while this mode is on. */
  mode: ModeName;
  /** The mode's drag of what is selected, as the mode is now; undefined where it has none. */
  drags(): ((at: BodyDrag, ended: () => void) => HandleDrag | null) | undefined;
  /** Whether the press is on what is selected, and no click the mode waits for. */
  on(e: PointerEvent): boolean;
  selected(): { shapes: number[]; parts: number[] };
}

/** The pointer on what is selected in 3D, for a mode that drags it. Made after the modes' own handles, which come first, and
 * before the view's own listeners. A press on what is selected is no orbit; let go before it has moved, it is the view's click. */
export function bodyPointer({ canvas, controls, camera, el, mode, drags, on, selected }: BodyPointer) {
  const drag = dragHolder();
  /** A press on what is selected, not yet dragged. */
  let pressed: { pointer: number; x: number; y: number; at: Spot } | null = null;
  /** The pointer whose press became a drag: its release is no click, also after the drag was put back. */
  let spent: number | null = null;
  const kit = () => sceneKit({ el, canvas, camera });
  const press = (pointer: number, x: number, y: number, at: Spot) => {
    pressed = { pointer, x, y, at };
    controls.enabled = false;
  };
  const taking = pressKit(canvas, `body ${mode}`, press);

  const onDown = (e: PointerEvent) => {
    if (drag.held()) {
      e.stopImmediatePropagation();
      return;
    }
    if (spent === e.pointerId) spent = null;
    if (e.button !== 0 || editMode() !== mode || !drags() || !on(e)) return;
    const at = kit().local(e);
    taking.after()?.(e.pointerId, e.clientX, e.clientY, at);
  };
  const onMove = (e: PointerEvent) => {
    if (pressed?.pointer === e.pointerId && Math.hypot(e.clientX - pressed.x, e.clientY - pressed.y) >= SLOP) {
      const { at } = pressed;
      pressed = null;
      spent = e.pointerId;
      const own = editMode() === mode ? drags() : undefined;
      const taken =
        !!own &&
        drag.take(
          e.pointerId,
          undefined,
          (ended) => own({ ...selected(), pointer: at, sight: kit().sight }, ended),
          () => {
            controls.enabled = true;
            canvas.style.cursor = "";
          },
        );
      if (!taken) {
        controls.enabled = true;
        return;
      }
      canvas.setPointerCapture(e.pointerId);
      canvas.style.cursor = "grabbing";
    }
    if (drag.held()) drag.move(e.pointerId, kit().local(e), keysOf(e));
  };
  const onUp = (e: PointerEvent) => {
    if (pressed?.pointer === e.pointerId) {
      pressed = null;
      controls.enabled = true;
    }
    if (spent === e.pointerId) takeClick(e);
    drag.release(e.pointerId);
  };
  const onCancel = (e: PointerEvent) => {
    if (pressed?.pointer === e.pointerId) {
      pressed = null;
      controls.enabled = true;
    }
    drag.cancel(e.pointerId);
  };

  canvas.addEventListener("pointerdown", onDown, true);
  canvas.addEventListener("pointermove", onMove);
  canvas.addEventListener("pointerup", onUp);
  canvas.addEventListener("pointercancel", onCancel);
  canvas.addEventListener("lostpointercapture", onCancel);

  return {
    dispose() {
      drag.cancel();
      taking.dispose();
      canvas.removeEventListener("pointerdown", onDown, true);
      canvas.removeEventListener("pointermove", onMove);
      canvas.removeEventListener("pointerup", onUp);
      canvas.removeEventListener("pointercancel", onCancel);
      canvas.removeEventListener("lostpointercapture", onCancel);
    },
  };
}
