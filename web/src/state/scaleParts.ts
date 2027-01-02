// Making a part of a 3D model another size in the Scale mode: a handle let go of and a number typed. The core takes a while, so one
// scaling is made at a time: numbers typed meanwhile wait, and each is counted on the part as it is when its turn comes. What is
// shown until the core has answered is `scaleMode.ts`'s preview. Free of the window: the core and the store are given to it.

import type { PlacedModel, Project } from "../core/types";
import { freshPivot } from "../model/rotateSums";
import { belowFault } from "../model/roomBelow";
import { LEAST_SCALE, MOST_SCALE, scaleOf } from "../model/scaledPart";
import { scaleFault, tidyScale, type PartScaled } from "../model/scalePart";
import { round2, type Field } from "../model/scaleSums";
import type { About } from "../model/turnPart";
import { ANCHORS } from "./anchors";
import { partBox } from "./arrangeParts";
import { editMode } from "./editMode";
import { oneByOne } from "./oneByOne";
import { turnedNow, type Target, type Turned } from "./rotateTurned";
import { askSize, endScalePreview, forgetSizes, scaleState, setScaleFault, setScalePreview, settleSize, type PartHeld } from "./scaleMode";

export interface PartHost {
  /** `target` as the open project has it now: see `partNow`. */
  turned(target: Target): Turned | null;
  /** Makes a part `scale` times the size in its file, as one step to undo: see `scalePart`. */
  scalePart(part: number, scale: number, about: About): Promise<PartScaled>;
  say(notice: { kind: "info" | "error"; text: string }): void;
}

/**
 * What is scaled, as `turnedNow` has it, about the reference point of the part's box as it lies now. Not about the point that Rotate
 * keeps between turns, which lies elsewhere in the box: the frame shown grows from the reference point.
 */
export function partNow(project: Project, target: Target): Turned | null {
  const turned = turnedNow(project, target);
  if (!turned?.part) return null;
  const pivot = freshPivot(project.design!, target.shapes, target.parts, ANCHORS[target.anchor].at, target.zRef, project.base.thickness);
  return pivot && { ...turned, pivot };
}

const GONE = "Not scaled: it is no longer there, or another project is open.";
/** `scaleFault` in the row's few words. */
export const LIMITS = `${LEAST_SCALE * 100}% to ${MOST_SCALE * 100}% only`;
const CHANGED = "Not scaled: it was changed meanwhile.";

interface Typed {
  host: PartHost;
  target: Target;
  field: Field;
  value: number;
}

// What waits in the line is what begins it: a percentage or a size of a part, and a size of a made shape (`scaleMade.ts`).
const line = oneByOne<() => void>((run) => run());

/** `run` in its turn, after the sizes typed before it. It takes the line while it works, and frees it when it is over. */
export const queuePart = (run: () => void): void => line.ask(run);
export const takePartLine = (): void => line.take();
export function freePartLine(): void {
  line.free();
  line.next();
}

/** Whether a part is being scaled: no handle is taken hold of meanwhile. */
export const scalingPart = (): boolean => line.busy();
/** Makes the oldest number waiting, a drag being over. */
export const nextPart = (): void => line.next();

/** Puts all that is under way out of mind, for the tests. */
export function resetParts(): void {
  line.reset();
  forgetSizes();
}

const sizeOf = (model: PlacedModel): Record<Field, number> => {
  const [x0, y0, x1, y1] = partBox(model);
  return { w: x1 - x0, h: y1 - y0, percent: scaleOf(model) * 100 };
};

/** The scale at which `field` of the part, as it stands, is `value`. */
export const scaleAt = (model: PlacedModel, field: Field, value: number): number =>
  tidyScale(field === "percent" ? value / 100 : (scaleOf(model) * value) / sizeOf(model)[field]);

/** What a preview says of the part scaled. */
export const heldOf = ({ part, pivot }: Turned): PartHeld => ({ id: part!.id, was: scaleOf(part!), pivot, lift: part!.lift ?? 0 });

/** A size the part may not have: said in the mode's row, or as a notice where the mode is over. */
function outOfLimits(host: PartHost, key: string, text: string): void {
  if (editMode() === "scale") setScaleFault({ key, text });
  else host.say({ kind: "error", text: `Not scaled. ${text}.` });
}

/** A scaling is over: the preview ends, a typed number is settled, and the next one waiting begins. */
function done(ended: "back" | "kept", field?: Field): void {
  line.free();
  endScalePreview(ended);
  if (field) settleSize(field);
  line.next();
}

function begin({ host, target, field, value }: Typed): void {
  const then = host.turned(target);
  if (!then?.part) {
    host.say({ kind: "info", text: GONE });
    return done("back", field);
  }
  // The number the field shows already changes nothing.
  if (round2(value) === round2(sizeOf(then.part)[field])) return done("back", field);
  const to = scaleAt(then.part, field, value);
  const fault = scaleFault(to) ? LIMITS : belowFault(then.part, to, then.pivot[2]);
  if (fault) {
    outOfLimits(host, then.key, fault);
    return done("back", field);
  }
  make(host, then, to, field);
}

/** Has the core make the part `to` times the size in its file, shown at that size until it has. */
function make(host: PartHost, then: Turned, to: number, field?: Field): void {
  const part = then.part!;
  const [x, y, right, top] = partBox(part);
  const f = to / scaleOf(part);
  line.take();
  setScalePreview({ shapes: [], part: heldOf(then), box: { x, y, width: right - x, height: top - y }, anchor: ANCHORS[then.target.anchor].at, handle: null, place: null, fx: f, fy: f, label: "" });
  const failed = (error: unknown): PartScaled => ({ how: "failed", why: error instanceof Error ? error.message : String(error) });
  void host.scalePart(part.id, to, then.pivot).catch(failed).then((got) => {
    if (got.how === "scaled") host.say({ kind: "info", text: got.text });
    else if (got.how === "dropped") host.say({ kind: "info", text: CHANGED });
    // A notice and not in the row, which by now may be of something else selected.
    else if (got.how === "failed") host.say({ kind: "error", text: got.why });
    done(got.how === "scaled" ? "kept" : "back", field);
  });
}

/** A number typed for a part: made after those typed before it. */
export function typePart(host: PartHost, turned: Turned, field: Field, value: number): void {
  if (!Number.isFinite(value) || value <= 0 || !turned.part) return;
  askSize({ key: turned.key, field, scale: scaleAt(turned.part, field, value) });
  const typed: Typed = { host, target: turned.target, field, value };
  line.ask(() => begin(typed));
}

/** A handle let go of, with the part `to` times the size in its file. */
export function letGoPart(host: PartHost, turned: Turned, to: number): void {
  const then = host.turned(turned.target);
  if (!then?.part || then.stamp !== turned.stamp) {
    host.say({ kind: "info", text: then ? CHANGED : GONE });
    return done("back");
  }
  setScaleFault(null);
  make(host, then, tidyScale(to));
}

/** How many times its size now the part named by `key` is shown while sizes typed for it wait: the last one's; null for none. */
export function askedFactor(key: string | undefined, scale: number): number | null {
  const last = scaleState().asked.filter((one) => one.key === key).at(-1);
  return last ? last.scale / scale : null;
}
