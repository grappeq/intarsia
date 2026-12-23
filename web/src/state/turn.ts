// The turn over of the material as a step: making one, its words, the headings of the sides in the list and the picture of what
// the turn does. Nothing here knows of the window, so that it can be tried without one. Which side a step is cut from is the
// core's to say (`stepSides`); this only shows it.

import type { BarShape, Material, Step, StepSide, Task, TurnAxis, TurnStep } from "../core/types";
import { axisHeading } from "./axisList";
import { movesKey, overAbout, turnFields, type Rot } from "../model/lie";
import { axisTurnWords, isAxisTurn } from "./axisTurn";
import { turnLies } from "./turnLies";
import { newId, isByHand } from "./model";
import { lieOf } from "../model/lying";
import { headingSize, lieHeading, onEdge } from "./sideWords";
import { saidOfStep } from "../model/slant";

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
  return isTurn(step.task) && !isAxisTurn(step.task) ? { ...step, task: { type: "turn", about, angle: 180 } } : step;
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
export function turnSaid(task: TurnStep, side: StepSide | undefined, suppressed = false): string | null {
  // The core's moves are words to a hand: of a turn the machine makes, only where it ends up is said.
  if (isAxisTurn(task)) return side?.ends ?? axisTurnWords(task.to);
  const over = overAbout(task);
  const lies = side ? turnLies(task, side, suppressed) : null;
  if (over && (!side || !lies || keepsEdges(lies.before))) return turnSentence(over, side);
  const moves = side?.moves ?? [];
  return moves.length > 0 ? moves.map((m) => m.words).join(" ") : (side?.ends ?? null);
}

/** Whether a lie keeps every edge along X and Y where it lay or turns it end for end: no quarter turn about any axis. */
const keepsEdges = (lie: Rot): boolean => lie[0][0] !== 0 && lie[2][2] !== 0;

// ---- The sides in the list

/** What stands over a stretch of the list: the side, how the material lies, and where the origin is. Short facts, one each. */
export interface SideHeading {
  side: number;
  /** "Side 2": the core's number. */
  name: string;
  /** "as laid down", or the turn in words: "turned over about Y". */
  lie: string;
  /** For a side on an edge: its size as it lies, "110 × 10, 70 tall"; null for any other side. */
  size: string | null;
  /** Where the origin is, as `originShort` says it. On the 4th axis said over side 1 alone, and empty after it. */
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

/** A side as the headings read it: on the 4th axis with the bar's shape, which the core's side does not say (`useStepSides`). */
export type SideShown = StepSide & { bar?: BarShape };

/**
 * The heading to show over each step of the list, in its order: null for a step that has none. A list has headings when a turn
 * counts in it (the core's `stretch`). A turn stays in the side it ends, so the heading of the next side comes after it. A step
 * the sides do not know yet, as one just added, is taken to lie as the one above it, until the core has said.
 */
export function sideHeadings(steps: Step[], sides: SideShown[], origin: string, stock?: Stock): (SideHeading | null)[] {
  return walkSides(steps, sides, origin, stock).heads;
}

/**
 * The heading of the side a turn at the end of the list begins, to show after the last step with nothing under it; null where
 * the last step is not a turn that counts.
 */
export function tailHeading(steps: Step[], sides: SideShown[], origin: string, stock?: Stock): SideHeading | null {
  return walkSides(steps, sides, origin, stock).tail;
}

/** The heading of a side: its number, how the material lies, for an edge how large it is as it lies, and where the origin is. */
function headingOf(side: number, of: SideShown | undefined, origin: string, stock?: Stock, bar?: BarShape): SideHeading {
  // On the 4th axis the core gives each step its angle. Side 1, of which it may have no step, is at 0.
  if (bar !== undefined) return { side, name: `Side ${side}`, ...axisHeading(side, of?.angle ?? 0, bar, stock, saidOfStep(of).size) };
  const edge = onEdge(of);
  return { side, name: `Side ${side}`, lie: lieHeading(of?.lie ?? null, edge), size: headingSize(of, of ? lieOf(of.rotation) : null, stock), origin };
}

/** The stock's size as it first lay: width, depth, thickness, mm. */
type Stock = readonly [number, number, number];

function walkSides(steps: Step[], sides: SideShown[], origin: string, stock?: Stock): { heads: (SideHeading | null)[]; tail: SideHeading | null } {
  if (!sides.some((s) => s.stretch > 0)) return { heads: steps.map(() => null), tail: null };
  const by = new Map(sides.map((s) => [s.stepId, s]));
  const bar = sides.some((s) => s.angle !== undefined) ? (sides[0].bar ?? "rectangular") : undefined;
  let before: SideShown | undefined;
  let shown = 0;
  const heads = steps.map((step) => {
    const said = by.get(step.id) ?? before ?? sides[0];
    const ends = isTurn(step.task) && said.stretch > (before?.stretch ?? 0);
    const side = ends ? said.side - 1 : said.side;
    // A turn stays in the side it ends, so it lies as the step above it did, whatever the heading above it said.
    const ownSide = ends ? before : said;
    before = said;
    if (side === shown) return null;
    shown = side;
    return headingOf(side, ownSide, origin, stock, bar);
  });
  // A turn last in the list begins a side nothing is in yet.
  const last = before;
  const tail = last && last.side !== shown ? headingOf(last.side, last, origin, stock, bar) : null;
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
