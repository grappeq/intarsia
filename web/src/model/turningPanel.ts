// What the panels of a lathe profile and a parting off work out: the step a button adds, the ranges of their fields, the stretch
// that is dragged or typed, the lines said of a made file, and where things stand in their pictures. Free of the window.

import { cutChanged, noFacesWhy } from "./latheFaces";
import type { TurnedOutline } from "../core/turnedOutline";
import type { Built, LeftStanding, Project, Setup, Step, Tool } from "../core/types";
import { FLANKS } from "./barThread";
import { fmt } from "../state/model";
import { NOTHING_AT_THE_FAR_END, newTurningStep, type PartEnd, type TurningType } from "./turningNew";

export { NOTHING_AT_THE_FAR_END };

/** The ranges the core reads (`Lathe::validate`, `PartOff::validate`), which an agent's command is held to as well. */
export const RANGES = {
  stretch: [0, 100000],
  allowance: [0, 2],
  ridge: [0.005, 0.5],
  neck: [0.5, 50],
  /** How far past the axis a cut right through at a part's far end may go (`PAST_THE_AXIS`). */
  past: 1,
} as const;

/** The core's line for a cut right through with nothing to hold the part (`NOTHING_HOLDS`). */
export const NOTHING_HOLDS = "Nothing holds the part once it is cut free. Leave a neck.";

/** How wide the slot of a parting off is, in widths of the mill (`SLOT`). */
export const SLOT = 1.25;

/** The shortest stretch a handle leaves between itself and the other, mm. */
export const SHORTEST = 0.1;

/** The part a button's step is of: the one a shape of which is selected, else the first; undefined with no part. */
export function partForButton(project: Pick<Project, "design">, selection: readonly number[]): number | undefined {
  const models = project.design?.models ?? [];
  const selected = project.design?.regions.find((r) => r.feature && selection.includes(r.id))?.feature?.model;
  return (models.find((m) => m.id === selected) ?? models[0])?.id;
}

/**
 * The step a button adds: of the part a shape of which is picked, else of the first part, which the panel can change; with the
 * only flat end mill of the tool list chosen, as for an agent. A lathe profile starts on picked faces, none picked yet, where the
 * part has faces to pick; an agent's starts all round.
 */
export function addedByButton(type: TurningType, project: Project, setup: Setup, selection: readonly number[], tools: readonly Tool[]): { step: Step } | { refused: string } {
  const made = newTurningStep(type, project, setup, partForButton(project, selection));
  if ("refused" in made) return made;
  const mills = tools.filter((t) => t.kind === "flat_end");
  const task = made.step.task;
  if (task.type === "lathe" && !noFacesWhy(project.design?.models?.find((m) => m.id === task.model))) Object.assign(task, cutChanged(task, true));
  // A thread takes a V cutter of 60 degrees or sharper.
  const vees = tools.filter((t) => t.kind === "v_bit" && (t.tipAngle ?? 90) <= FLANKS);
  if (task.type === "bar_thread" && vees.length === 1) task.toolId = vees[0].id;
  if (mills.length === 1) {
    if (task.type === "lathe") task.clearingToolIds = [mills[0].id];
    if (task.type === "part_off") task.toolId = mills[0].id;
  }
  return made;
}

/** The stretch of a lathe profile on a part `length` long, held to the part, for the picture. */
export function stretchOf(task: { from?: number; to?: number }, length: number): [number, number] {
  const clamp = (v: number) => Math.min(Math.max(v, 0), length);
  return [clamp(task.from ?? 0), clamp(task.to ?? length)];
}

const hundredth = (n: number) => Math.round(n * 100) / 100;

/**
 * The stretch with one end put at `value`, held short of the other end. An end at the part's own end is left out, so that it stays
 * there whatever the part's length becomes.
 */
export function withEnd(task: { from?: number; to?: number }, which: "from" | "to", value: number, length: number): { from: number | undefined; to: number | undefined } {
  const [from, to] = stretchOf(task, length);
  const at = which === "from" ? Math.max(0, Math.min(value, to - SHORTEST)) : Math.min(length, Math.max(value, from + SHORTEST));
  const rounded = Math.abs(at - length) < 0.005 ? length : hundredth(at);
  return {
    from: which === "from" ? (rounded <= 0 ? undefined : rounded) : task.from,
    to: which === "to" ? (rounded >= length ? undefined : rounded) : task.to,
  };
}

/**
 * A typed end of the stretch, or false where it cannot be taken: out of the range, or not before (after) the other end. With the
 * part's length known, its own end is left out as a drag leaves it.
 */
export function typedEnd(task: { from?: number; to?: number }, which: "from" | "to", value: number | undefined, length: number | undefined): { from: number | undefined; to: number | undefined } | false {
  const next = { from: task.from, to: task.to, [which]: value };
  if (value !== undefined) {
    if (value < RANGES.stretch[0] || value > RANGES.stretch[1]) return false;
    if (which === "from" && value <= 0) next.from = undefined;
    if (which === "to" && length !== undefined && Math.abs(value - length) < 0.005) next.to = undefined;
  }
  const start = next.from ?? 0;
  const end = next.to ?? length;
  return end !== undefined && end - start < 0.001 ? false : next;
}

/** `value` caught on the nearest corner within `reach` mm of it, else itself. */
export function caught(value: number, corners: readonly number[], reach: number): number {
  let best = value;
  let off = reach;
  for (const corner of corners) {
    const away = Math.abs(corner - value);
    if (away <= off) [best, off] = [corner, away];
  }
  return best;
}

/** Where a key takes a handle that stands at `value`: arrows by 0.1 mm (with Shift 1), Page keys to the next corner, Home and End. Null for another key. */
export function keyed(key: string, shift: boolean, value: number, corners: readonly number[], length: number): number | null {
  const step = shift ? 1 : 0.1;
  switch (key) {
    case "ArrowLeft":
    case "ArrowDown":
      return value - step;
    case "ArrowRight":
    case "ArrowUp":
      return value + step;
    case "PageUp":
      return corners.find((c) => c > value + 0.005) ?? length;
    case "PageDown":
      return [...corners].reverse().find((c) => c < value - 0.005) ?? 0;
    case "Home":
      return 0;
    case "End":
      return length;
    default:
      return null;
  }
}

/** A parting off's neck as typed: 0 (right through) or in the range; at the far end also below 0, past the axis. */
export const neckTaken = (value: number, end: PartEnd = "chuck"): boolean => value === 0 || (value >= RANGES.neck[0] && value <= RANGES.neck[1]) || (end === "far" && value < 0 && value >= -RANGES.past);

/** What the panel says of a neck that leaves none; null of one that does. `held`: whether something holds the bar's far end. */
export function neckSaid(neck: number, end: PartEnd, held: boolean): { text: string; refused: boolean } | null {
  if (end === "far") {
    if (neck > 0) return null;
    return { text: neck < 0 ? `Cuts ${fmt(-neck)} mm past the middle.` : "Cut right through.", refused: false };
  }
  if (neck !== 0) return null;
  return held ? { text: "Cut right through: the far end holds the part.", refused: false } : { text: NOTHING_HOLDS, refused: true };
}

/** The places the mills cannot reach: what the neck covers is not one of them, it is left on purpose. */
export const unreached = (left: readonly LeftStanding[] | undefined): LeftStanding[] => (left ?? []).filter((place) => !place.neck);

/** One line for them all: the deepest, and how many more. */
export function unreachedLine(left: readonly LeftStanding[] | undefined): string | null {
  const places = unreached(left);
  if (places.length === 0) return null;
  const most = places.reduce((a, b) => (b.deep > a.deep ? b : a));
  const size = `${fmt(hundredth(most.to - most.from))} wide and ${fmt(hundredth(most.deep))} deep`;
  // A groove is named by where it begins, as the file's own warning names it.
  const where = `at ${fmt(hundredth(most.groove ? most.from : (most.from + most.to) / 2))} mm, ${size}`;
  const line = most.groove ? `Groove ${where}: too narrow for these mills.` : `Material left ${where}: these mills do not reach it.`;
  return places.length > 1 ? `${line} And ${places.length - 1} more.` : line;
}

/** The slowest cut in the file's own numbers where its note gives them, else as a share of the row's feed. */
export function slowestWords(built: Pick<Built, "notes" | "slowest">): string | null {
  for (const note of built.notes) {
    const found = /slowest cut passes ".*" at ([\d.]+) mm\/min, [\d.]+ % of its feed of ([\d.]+)\./.exec(note);
    if (found) return `${found[1]} mm a minute, the row asks ${found[2]}`;
  }
  return typeof built.slowest === "number" ? `${fmt(Math.round(built.slowest * 1000) / 10)} % of the row's feed` : null;
}

// The pictures: the part from the side, the chuck to the left, the bar along x and the radius up and down.

export const VIEW = { width: 360, height: 170, middle: 78, chuck: 22, right: 350, tall: 56 };

export interface Frame {
  /** The picture's x of a place along the bar, mm from the jaws' tips. */
  x: (along: number) => number;
  /** Back from a picture's x to mm along the bar. */
  along: (x: number) => number;
  /** How far from the middle a radius is drawn. */
  out: (radius: number) => number;
  /** From where to where along the bar is drawn. */
  from: number;
  to: number;
}

/** What of the bar is drawn: from the jaws' tips, or from `low` where the part begins before, to a little past the part, or to `high` past it. */
export function frameOf(outline: Pick<TurnedOutline, "low" | "length" | "bar">, low: number = outline.low, high: number = outline.low + outline.length): Frame {
  const from = Math.min(0, low);
  const end = outline.low + outline.length;
  const to = Math.max(end, high, Math.min(outline.bar.length, end + Math.max(2, outline.length * 0.1)));
  const scale = (VIEW.right - VIEW.chuck) / Math.max(to - from, 0.001);
  const reaches = Math.max(outline.bar.reaches, 0.001);
  return {
    x: (along) => VIEW.chuck + (along - from) * scale,
    along: (x) => from + (x - VIEW.chuck) / scale,
    out: (radius) => (radius / reaches) * VIEW.tall,
    from,
    to,
  };
}

/** The part's outline as the points of a polygon: over the axis and, the same, under it. */
export function partPoints(outline: Pick<TurnedOutline, "low" | "points">, frame: Frame): string {
  const at = (side: 1 | -1) => ([place, radius]: [number, number]) => `${round(frame.x(outline.low + place))},${round(VIEW.middle - side * frame.out(radius))}`;
  return [...outline.points.map(at(1)), ...[...outline.points].reverse().map(at(-1))].join(" ");
}

const round = (n: number) => Math.round(n * 10) / 10;
