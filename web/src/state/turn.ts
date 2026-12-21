// The turn over of the material as a step: making one, its words, the headings of the sides in the list and the picture of what
// the turn does. Nothing here knows of the window, so that it can be tried without one. Which side a step is cut from is the
// core's to say (`stepSides`); this only shows it.

import type { Material, Step, StepSide, Task, TurnAxis, TurnStep } from "../core/types";
import { after as afterLie, changeOfTask, inverse as inverseLie, movesKey, overAbout, turnFields, type Rot } from "../model/lie";
import { newId, fmt, isByHand } from "./model";
import { originShort, type Origin } from "./origin";

/** What a new turn is called. */
export const TURN_NAME = "Turn over";

/** True for the turn over of the material, a step done by hand that has no file, no tools and no inlay. */
export function isTurn(task: Task): task is TurnStep {
  // A step the page builds in a test may have no task yet: it is no turn.
  return task?.type === "turn";
}

/**
 * Whether the menu offers Duplicate: not for a step done by hand. A copy of a turn right below it would turn the material back and
 * move every step under it to another side; a second turn is added with the button.
 */
export function canDuplicate(task: Task): boolean {
  return !isByHand(task);
}

/** The letter of the line a move is about, as the screen writes it. */
export function aboutLetter(about: TurnAxis): "X" | "Y" | "Z" {
  return about === "x" ? "X" : about === "z" ? "Z" : "Y";
}

/** "about Y": where a turn is said in a line. */
export function aboutWords(about: TurnAxis): string {
  return `about ${aboutLetter(about)}`;
}

/** A new turn over, about Y unless said, by the name no step has yet: "Turn over", "Turn over 2". It has the stock's material, as a glue-up has its owner's. */
export function turnStep(existing: Step[], about: TurnAxis = "y", material: Material = "hardwood"): Step {
  return turnStepOf(existing, { about, angle: 180 }, material);
}

/** A new turn with the fields said (`turnFields`), by the name no step has yet. */
export function turnStepOf(existing: Step[], fields: Pick<TurnStep, "about" | "angle" | "moves">, material: Material = "hardwood"): Step {
  let name = TURN_NAME;
  for (let n = 2; existing.some((j) => j.name === name); n++) name = `${TURN_NAME} ${n}`;
  return { id: newId(), name, material, regionIds: [], task: { type: "turn", ...fields } };
}

/** A new turn that makes the change of lie `change`, written as its fewest moves. */
export const turnStepFor = (existing: Step[], change: Rot, material: Material = "hardwood"): Step => turnStepOf(existing, turnFields(change), material);

/** The same step turned over about the other line, or the one said: a turn over by 180, whatever it was. */
export function turnedAbout(step: Step, about: TurnAxis): Step {
  return isTurn(step.task) ? { ...step, task: { type: "turn", about, angle: 180 } } : step;
}

/** Which two edges of the plate swap places: the one marked before the turn, and where it is after it. For a turn over about X or Y. */
export function turnEdges(about: TurnAxis): { from: "left" | "back"; to: "right" | "front" } {
  return about === "y" ? { from: "left", to: "right" } : { from: "back", to: "front" };
}

/** The sentence the files' header uses for a turn over, said without the core: the edge that was at one side is now at the other. */
export function turnSentenceFallback(about: TurnAxis): string {
  const { from, to } = turnEdges(about);
  return `Turned over ${aboutWords(about)}: the ${from} edge is now ${to === "right" ? "on the right" : "at the front"}.`;
}

/**
 * The sentence for a turn: the core's own where it can be taken, which is for the first turn of the list, whose lie is this turn
 * alone (a later turn's lie says what all of them do together). Else the plain one for the line.
 */
export function turnSentence(about: TurnAxis, side: StepSide | undefined): string {
  const said = side?.lie ?? null;
  if (side && side.side === 2 && said && said.toLowerCase().startsWith(`turned over ${aboutWords(about).toLowerCase()}`)) {
    return `${said.charAt(0).toUpperCase()}${said.slice(1)}${said.endsWith(".") ? "" : "."}`;
  }
  return turnSentenceFallback(about);
}

/**
 * The words of a turn step, whatever it is. A turn over about X or Y by 180 from a lie that keeps the edges along X and Y says what it
 * always said (`turnSentence`). Any other, and a turn over from a lie that does not keep them, is said in the core's own words, each move
 * one after the other (`StepSide.moves`). Null where the core has not said it: nothing is made up.
 */
export function turnSaid(task: TurnStep, side: StepSide | undefined): string | null {
  const over = overAbout(task);
  if (over && (!side || keepsEdges(before(task, side)))) return turnSentence(over, side);
  const moves = side?.moves ?? [];
  return moves.length > 0 ? moves.map((m) => m.words).join(" ") : (side?.ends ?? null);
}

/** How the material lay before a turn step, from how the core says it lies after it. */
function before(task: TurnStep, side: StepSide): Rot {
  return afterLie(side.rotation, inverseLie(changeOfTask(task)));
}

/** Whether a lie keeps every edge along X and Y where it lay or turns it end for end: no quarter turn about any axis. */
const keepsEdges = (lie: Rot): boolean => lie[0][0] !== 0 && lie[2][2] !== 0;

/** What a turn's panel says of the origin after it: where it is, on the material as it then lies. */
export function originAfterTurn(origin: Origin): string {
  return `${originShort(origin)}, on the material as it then lies`;
}

/** What a turn's panel says of depths after it: shown only where the origin's Z0 is on the top face. Null where it is on the bed. */
export function depthsAfterTurn(origin: Origin, thickness: number): string | null {
  return origin.z === "top" ? `count on the material being ${fmt(thickness)} mm thick` : null;
}

/** The facts a turn's panel lists, each a short line: what it is called, and its words. */
export function turnFacts(origin: Origin, thickness: number): { label: string; text: string }[] {
  const depths = depthsAfterTurn(origin, thickness);
  return [
    { label: "Done", text: "by hand, with no file" },
    { label: "Origin after it", text: originAfterTurn(origin) },
    ...(depths ? [{ label: "Depths after it", text: depths }] : []),
  ];
}

// ---- The sides in the list

/** What stands over a stretch of the list: the side, how the material lies, and where the origin is. Short facts, one each. */
export interface SideHeading {
  side: number;
  /** "Side 2": the core's number. */
  name: string;
  /** "as laid down", or the turn in words: "turned over about Y". */
  lie: string;
  /** Where the origin is, as `originShort` says it. */
  origin: string;
}

/** How the material lies, for a heading: the core's words up to the colon, else "as laid down" for the first lie. */
export function lieWords(lie: string | null): string {
  if (!lie) return "as laid down";
  const head = lie.split(":")[0].trim();
  return head === "" ? "as laid down" : head;
}

/**
 * A text that changes when what the sides depend on does: the steps' order, which are turns and about what, and which are
 * suppressed. Empty for a list with no turn, whose every step is on side 1 and which needs no call to the core.
 */
export function sidesKey(steps: Step[]): string {
  if (!steps.some((s) => isTurn(s.task))) return "";
  return steps.map((s) => `${s.id}${isTurn(s.task) ? `:${movesKey(s.task)}` : ""}${s.suppressed ? "!" : ""}`).join("|");
}

/**
 * The heading to show over each step of the list, in its order: null for a step that has none. A list has headings when a turn
 * counts in it (the core's `stretch`). A turn stays in the side it ends, so the heading of the next side comes after it. A step
 * the sides do not know yet, as one just added, is taken to lie as the one above it, until the core has said.
 */
export function sideHeadings(steps: Step[], sides: StepSide[], origin: string): (SideHeading | null)[] {
  return walkSides(steps, sides, origin).heads;
}

/**
 * The heading of the side a turn at the end of the list begins, to show after the last step with nothing under it; null where
 * the last step is not a turn that counts.
 */
export function tailHeading(steps: Step[], sides: StepSide[], origin: string): SideHeading | null {
  return walkSides(steps, sides, origin).tail;
}

function walkSides(steps: Step[], sides: StepSide[], origin: string): { heads: (SideHeading | null)[]; tail: SideHeading | null } {
  if (!sides.some((s) => s.stretch > 0)) return { heads: steps.map(() => null), tail: null };
  const by = new Map(sides.map((s) => [s.stepId, s]));
  let before: StepSide | undefined;
  let shown = 0;
  const heads = steps.map((step) => {
    const said = by.get(step.id) ?? before ?? sides[0];
    const ends = isTurn(step.task) && said.stretch > (before?.stretch ?? 0);
    const side = ends ? said.side - 1 : said.side;
    // A turn stays in the side it ends, so it lies as the step above it did, whatever the heading above it said.
    const own = ends ? (before?.lie ?? null) : said.lie;
    before = said;
    if (side === shown) return null;
    shown = side;
    return { side, name: `Side ${side}`, lie: lieWords(own), origin };
  });
  // A turn last in the list begins a side nothing is in yet.
  const last = before;
  const tail = last && last.side !== shown ? { side: last.side, name: `Side ${last.side}`, lie: lieWords(last.lie), origin } : null;
  return { heads, tail };
}

/** The line over the drawing while a step on another side than the first is open; null for side 1. */
export function drawnFromNote(side: number): string | null {
  return side > 1 ? `Drawn as seen from side 1. This step cuts from side ${side}.` : null;
}

/** The side a step is cut from, 1 where the core has not said. */
export function sideOf(sides: StepSide[], stepId: string): number {
  return sides.find((s) => s.stepId === stepId)?.side ?? 1;
}

// ---- The picture of the turn

/** A segment, the ends in the picture's own units. */
export interface Seg {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

/** The plate drawn once: where it is, its size, the edge that is marked, and where the origin is. */
export interface PlateDrawn {
  x: number;
  y: number;
  w: number;
  h: number;
  mark: Seg;
  origin: { x: number; y: number };
}

/** Both plates of the picture, the line the turn is about, and the arrow between them. */
export interface TurnDrawn {
  view: { w: number; h: number };
  before: PlateDrawn;
  after: PlateDrawn;
  axis: Seg & { letter: "X" | "Y"; lx: number; ly: number };
  arrow: { y: number; x1: number; x2: number };
}

const VIEW = { w: 360, h: 112 };
const BOX = { w: 126, h: 64 };
const LEFT = { before: 12, after: 222 };
const TOP = 26;
/** How far in from a corner the marked edge starts and ends. */
const INSET = 3;

/**
 * The picture of a turn: the plate seen from above before it and after, the same edge marked on both. The plate is drawn in the
 * proportions of the stock, as large as the picture's box allows. The origin stays bottom left, as the material lies; the line
 * the turn is about runs through the middle of the first plate. A stock with no size (zero or less) is drawn 2 to 1.
 */
export function turnDrawn(about: TurnAxis, stockWidth: number, stockHeight: number): TurnDrawn {
  const [sw, sh] = stockWidth > 0 && stockHeight > 0 ? [stockWidth, stockHeight] : [2, 1];
  const scale = Math.min(BOX.w / sw, BOX.h / sh);
  const [w, h] = [sw * scale, sh * scale];
  const plate = (x: number, after: boolean): PlateDrawn => {
    const mark: Seg =
      about === "y"
        ? (() => {
            const mx = after ? x + w : x;
            return { x1: mx, y1: TOP + INSET, x2: mx, y2: TOP + h - INSET };
          })()
        : (() => {
            const my = after ? TOP + h : TOP;
            return { x1: x + INSET, y1: my, x2: x + w - INSET, y2: my };
          })();
    return { x, y: TOP, w, h, mark, origin: { x, y: TOP + h } };
  };
  const x1 = LEFT.before;
  const axis =
    about === "y"
      ? { x1: x1 + w / 2, y1: 6, x2: x1 + w / 2, y2: TOP + h + 12, letter: "Y" as const, lx: x1 + w / 2 + 6, ly: 15 }
      : { x1: 2, y1: TOP + h / 2, x2: x1 + w + 12, y2: TOP + h / 2, letter: "X" as const, lx: x1 + w + 4, ly: TOP + h / 2 - 5 };
  return { view: VIEW, before: plate(x1, false), after: plate(LEFT.after, true), axis, arrow: { y: TOP + h / 2, x1: x1 + w + 22, x2: x1 + w + 62 } };
}
