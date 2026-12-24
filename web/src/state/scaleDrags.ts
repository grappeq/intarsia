// Making the changes of the Scale mode: a number typed, and a handle dragged, each one step to undo. The drawing and the 3D view show
// what `scaleMode.ts` says meanwhile. Free of the window: how the drawing is changed and the view's sums are given to it.

import type { Design, DesignRegion, Project } from "../core/types";
import { dragged, farOf, FLAT, typedFactors, type Box, type Field, type HandleId, type Pair, type Place } from "../model/scaleSums";
import type { V3 } from "../model/turnRings";
import type { Spot } from "../model/turnAngles";
import { mostPercent } from "../model/roomBelow";
import { LEAST_SCALE, MOST_SCALE, scaleOf } from "../model/scaledPart";
import { stretchOnBoard } from "./arrange";
import type { HandleDrag, Sight } from "./editMode";
import type { Turned } from "./rotateTurned";
import { endScalePreview, setScalePreview, typedIn } from "./scaleMode";
import { heldOf, letGoPart, nextPart, scalingPart, typePart, type PartHost } from "./scaleParts";

/** What is scaled, as it is now. */
export interface ScaleNow {
  project: string;
  design: Design;
  shapes: readonly number[];
  parts: readonly number[];
  /** The one part selected, where it can be scaled; with other parts or shapes there is none. */
  part?: Turned | null;
  box: Box | null;
  anchor: Pair;
  linked: boolean;
  /** The starting size; a part's, the size in its file. */
  base: Pair;
}

export interface ScaleHost {
  /** Changes the open project as one step to undo. */
  edit(update: (project: Project) => Project): void;
  /** What a part is scaled with; none before the app is ready. */
  parts?: PartHost;
}

function stretch(host: ScaleHost, shapes: readonly number[], fx: number, fy: number, anchor: Pair): void {
  host.edit((project) => {
    const design = project.design;
    if (!design) return project;
    const next = stretchOnBoard(design, [...shapes], fx, fy, [anchor[0], anchor[1]]);
    return next === design ? project : { ...project, design: next };
  });
}

/** A number typed into W, H or the percentage. */
export function typeSize(host: ScaleHost, now: ScaleNow, field: Field, value: number): void {
  if (now.part) return host.parts && typePart(host.parts, now.part, field, value);
  typedIn();
  if (!now.box || now.parts.length > 0) return;
  const f = typedFactors(field, value, [now.box.width, now.box.height], now.base, now.linked);
  if (f) stretch(host, now.shapes, f[0], f[1], now.anchor);
}

/** What a drag holds: another of any of it, and it is not what was taken hold of. */
function held(now: ScaleNow): unknown[] {
  const chosen = new Set(now.shapes);
  const regions: DesignRegion[] = now.design.regions.filter((r) => chosen.has(r.id));
  return [now.project, String(now.shapes), String(now.parts), now.part?.key, now.part?.stamp, String(now.anchor), now.linked, now.design.scale, now.design.mirror, now.design.width, ...regions];
}

let dragging: { what: unknown[]; cancel: () => void } | null = null;

/** Puts a drag back where what it holds is no longer what is scaled: `now` as the screens have it. */
export function stillHeld(now: ScaleNow): void {
  if (!dragging) return;
  const what = held(now);
  if (what.length !== dragging.what.length || what.some((one, i) => one !== dragging!.what[i])) dragging.cancel();
}

export interface DragStart {
  handle: HandleId;
  place: Place;
  pointer: Spot;
  sight: Sight;
  /** The height of the stock's top, where the frame lies. */
  top: number;
  /** How near to where it was pressed the pointer counts as not moved, in the view's measure. */
  slop: number;
  /** Told when the drag is over, however it ends. */
  ended?: () => void;
}

/** Below this much of the line of sight going down, the stock's top is seen too much from the side to be pointed at. */
const SIDE_ON = 0.25;

/** A handle taken hold of. Null where nothing can be scaled, and while a part is being scaled. */
export function dragHandle(host: ScaleHost, now: ScaleNow, at: DragStart): HandleDrag | null {
  const { box, anchor, linked, base } = now;
  const part = now.part ?? null;
  if (!box || (now.parts.length > 0 && !(part && host.parts)) || dragging || scalingPart()) return null;
  const { handle, place, sight, top } = at;
  const far = farOf(anchor);
  const corner: V3 = [box.x + far[0] * box.width, box.y + far[1] * box.height, top];
  const onTop = (pointer: Spot): Pair | null => {
    const { origin, direction } = sight.ray(pointer);
    if (Math.abs(direction[2]) < FLAT) return null;
    const k = (top - origin[2]) / direction[2];
    return [origin[0] + k * direction[0], origin[1] + k * direction[1]];
  };
  const sideOn = Math.abs(sight.ray(at.pointer).direction[2]) < SIDE_ON;
  const from = onTop(at.pointer);
  const here = sight.project(corner);
  // How the view sees a millimetre along X and along Y.
  const along = [sight.project([corner[0] + 1, corner[1], top]), sight.project([corner[0], corner[1] + 1, top])].map((p) => [p[0] - here[0], p[1] - here[1]]);
  const moveOf = (pointer: Spot): Pair | null => {
    const d = [pointer[0] - at.pointer[0], pointer[1] - at.pointer[1]];
    if (Math.hypot(d[0], d[1]) < at.slop) return null;
    if (sideOn) {
      const [x, y] = along.map((t) => (d[0] * t[0] + d[1] * t[1]) / Math.max(1e-9, t[0] ** 2 + t[1] ** 2));
      return [x, y];
    }
    const to = onTop(pointer);
    return to && from ? [to[0] - from[0], to[1] - from[1]] : null;
  };
  const of = { id: handle, linked, size: [box.width, box.height] as Pair, base, anchor, ...(part ? { limits: [LEAST_SCALE * 100, Math.min(MOST_SCALE * 100, mostPercent(part.part!, part.pivot[2]))] as Pair } : {}) };
  let result = dragged(of, null, {});
  const show = () => setScalePreview({ shapes: now.shapes, ...(part ? { part: heldOf(part) } : {}), box, anchor, handle, place, ...result });
  show();
  let over = false;
  const end = (): boolean => {
    if (over) return false;
    over = true;
    dragging = null;
    at.ended?.();
    return true;
  };
  const cancel = () => {
    if (!end()) return;
    endScalePreview();
    nextPart();
  };
  dragging = { what: held(now), cancel };
  return {
    move(pointer, keys) {
      if (over) return;
      result = dragged(of, moveOf(pointer), keys);
      show();
    },
    release() {
      if (!end()) return;
      const changed = Math.abs(result.fx - 1) > 1e-9 || Math.abs(result.fy - 1) > 1e-9;
      if (part && changed) return letGoPart(host.parts!, part, scaleOf(part.part!) * result.fx);
      if (changed) stretch(host, now.shapes, result.fx, result.fy, anchor);
      endScalePreview();
      nextPart();
    },
    cancel,
  };
}
