// Making the turns of the Rotate mode: a part alone turned to exact angles by the core, a selection turned about Z, a typed angle or
// a face swung to first, and a handle dragged on its ring. The drawing and the 3D view show what `rotateMode.ts` says meanwhile.
// One turn is made at a time: angles typed meanwhile wait, and each is counted on what is there when its turn comes. A turn is made
// of what is turned as it is then, not as it was when it was asked. Free of the window: the core, the store and the frames are given
// to it, so that it can be tested.

import type { Design } from "../core/types";
import { partsIn } from "./arrangeParts";
import { lostNotice, writtenNotice } from "../model/rewrite";
import { stampOf, stampOfPart, turnAboutPivot, turnAt, turnBetween, dragged } from "../model/rotateSums";
import { stanceOf } from "../model/stance";
import { dragStep, dragTo, handleAt, ringAngle, seenEdgeOn, startDrag, tidyAngle, wrapped, type Angles, type Drag, type RingFrame, type Spot } from "../model/turnAngles";
import type { PartTurn, About } from "../model/turnPart";
import { axisVector, type Axis, type V3 } from "../model/turnRings";
import { ask, countZ, dragHeld, endPreview, forgetAsked, holdDrag, keepAngles, keepPivot, forgetPivot, rotateState, setPreview, settle, slide, type Preview } from "./rotateMode";
import type { Target, Turned } from "./rotateTurned";

export type { Target, Turned };

/** How long a typed angle or a face takes to swing there, ms. */
export const SWING_MS = 350;

export interface TurnHost {
  design(): Design | null;
  /** `target` as the open project has it now: see `turnedNow`. */
  turned(target: Target): Turned | null;
  turnPart(part: number, angles: Angles, about: About, down: boolean): Promise<PartTurn>;
  /** Changes the drawing as one step to undo. Where the change is not to be read at once, answers when it is. */
  edit(update: (design: Design) => Design): void | Promise<unknown>;
  say(notice: { kind: "info" | "error"; text: string; untilUndo?: true }): void;
  /** The ids of the shapes the project's steps use. */
  used(): number[];
  /** Whether movement is to be spared. */
  still(): boolean;
  frame(step: (now: number) => void): void;
  now(): number;
}

const GONE = "Not turned: it is no longer there, or another project is open.";
const CHANGED = "Not turned: it was changed meanwhile.";

const INDEX: Record<Axis, 0 | 1 | 2> = { x: 0, y: 1, z: 2 };

interface Typed {
  host: TurnHost;
  target: Target;
  axis: Axis;
  value: number;
}

/** A turn is being swung to or made. */
let busy = false;
const waiting: Typed[] = [];

/** Whether a turn is being shown or made: no handle or face is taken meanwhile. */
export const turning = (): boolean => busy || dragHeld() || rotateState().preview !== null;

/** Puts all that is under way out of mind, for the tests. */
export function resetTurns(): void {
  busy = false;
  waiting.length = 0;
  forgetAsked();
}

const previewOf = (turned: Turned, more: Partial<Preview>): Preview => ({
  part: turned.part?.id ?? null,
  parts: turned.parts,
  shapes: turned.shapes,
  turn: [0, 0, 0, 1],
  pivot: turned.pivot,
  axis: null,
  degrees: 0,
  from: 0,
  angles: turned.angles,
  ...more,
});

/** Swings the preview from none to `preview.turn`, then does `after`: at once where it is not seen, or once it is put away. */
function swing(host: TurnHost, preview: Preview, after: () => void): void {
  if (host.still() || !rotateState().on) {
    setPreview(preview);
    return after();
  }
  const began = host.now();
  setPreview({ ...preview, turn: [0, 0, 0, 1] });
  const step = (now: number) => {
    if (!rotateState().preview) return after();
    const t = Math.min(1, (now - began) / SWING_MS);
    setPreview({ ...preview, turn: turnAt(preview.turn, t) });
    if (t < 1) host.frame(step);
    else after();
  };
  host.frame(step);
}

/** A turn is over: the preview ends, a typed angle is settled, and the next one waiting begins. */
function done(ended: "back" | "kept", axis?: Axis): void {
  busy = false;
  endPreview(ended);
  if (axis) settle(axis);
  next();
}

/** Makes the oldest angle waiting, when nothing else is under way. */
function next(): void {
  if (busy || dragHeld()) return;
  const typed = waiting.shift();
  if (!typed) return;
  const { host, target, axis, value } = typed;
  const i = INDEX[axis];
  const turned = host.turned(target);
  if (!turned) {
    host.say({ kind: "info", text: GONE });
    return done("back", axis);
  }
  // An angle the field shows already turns nothing, and only a part alone turns about X and Y.
  if (tidyAngle(value) === turned.angles[i] || (!turned.part && axis !== "z")) return done("back", axis);
  busy = true;
  const to: Angles = [...turned.exact];
  to[i] = turned.part ? wrapped(value) : value;
  const angles: Angles = [...turned.angles];
  angles[i] = tidyAngle(value);
  swing(host, previewOf(turned, { turn: turnBetween(turned.exact, to), angles }), () => {
    // Undone, moved or opened elsewhere during the swing: the angle is typed, so it is set on what is there now.
    const then = host.turned(target);
    if (!then) {
      host.say({ kind: "info", text: GONE });
      return done("back", axis);
    }
    if (!then.part) return makeSelection(host, then, value - then.exact[2], axis);
    const exact: Angles = [...then.exact];
    exact[i] = wrapped(value);
    void makePart(host, then, exact, false, false, axis);
  });
}

/** Has the core turn a part alone to `to`, the preview staying until it has. */
async function makePart(host: TurnHost, turned: Turned, to: Angles, down: boolean, sat: boolean, axis?: Axis): Promise<void> {
  const before = turned.part!;
  const lost = (host.design()?.regions ?? []).filter((region) => region.feature?.model === before.id && region.feature.lost).map((region) => region.id);
  const got = await host.turnPart(before.id, to, turned.pivot, down).catch((error: unknown): PartTurn => ({ how: "failed", why: error instanceof Error ? error.message : String(error) }));
  if (got.how === "written") {
    keepAngles(before.id, to);
    // After sitting on a face the point is taken anew.
    if (sat) forgetPivot();
    else keepPivot(turned.key, stampOfPart(got.model), got.about);
  }
  const notice = writtenNotice(got, before.name, "side") ?? lostNotice(got, before.name, "side", lost, host.used());
  if (notice) host.say(notice);
  done(got.how === "written" ? "kept" : "back", axis);
}

/** Turns the selection about Z by `degrees`, as one step to undo. */
function makeSelection(host: TurnHost, turned: Turned, degrees: number, axis?: Axis): void {
  const design = host.design();
  let drawn: void | Promise<unknown> = undefined;
  if (design) {
    const after = turnAboutPivot(design, turned.shapes, turned.parts, degrees, turned.pivot);
    if (after !== design) {
      const stamp = stampOf(design, turned.shapes, turned.parts);
      const then = stampOf(after, turned.shapes, turned.parts);
      countZ(stamp, then, degrees);
      keepPivot(turned.key, then, turned.pivot);
      drawn = host.edit((d) => turnAboutPivot(d, turned.shapes, turned.parts, degrees, turned.pivot));
    }
  }
  if (!drawn) return done("kept", axis);
  // Shown no longer at once; the next turn waits until the change can be read.
  endPreview("kept");
  void drawn.then(() => done("kept", axis));
}

/** An angle typed into a field: swung to and made, after those typed before it. */
export function typeAngle(host: TurnHost, turned: Turned, axis: Axis, value: number): void {
  if (!Number.isFinite(value)) return;
  ask({ key: turned.key, axis, value: tidyAngle(value) });
  waiting.push({ host, target: turned.target, axis, value });
  next();
}

/** A part turned to `to`, a face down, standing on the stock's bottom. */
export function sitOn(host: TurnHost, turned: Turned, to: Angles): void {
  const part = turned.part;
  if (turning() || !part) return;
  const same = to.every((v, i) => Math.abs(wrapped(v - turned.exact[i])) < 1e-9);
  // Down already, and on the bottom: there is nothing to do.
  if (same && !(part.lift ?? 0)) return;
  busy = true;
  swing(host, previewOf(turned, { turn: turnBetween(turned.exact, to), angles: [tidyAngle(to[0]), tidyAngle(to[1]), tidyAngle(to[2])] }), () => {
    const then = host.turned(turned.target);
    // The angles are of the face as the part lay when it was clicked: turned meanwhile, they are not.
    if (!then?.part || !sameWay(turned, then)) {
      host.say({ kind: "info", text: then ? CHANGED : GONE });
      return done("back");
    }
    void makePart(host, then, to, true, true);
  });
}

/** Whether a part still stands and is turned as it did, wherever it lies. */
const sameWay = (was: Turned, is: Turned): boolean => !was.part || (!!is.part && stanceOf(was.part) === stanceOf(is.part) && (was.part.turn ?? 0) === (is.part.turn ?? 0));

/** Where a view sees the things of the stock: on the screen, and along which ray the pointer looks. */
export interface Sight {
  project(point: V3): Spot;
  ray(pointer: Spot): { origin: V3; direction: V3 };
}

export interface DragStart {
  axis: Axis;
  frame: RingFrame;
  /** The ring's radius, mm. */
  radius: number;
  /** The unit way from the ring's middle to the eye. */
  toEye: V3;
  pointer: Spot;
  sight: Sight;
  /** Where on its ring the handle is, degrees from the frame's `b`; where it was let go, unless said. */
  from?: number;
  /** Told when the drag is over, however it ends. */
  ended?: () => void;
}

export interface RingDrag {
  move(pointer: Spot, keys: { shift?: boolean; ctrl?: boolean }): void;
  release(): void;
  cancel(): void;
}

/** The drag under way. */
let dragging: { key: string; stamp: string; cancel: () => void } | null = null;

/** Puts a drag back where what it holds is no longer what is turned: `turned` as the screens have it now. */
export function stillHeld(turned: Turned | null): void {
  if (dragging && (!turned || turned.key !== dragging.key || turned.stamp !== dragging.stamp)) dragging.cancel();
}

/** A handle taken hold of. Null while a turn is under way. */
export function dragRing(host: TurnHost, turned: Turned, at: DragStart): RingDrag | null {
  if (turning()) return null;
  const { axis, frame, radius, sight } = at;
  const start = at.from ?? rotateState().slid[axis];
  const { point, tangent } = handleAt(frame, start);
  const world = (u: V3, more: V3 = [0, 0, 0], k = 0): V3 => [turned.pivot[0] + radius * u[0] + k * more[0], turned.pivot[1] + radius * u[1] + k * more[1], turned.pivot[2] + radius * u[2] + k * more[2]];
  const here = sight.project(world(point));
  const step = 0.02;
  const ahead = sight.project(world(point, tangent, radius * step));
  const angle = (pointer: Spot) => ringAngle(sight.ray(pointer), axis, frame, turned.pivot);
  let drag: Drag = startDrag({ edge: seenEdgeOn(axis, at.toEye), pointer: at.pointer, perRadian: [(ahead[0] - here[0]) / step, (ahead[1] - here[1]) / step], angle: angle(at.pointer) });
  let last = turned.angles;
  let result = { turn: 0, angles: turned.angles, exact: turned.exact };
  const show = () => setPreview(previewOf(turned, { axis, from: start, degrees: result.turn, turn: dragged(axisVector(axis), result.turn), angles: result.angles }));
  show();
  let over = false;
  const end = (): boolean => {
    if (over) return false;
    over = true;
    letGo();
    dragging = null;
    at.ended?.();
    return true;
  };
  const cancel = () => {
    if (!end()) return;
    endPreview("back");
    next();
  };
  const letGo = holdDrag(cancel);
  dragging = { key: turned.key, stamp: turned.stamp, cancel };
  return {
    move(pointer, keys) {
      if (over) return;
      drag = dragTo(drag, pointer, angle(pointer));
      result = dragStep(axis, turned.exact, drag.raw, keys, last);
      if (!turned.part) result = { ...result, angles: [0, 0, result.angles[2]] };
      last = result.angles;
      show();
    },
    release() {
      if (!end()) return;
      if (!result.turn) return done("back");
      const then = host.turned(turned.target);
      if (!then || !sameWay(turned, then)) {
        host.say({ kind: "info", text: then ? CHANGED : GONE });
        return done("back");
      }
      slide(axis, start + result.turn);
      busy = true;
      if (turned.part) {
        show();
        // Stays as dragged, with no ring hidden for it any more, until the core has answered.
        setPreview({ ...rotateState().preview!, axis: null, degrees: 0 });
        void makePart(host, then, result.exact, false, false);
      } else makeSelection(host, then, result.turn);
    },
    cancel,
  };
}

/** A key pressed while a handle is held: Escape puts the drag back, as it does any drag of the drawing, and goes no further, so
 * that the selection and the mode stay. */
export const dragKey = (cancel: () => void) => (event: { key: string; preventDefault: () => void; stopImmediatePropagation: () => void }): void => {
  if (event.key !== "Escape") return;
  event.preventDefault();
  event.stopImmediatePropagation();
  cancel();
};

/** Whether a selection's part or a shape is one the preview turns, and not drawn as it lies. */
export const previewHolds = (preview: Preview | null, design: Design, part: number | undefined, shape?: number): boolean =>
  preview !== null && ((part !== undefined && preview.parts.includes(part) && partsIn(design, [part]).length > 0) || (shape !== undefined && preview.shapes.includes(shape)));
