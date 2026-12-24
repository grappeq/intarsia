// A drag of the Move mode, of a handle along its axis or of the selection across the material: what `moveMode.ts` shows while it is
// held, and the one change it is when it is let go. Free of the window: the change is made by what is given, so that it can be
// tested. The sums are `model/moveSums.ts`'s.

import type { Design } from "../core/types";
import type { HandleSide } from "../model/moveHandles";
import { alongAxis, catchPlaces, catchWithin, LEVEL, onLevel, pointIn, selectionBox3, shares, steepness, stepMove, UNITS, type Caught, type StepKeys } from "../model/moveSums";
import { stampOf } from "../model/rotateSums";
import type { Spot } from "../model/turnAngles";
import type { Axis, V3 } from "../model/turnRings";
import { heldByPart } from "./arrange";
import { heldLift, heldMove, moveSelection, partsIn, selectionZ, withSelectionZ, type ZRef } from "./arrangeParts";
import type { HandleDrag, Sight } from "./editMode";
import { endMovePreview, showMove } from "./moveMode";

/** What of a selection is moved: the drawn shapes, and the parts by their models. */
export function movable(design: Design, shapes: readonly number[], parts: readonly number[]): { shapes: number[]; parts: number[] } {
  const held = heldByPart(design);
  const chosen = new Set(shapes);
  return { shapes: design.regions.filter((region) => chosen.has(region.id) && !held(region)).map((region) => region.id), parts: partsIn(design, parts).map((model) => model.id) };
}

/** A selection moved by so much: across the material all of it, up and down its parts. */
export function applyMove(design: Design, shapes: readonly number[], parts: readonly number[], thickness: number, [dx, dy, dz]: V3): Design {
  const out = moveSelection(design, shapes, parts, dx, dy);
  const z = selectionZ(out, parts, thickness, "bottom");
  return z === null || dz === 0 ? out : withSelectionZ(out, parts, thickness, "bottom", z + dz);
}

/** What names a selection, and how it lies: another of either, and a drag of it is put back. */
export function heldOf(project: string, design: Design, shapes: readonly number[], parts: readonly number[], thickness: number): { key: string; stamp: string } {
  return { key: `${project}|${shapes.join(",")}|${parts.join(",")}`, stamp: `${thickness}|${design.width}|${design.height}|${design.scale}|${design.mirror}|${stampOf(design, shapes, parts)}` };
}

let dragging: { key: string; stamp: string; cancel: () => void } | null = null;

export const moveDragging = (): boolean => dragging !== null;

/** Puts a drag back where what it holds is no longer what is selected, as the screens have it now. */
export function stillHeld(now: { key: string; stamp: string } | null): void {
  if (dragging && (!now || now.key !== dragging.key || now.stamp !== dragging.stamp)) dragging.cancel();
}

export interface MoveStart {
  project: string;
  design: Design;
  shapes: readonly number[];
  parts: readonly number[];
  thickness: number;
  /** The reference point: where in the box, across and up. */
  anchor: readonly [number, number];
  zRef: ZRef;
  sight: Sight;
  pointer: Spot;
  /** One pixel of the screen, in the view's measure. */
  unit: number;
  /** A handle taken hold of, or the height at which the selection itself was pressed. */
  how: ({ axis: Axis } & HandleSide) | { axis: "body"; z: number | null };
  /** Changes the drawing as one step to undo. */
  edit(update: (design: Design) => Design): void;
  /** Told when the drag is over, however it ends. */
  ended?: () => void;
}

/** How far the pointer goes before a drag is one, px: a press let go unmoved changes nothing. */
const START = 3;

/**
 * A drag that is made with its first move, by `make`. A press on a handle takes the number still being typed first, and what is
 * dragged is only then as it will be: read at the press, it would be another than what is there, and the drag put back.
 */
export function onFirstMove(make: () => HandleDrag | null, ended?: () => void): HandleDrag {
  let drag: HandleDrag | null = null;
  let over = false;
  const end = (how: "release" | "cancel") => {
    if (over) return;
    over = true;
    if (drag) drag[how]();
    else ended?.();
  };
  return {
    move(to, keys) {
      if (over) return;
      drag ??= make();
      if (drag) drag.move(to, keys);
      else end("cancel");
    },
    release: () => end("release"),
    cancel: () => end("cancel"),
  };
}

export function dragMove(start: MoveStart): HandleDrag | null {
  const { project, design, thickness, sight, pointer, unit, how } = start;
  const { shapes, parts } = movable(design, start.shapes, start.parts);
  const was = selectionBox3(design, shapes, parts, thickness);
  if (!was) return null;
  const share = shares(start.anchor, start.zRef);
  const ref = pointIn(was, share);
  // The place as the fields show it: Z from the material's top.
  const shown: V3 = [ref[0], ref[1], ref[2] - thickness];
  const places = catchPlaces(design, shapes, parts, thickness);
  const models = partsIn(design, parts);
  const { kind, side } = how.axis === "body" ? { kind: "body" as const, side: null } : { kind: how.axis, side: { d: how.d, out: how.out } };

  // How a millimetre along each axis shows at the reference point, and from there how near a side catches.
  const origin = sight.project(ref);
  const stride = (axis: Axis): Spot => {
    const [x, y] = sight.project([ref[0] + UNITS[axis][0], ref[1] + UNITS[axis][1], ref[2] + UNITS[axis][2]]);
    return [x - origin[0], y - origin[1]];
  };
  const within = (axis: Axis) => catchWithin(Math.hypot(...stride(axis)) / unit);
  const reach = { x: within("x"), y: within("y"), z: within("z") };

  const first = sight.ray(pointer);
  const height = how.axis === "body" ? (how.z ?? was.hi[2]) : 0;
  const hit = how.axis === "body" ? onLevel(first, height) : null;
  // Seen nearly level, a drag across the material would run away: it goes along the one axis that lies more across the screen.
  const flat: Axis | null = how.axis === "body" && steepness(first) < LEVEL ? (Math.abs(stride("x")[0]) >= Math.abs(stride("y")[0]) ? "x" : "y") : null;
  const began = how.axis === "body" ? null : alongAxis(first, ref, how.axis);

  let by: V3 = [0, 0, 0];
  let caught: Caught[] = [];
  let moved = false;
  let over = false;
  const show = () => showMove({ kind, side, shapes, parts, was, by, moved, caught });

  /** How far the pointer has gone, mm, on the axes it moves; null where the view says nothing of it. */
  const gone = (to: Spot): Partial<Record<Axis, number>> | null => {
    if (kind !== "body") {
      const t = alongAxis(sight.ray(to), ref, kind);
      return t === null || began === null ? null : { [kind]: t - began };
    }
    if (flat) {
      const across = stride(flat)[0];
      return Math.abs(across) < 1e-6 ? null : { [flat]: (to[0] - pointer[0]) / across };
    }
    const ray = sight.ray(to);
    // Near the horizon a pixel is many millimetres: the last place holds.
    const now = steepness(ray) >= 0.05 ? onLevel(ray, height) : null;
    return now && hit ? { x: now[0] - hit[0], y: now[1] - hit[1] } : null;
  };

  const move = (to: Spot, keys: StepKeys) => {
    if (over || (!moved && Math.hypot(to[0] - pointer[0], to[1] - pointer[1]) < START * unit)) return;
    moved = true;
    const d = gone(to);
    if (!d) return;
    const next: V3 = [0, 0, 0];
    const found: Caught[] = [];
    (["x", "y", "z"] as const).forEach((axis, i) => {
      const value = d[axis];
      if (value === undefined) return;
      const step = stepMove(axis, value, keys, { shown: shown[i], box: [was.lo[i], was.hi[i]], places: places[axis], within: reach[axis] });
      next[i] = step.by;
      if (step.caught) found.push(step.caught);
    });
    // Held as the change will be: at the material's bottom, and no further than a part may lie.
    const [x, y] = heldMove(models, next[0], next[1]);
    const z = models.length ? heldLift(models, next[2]) : 0;
    let kept = found.filter((one) => (one.axis === "x" ? x === next[0] : one.axis === "y" ? y === next[1] : z === next[2]));
    if (models.length && next[2] < z) kept = [...kept.filter((one) => one.axis !== "z"), { ...places.z[0], axis: "z" }];
    by = [x, y, z];
    caught = kept;
    show();
  };

  const end = (): boolean => {
    if (over) return false;
    over = true;
    if (dragging?.cancel === cancel) dragging = null;
    return true;
  };
  const cancel = () => {
    if (!end()) return;
    endMovePreview("back");
    start.ended?.();
  };
  const release = () => {
    if (!end()) return;
    const change = by;
    if (moved && change.some((v) => Math.abs(v) > 1e-9)) {
      start.edit((now) => applyMove(now, shapes, parts, thickness, change));
      endMovePreview("kept");
    } else endMovePreview("back");
    start.ended?.();
  };

  dragging = { ...heldOf(project, design, shapes, parts, thickness), cancel };
  show();
  return { move, release, cancel };
}
