// The Move mode in the 3D view: a line and a round handle along each axis from the reference point with its dot, the selected parts
// moved live, the drawn shapes selected as lines on the material's top, and while a drag is held the box where the selection was,
// what it caught on and how far it has gone. The sums are in `model/`; this draws them, with what `modes/scene.ts` gives every mode.

import * as THREE from "three";
import { moveHandles, type MoveHandle } from "../../model/moveHandles";
import { AXES, boxMoved, caughtLines, levelOutline, moveLabel, pointIn, shares, UNITS } from "../../model/moveSums";
import type { V3 } from "../../model/turnRings";
import type { Spot } from "../../model/turnAngles";
import { ANCHORS } from "../../state/anchors";
import { moveState, subscribeMove } from "../../state/moveMode";
import { blockersOf, watchRoom } from "../modes/room";
import { AXIS_COLOURS, handlePointer, sceneKit, type ModeScene, type SceneParts } from "../modes/scene";
import type { Move } from "./useMove";

/** What the scene says of a press: at what height a pointer meets what is selected, and whether the last press was with Shift. */
export interface Press3D {
  height(pointer: Spot): number | null;
  shift: boolean;
}

/** `moving` is the mode as the page has it now. */
export function moveScene({ el, canvas, camera, controls, world, meshes, poser, tip, page, render }: SceneParts, moving: () => Move, press: { current: Press3D | null }): ModeScene {
  const kit = sceneKit({ el, canvas, camera });
  const { colour, local, project, aim, sight, eyeFrom, clear, paint, add } = kit;
  const group = new THREE.Group();
  world.add(group);
  const lines = new THREE.Group();
  world.add(lines);
  const label = kit.label();
  let posed = false;
  let spots: MoveHandle[] = [];
  let hot: string | null = null;

  /** Where the pointer meets a selected part; null where another part is before it. */
  const bodyUnder = (p: Spot) => {
    const hit = aim(p).intersectObjects([...meshes.values()], false)[0];
    return hit && moving().parts.some((id) => meshes.get(id) === hit.object) ? hit : null;
  };
  const pressed: Press3D = { height: (p) => bodyUnder(p)?.point.z ?? null, shift: false };
  press.current = pressed;

  /** Moves the meshes as the preview says; puts them back where a drag came to nothing. */
  const pose = () => {
    const { preview, ended } = moveState();
    if (preview) {
      posed = true;
      const { by } = preview;
      poser.pose(preview.parts, (from) => ({ at: [from.at[0] + by[0], from.at[1] + by[1], from.at[2] + by[2]] }));
      return;
    }
    if (!posed) return;
    posed = false;
    poser.end(ended);
  };

  /** How much of the screen a millimetre at `p` takes, px. */
  const perMm = (p: V3) => {
    camera.updateMatrixWorld();
    const side = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 0);
    const [a, b] = [project(p), project([p[0] + side.x, p[1] + side.y, p[2] + side.z])];
    return Math.max(1e-3, Math.hypot(b[0] - a[0], b[1] - a[1]));
  };

  const segments = (all: [V3, V3][], color: THREE.Color, dash: number) => {
    const geometry = new THREE.BufferGeometry().setFromPoints(all.flat().map((p) => new THREE.Vector3(...p)));
    const line = new THREE.LineSegments(geometry, new THREE.LineDashedMaterial({ color, dashSize: dash, gapSize: dash * 0.8, depthTest: false }));
    line.computeLineDistances();
    line.renderOrder = 4;
    line.raycast = () => undefined;
    group.add(line);
  };

  const drawMarks = () => {
    clear(group);
    clear(lines);
    spots = [];
    label.hide();
    const move = moving();
    const { preview } = moveState();
    if (!move.on || !move.box) return;
    const { design, stock } = page();
    const by: V3 = preview?.by ?? [0, 0, 0];
    if (move.shapes.length) kit.shapeLines(lines, design, move.shapes, stock[2], (p) => [p[0] + by[0], p[1] + by[1], p[2]]);
    const share = shares(ANCHORS[move.anchor].at, move.zRef);
    const now = preview ? boxMoved(preview.was, preview.by) : move.box;
    const ref = pointIn(now, share);
    const eye = eyeFrom(ref);
    const px = 1 / perMm(ref);
    if (preview?.moved) {
      segments(levelOutline(preview.was, preview.was.hi[2]), colour("--muted", "#5a6470"), 4 * px);
      segments(caughtLines(preview.caught, now, stock, 8 * px), colour("--focus", "#e08a00"), 6 * px);
    }
    if (preview?.kind !== "body") {
      const view = canvas.getBoundingClientRect();
      spots = moveHandles({
        ref,
        size: [now.hi[0] - now.lo[0], now.hi[1] - now.lo[1], now.hi[2] - now.lo[2]],
        share,
        tall: move.parts.length > 0,
        toEye: eye,
        project,
        scale: perMm(ref),
        unit: 1,
        inside: [0, 0, canvas.clientWidth, canvas.clientHeight],
        blocked: blockersOf(el.closest(".canvas-wrap")).map(([x0, y0, x1, y1]) => [x0 - view.left, y0 - view.top, x1 - view.left, y1 - view.top]),
        ...(preview && preview.side ? { held: { axis: preview.kind, ...preview.side } } : {}),
      });
    }
    spots.forEach(({ axis, at }) => {
      const i = AXES.indexOf(axis);
      const ink = colour(...AXIS_COLOURS[axis]);
      const me = (preview?.kind ?? hot) === axis;
      const dim = hot && !me && !preview ? 0.5 : 1;
      const way = new THREE.Vector3(at[0] - ref[0], at[1] - ref[1], at[2] - ref[2]);
      const length = way.length();
      if (length > 1e-6) {
        const rod = add(group, new THREE.CylinderGeometry((me ? 1.1 : 0.8) * px, (me ? 1.1 : 0.8) * px, length, 8), paint(ink, dim, eye, ref, 1), 5);
        rod.position.set(ref[0] + way.x / 2, ref[1] + way.y / 2, ref[2] + way.z / 2);
        rod.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), way.normalize());
      }
      // A disc of 12 px at any distance.
      kit.roundHandle(group, { at, along: UNITS[axis], ink, me, dim, eye, pivot: ref, size: (12 / 0.09 / perMm(at)) * (me ? 1.12 : 1), order: 10 + i * 3 });
    });
    kit.dot(group, ref, eye, 4.5 / 0.03 / perMm(ref));
    if (preview?.moved) label.show(spots[0]?.at ?? ref, moveLabel(preview.kind, preview.by));
  };

  const draw = () => {
    pose();
    drawMarks();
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
    if (!moving().on || moveState().preview) return false;
    const p = local(e);
    const over = kit.under(spots, p)?.axis ?? null;
    if (over !== hot) {
      hot = over;
      draw();
    }
    if (over || bodyUnder(p)) {
      canvas.style.cursor = "grab";
      say(e, over ? `Move along ${over.toUpperCase()}` : null);
      warmed = true;
      return true;
    }
    if (warmed) say(e, null);
    warmed = false;
    return false;
  };

  const pointer = handlePointer<MoveHandle>({
    canvas,
    controls,
    mode: "move",
    tip,
    local,
    over: (p) => kit.under(spots, p),
    take: ({ axis, d, out }, at, ended) => moving().drag({ sight, pointer: at, unit: 1, how: { axis, d, out }, ended }),
    // Heard before the press on what is selected, and no press of its own.
    press: (e) => {
      pressed.shift = e.shiftKey;
      return false;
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
    if (moving().on) draw();
  };

  canvas.addEventListener("pointerleave", onLeave);
  controls.addEventListener("change", onCamera);
  const unsubscribe = subscribeMove(draw);
  const unwatch = watchRoom(el.closest(".canvas-wrap"), () => moving().on && !pointer.held() && draw());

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
      if (press.current === pressed) press.current = null;
      clear(group);
      clear(lines);
      world.remove(group, lines);
      label.remove();
    },
  };
}
