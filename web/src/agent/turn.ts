// The turn over of the material, as an agent asks for it and is told of it: the step's input checked in plain words, the sides each
// step is cut from, and the underside seen from below. Nothing here knows of the window or of the commands' own helpers, so that
// commands.ts takes only the few lines that join it. Which side a step is cut from is the core's to say (`stepSides`); this only
// carries it into the answers.

import { core } from "../core/client";
import type { Project, Step, StepSide, TurnStep } from "../core/types";
import { aboutWords, isTurn, sidesKey, turnStep } from "../state/turn";

/** What an input is refused for, in words: the same text goes in the command's `invalid_input` error. */
type Refusal = string | null;

/** What the settings note of the turn says, for step_settings. */
export const TURN_NOTES: Record<string, string> = {
  about:
    "The line the material is turned about: \"y\" swaps left and right (the left edge is then on the right), \"x\" swaps front and back. The page's Turn over button adds it about Y.",
  angle: "Degrees. 180 is the only turn by hand: the material is turned over.",
};

/** What a turn is, for step_settings. */
export const TURN_WHAT =
  "The material is turned over by hand, with no file and no tool, between two steps, as a glue-up is: the steps after it are cut from the next side (Side 2, and Side 3 after a second turn), and the files before and after it are separate. A shape drawn keeps its place in the material and is cut from the side that is up. Takes no shapes, no tools and no setup.";

/** The keys of step_add and step_update that a turn takes besides its task. */
const TAKEN_ADDED = new Set(["type", "name", "task", "after"]);
const TAKEN_UPDATED = new Set(["id", "name", "task", "suppressed"]);

const NO_SHAPES = "A turn over is done by hand: it has no shapes. Leave shapeIds out.";

/** What in a turn's task is refused: only `about` ("x" or "y") and `angle` (180) are its settings. */
export function turnTaskRefused(task: Record<string, unknown> | undefined): Refusal {
  if (task === undefined) return null;
  for (const key of Object.keys(task)) {
    if (key !== "about" && key !== "angle")
      return `task.${key} is not a setting of a turn over. It has: about, angle.`;
  }
  if (task.about !== undefined && task.about !== "x" && task.about !== "y")
    return `A turn over is about "x" or "y": ${JSON.stringify(task.about)} is neither. "y" swaps left and right, "x" swaps front and back.`;
  if (task.angle !== undefined && task.angle !== 180)
    return `A turn over is by 180 degrees only: ${JSON.stringify(task.angle)} is not. Leave angle out, or give 180.`;
  return null;
}

/** Why the input of step_add for a turn is refused, or null. */
export function turnAddRefused(input: Record<string, any>): Refusal {
  if (input.shapeIds !== undefined) return NO_SHAPES;
  if (input.forInlay !== undefined) return "A turn over is not for an inlay: leave forInlay out.";
  if (input.setup !== undefined) return "A turn over has no setup settings: it is done by hand.";
  for (const key of ["material", "color", "levels"]) if (input[key] !== undefined) return `A turn over has no ${key}: it is done by hand, with no tool and no inlay.`;
  const other = Object.keys(input).find((key) => !TAKEN_ADDED.has(key));
  if (other) return `${other} is not for a turn over. It takes name, after and task (about, angle).`;
  return turnTaskRefused(input.task);
}

/** Why the input of step_update for a turn is refused, or null. */
export function turnUpdateRefused(input: Record<string, any>): Refusal {
  if (input.shapeIds !== undefined) return NO_SHAPES;
  if (input.setup !== undefined) return "A turn over has no setup settings: it is done by hand.";
  for (const key of ["material", "color", "levels"]) if (input[key] !== undefined) return `A turn over has no ${key}: it is done by hand, with no tool and no inlay.`;
  const other = Object.keys(input).find((key) => !TAKEN_UPDATED.has(key));
  if (other) return `${other} is not for a turn over. It takes name, suppressed and task (about, angle).`;
  if (input.task === null || (input.task !== undefined && typeof input.task !== "object")) return "task must be an object: { about, angle }.";
  return turnTaskRefused(input.task);
}

/**
 * The turn step_add makes: what the page's Turn over button makes (`turnStep`), about Y unless the task names the line, and named as
 * the input says. The caller has run `turnAddRefused`.
 */
export function newTurn(input: Record<string, any>, existing: Step[]): Step {
  const step = turnStep(existing, (input.task?.about as TurnStep["about"] | undefined) ?? "y");
  return typeof input.name === "string" && input.name.trim() !== "" ? { ...step, name: input.name } : step;
}

// ---- The sides each step is cut from

/** True where a turn counts in the list: before it every step is cut from side 1 and nothing is said of sides. */
export function hasTurnCounted(sides: StepSide[]): boolean {
  return sides.some((s) => s.stretch > 0);
}

/**
 * The sides of the project's steps, as the core says them, or none for a list with no turn (the core is not asked then). A core that
 * cannot say gives `error` in words and no sides: the answers go on without them.
 */
export async function sidesFor(project: Project): Promise<{ sides: StepSide[]; error?: string }> {
  if (sidesKey(project.steps) === "") return { sides: [] };
  try {
    // Without the drawing, which the sides do not read.
    return { sides: await core.call("stepSides", { ...project, design: null }) };
  } catch (e) {
    return { sides: [], error: e instanceof Error ? e.message : String(e) };
  }
}

/** "Side 2": the name the page gives a side. */
export const sideName = (side: number) => `Side ${side}`;

/** What is said of the side a step is cut from: nothing for a list with no turn; else the number and the name. A turn also says itself. */
export function sideSaid(step: Step, sides: StepSide[]): { side?: number; sideName?: string; turn?: string } {
  if (!hasTurnCounted(sides)) return {};
  const said = sides.find((s) => s.stepId === step.id);
  if (!said) return {};
  return {
    side: said.side,
    sideName: sideName(said.side),
    ...(isTurn(step.task) ? { turn: said.turn ?? `turned over ${aboutWords(step.task.about)}` } : {}),
  };
}

/** A step's description with its side, where the list has a turn. */
export function withSide<D extends { id: string }>(described: D, steps: Step[], sides: StepSide[]): D {
  const step = steps.find((s) => s.id === described.id);
  return step ? { ...described, ...sideSaid(step, sides) } : described;
}

/** How the material lies on each side of the list, from the core: the side's number and name and its lie against how it first lay. */
export function sidesOfList(sides: StepSide[]): { side: number; name: string; lie: string }[] | undefined {
  if (!hasTurnCounted(sides)) return undefined;
  const seen = new Map<number, string>();
  for (const s of sides) if (!seen.has(s.side)) seen.set(s.side, s.lie ?? "as laid down");
  // A side a turn begins is first told by that turn's own words: the lie of the step after it is the same.
  return [...seen.entries()].map(([side, lie]) => ({ side, name: sideName(side), lie }));
}

/** The turn over that stands before a step, in words: the nearest turn above it that counts. Null before the first. */
function turnBefore(steps: Step[], sides: StepSide[], at: number): string | null {
  const by = new Map(sides.map((s) => [s.stepId, s]));
  for (let j = at - 1; j >= 0; j--) {
    const said = by.get(steps[j].id);
    const task = steps[j].task;
    if (!said || !isTurn(task)) continue;
    const before = j > 0 ? (by.get(steps[j - 1].id)?.stretch ?? 0) : 0;
    if (said.stretch > before) return said.turn ?? `turned over ${aboutWords(task.about)}`;
  }
  return null;
}

/**
 * For the file of some steps: the side it is cut from, the turn before it in words and how the material lies, as the core says them.
 * Nothing for a list with no turn. The side of the first of the steps is the file's: a turn stands between files.
 */
export function fileSide(steps: Step[], sides: StepSide[], stepIds: readonly string[]): { side?: number; sideName?: string; turnBefore?: string; lie?: string } {
  if (!hasTurnCounted(sides) || stepIds.length === 0) return {};
  const at = steps.findIndex((s) => s.id === stepIds[0]);
  const said = sides.find((s) => s.stepId === stepIds[0]);
  if (at < 0 || !said) return {};
  const turn = turnBefore(steps, sides, at);
  return {
    side: said.side,
    sideName: sideName(said.side),
    ...(turn ? { turnBefore: turn } : {}),
    ...(said.lie ? { lie: said.lie } : {}),
  };
}

/** The turns of the list that count, each with the sides it stands between: what gcode_export says besides its files. */
export function turnsBetween(steps: Step[], sides: StepSide[]): { id: string; name: string; turn: string; from: string; to: string }[] | undefined {
  if (!hasTurnCounted(sides)) return undefined;
  const by = new Map(sides.map((s) => [s.stepId, s]));
  const out: { id: string; name: string; turn: string; from: string; to: string }[] = [];
  steps.forEach((step, j) => {
    const said = by.get(step.id);
    if (!said || !isTurn(step.task)) return;
    const before = j > 0 ? (by.get(steps[j - 1].id)?.stretch ?? 0) : 0;
    if (said.stretch <= before) return;
    out.push({ id: step.id, name: step.name, turn: said.turn ?? `turned over ${aboutWords(step.task.about)}`, from: sideName(said.side - 1), to: sideName(said.side) });
  });
  return out;
}

// ---- The stock seen from below

/** What stock_render's `from` takes. */
export type From = "above" | "below";

/**
 * The picture's heights for the underside of the stock after `at` steps, drawn as the top is: 0 where the face is uncut, down to
 * -(how far it was cut) where it was. `underside` is the face now down as the core gives it, in the stock's Z (0 the top, the
 * thickness down to the bed), from the worker's snapshot, as a field the snapshot may or may not carry yet. The picture is seen
 * from below, so left and right are as one sees them looking up. Null where there is no underside (before the first turn, or a
 * worker that does not give it), with the reason in words.
 */
export function belowHeights(
  snapshot: unknown,
  nx: number,
  ny: number,
  thickness: number,
): { heights: Float32Array } | { why: string } {
  const under = (snapshot as { underside?: ArrayLike<number> } | undefined)?.underside;
  if (!under) return { why: "The underside is not available: this page's core does not give it with the stock yet. Look from above." };
  if (under.length === 0) return { why: "There is no underside to look at: the list has no turn over by this point (at), so the stock has been cut from one side only." };
  if (under.length !== nx * ny) return { why: "The underside is not available: its grid does not match the stock's." };
  const heights = new Float32Array(nx * ny);
  for (let y = 0; y < ny; y++)
    for (let x = 0; x < nx; x++) {
      const u = under[y * nx + x];
      // The cut from the other side: how far the underside stands up from the bed; NaN stays NaN and is drawn as uncut.
      heights[y * nx + (nx - 1 - x)] = Number.isFinite(u) ? 0 - (thickness + u) : 0;
    }
  return { heights };
}
