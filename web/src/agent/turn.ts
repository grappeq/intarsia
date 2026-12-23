// The turn over of the material, as an agent asks for it and is told of it: the step's input checked in plain words, the sides each
// step is cut from, and the underside seen from below. Nothing here knows of the window or of the commands' own helpers, so that
// commands.ts takes only the few lines that join it. Which side a step is cut from is the core's to say (`stepSides`); this only
// carries it into the answers.

import { core } from "../core/client";
import type { BarShape, Built, BuiltTab, Project, Step, StepSide, StockTimeline } from "../core/types";
import { drawnLieOfStep, tabsOfFile, type Board } from "../state/lieFrame";
import { stockColor } from "../state/model";
import { isTurn, sidesKey, turnStepOf } from "../state/turn";
import { turnInWords } from "../state/turnLine";
import { snapshotGrid } from "../model/snapshotGrid";
import { faceShort, sizeLying } from "../model/lie";
import { sizeOfStock } from "../model/lyingAt";
import { hasSlantTurn, isSlantAngle, sizeSaid } from "../model/slant";
import { reliefPng } from "./render";
import { axisLieWords } from "../state/axisList";
import { lieBefore, turnFieldsOf, turnTaskRefused } from "./turnTask";
import { newAxisTurn } from "../state/axis";
import { barAngle, nextQuarter } from "../state/axisTurn";

const r3 = (n: number) => Math.round(n * 1000) / 1000;

/** What an input is refused for, in words: the same text goes in the command's `invalid_input` error. */
type Refusal = string | null;

/** What the settings note of the turn says, for step_settings. */
export const TURN_NOTES: Record<string, string> = {
  about: "One move: the line the material is turned about, \"x\", \"y\" or \"z\". 180 about \"y\" turns it over left to right (the default), 180 about \"x\" front to back; 90 or 270 about \"x\" or \"y\" stands it on an edge, about \"z\" spins it on the bed.",
  angle: "One move: degrees, 90, 180 (the default) or 270, right-handed about the machine's axis as the material lies when it is made.",
  moves: "Moves in order instead of about and angle: [{ about, angle }, ...], each as the material lies when it is made. Written as its fewest moves, as the page writes it.",
  up: "The way the material is to lie, instead of moves: the face that is up, as the material first lay (top, bottom, front, back, left, right). Given with front.",
  front: "The face that is at the front, as the material first lay. It meets the face up at an edge, so not the same face nor the opposite one.",
  to: "On the 4th axis, and there only: the angle the bar is turned to, degrees from how it first lay, any angle (one that is not 0, 90, 180 or 270 is a slant, where less is built). The machine makes the turn in the file.",
  face: "Give the face to bring up as the direction it looks out to in the material as it first lay, [x, y, z] (x along the bar from the chuck, y to the back, z up), as the normal of a flat of a part as placed. The core says the angle; a face that leans along the bar is refused with the nearest angle and how far off it stays.",
};

/** What a turn is, for step_settings. */
export const TURN_WHAT =
  "The material is turned by hand to another way it can lie (any of the 24: turned over, stood on an edge, spun on the bed), with no file and no tool, between two steps, as a glue-up is: the steps after it are cut from the next side (Side 2, and Side 3 after a second turn), and the files before and after it are separate. Give it as about and angle (one move), as moves in order, or as up and front (the faces, as the material first lay, that are to be up and at the front): it is written as its fewest moves, as the page writes it, and the answer says where the material ends up. A shape drawn keeps its place in the material and is cut from the side that is up; with an edge up a drawn shape waits, as a glue-up, a sawing off and an inlay are refused there. Takes no shapes, no tools and no setup. On the 4th axis a turn is not by hand: give task.to, the angle the bar is turned to, and the machine makes it inside the file.";
  "The material is turned over by hand, with no file and no tool, between two steps, as a glue-up is: the steps after it are cut from the next side (Side 2, and Side 3 after a second turn), and the files before and after it are separate. A shape drawn keeps its place in the material and is cut from the side that is up. Takes no shapes, no tools and no setup.";

/** The keys of step_add and step_update that a turn takes besides its task. */
const TAKEN_ADDED = new Set(["type", "name", "task", "after"]);
const TAKEN_UPDATED = new Set(["id", "name", "task", "suppressed"]);

/** What a turn is called in a refusal, and why it has no tools: on the bed it is by hand, on the axis the machine makes it. */
const turnSubject = (axis: boolean) => (axis ? ["A turn on the 4th axis", "the machine makes it in the file"] : ["A turn over", "it is done by hand"]);
const noShapes = (axis: boolean) => `${turnSubject(axis)[0]} is done ${axis ? "by the machine in the file" : "by hand"}: it has no shapes. Leave shapeIds out.`;
const takenTask = (axis: boolean) => (axis ? "to or face" : "about, angle, moves, up, front");

/** Why the input of step_add for a turn is refused, or null. */
export function turnAddRefused(input: Record<string, any>, axis = false): Refusal {
  const [turn, why] = turnSubject(axis);
  if (input.shapeIds !== undefined) return noShapes(axis);
  if (input.forInlay !== undefined) return `${turn} is not for an inlay: leave forInlay out.`;
  if (input.setup !== undefined) return `${turn} has no setup settings: ${why}.`;
  for (const key of ["material", "color", "levels"]) if (input[key] !== undefined) return `${turn} has no ${key}: ${why}, with no tool and no inlay.`;
  const other = Object.keys(input).find((key) => !TAKEN_ADDED.has(key));
  if (other) return `${other} is not for ${axis ? "a turn on the 4th axis" : "a turn over"}. It takes name, after and task (${takenTask(axis)}).`;
  return turnTaskRefused(input.task, axis);
}

/** Why the input of step_update for a turn is refused, or null. */
export function turnUpdateRefused(input: Record<string, any>, axis = false): Refusal {
  const [turn, why] = turnSubject(axis);
  if (input.shapeIds !== undefined) return noShapes(axis);
  if (input.setup !== undefined) return `${turn} has no setup settings: ${why}.`;
  for (const key of ["material", "color", "levels"]) if (input[key] !== undefined) return `${turn} has no ${key}: ${why}, with no tool and no inlay.`;
  const other = Object.keys(input).find((key) => !TAKEN_UPDATED.has(key));
  if (other) return `${other} is not for ${axis ? "a turn on the 4th axis" : "a turn over"}. It takes name, suppressed and task (${takenTask(axis)}).`;
  if (input.task === null || (input.task !== undefined && typeof input.task !== "object")) return axis ? "task must be an object: { to } or { face }." : "task must be an object: { about, angle }, { moves }, or { up, front }.";
  return turnTaskRefused(input.task, axis);
}

/** Whether a task names the way of a turn by hand. */
const byHandForm = (task: Record<string, any> | undefined) => ["about", "angle", "moves", "up", "front"].some((key) => task?.[key] !== undefined);

/**
 * The turn step_add makes: what the page's Turn button makes (`turnStepOf`), written as its fewest moves, about Y by 180 unless the task
 * says otherwise, and named as the input says. It stands after `after`, else at the end: how the material lies before it, for a task
 * that gives the way it is to lie, is the turns above that place. On the axis it is the page's turn there, to `task.to`, else to the next
 * quarter from where the bar is at that place; a turn by hand asked there is made as such, for the core to refuse. The caller has run
 * `turnAddRefused`.
 */
export function newTurn(input: Record<string, any>, existing: Step[], material?: Step["material"], after?: string, axis = false): Step {
  const at = after === undefined ? existing.length : existing.findIndex((s) => s.id === after) + 1;
  const made =
    axis && !byHandForm(input.task)
      ? { ...newAxisTurn(existing, material), task: { type: "turn" as const, ...turnFieldsOf({ to: input.task?.to ?? nextQuarter(barAngle(existing, at)) }, lieBefore(existing, at)) } }
      : turnStepOf(existing, turnFieldsOf(input.task, lieBefore(existing, at)), material);
  return typeof input.name === "string" && input.name.trim() !== "" ? { ...made, name: input.name } : made;
}

/** A turn changed by step_update: the task replaces the turn, never merged into it, so that about and moves are never both written. */
export function updatedTurn(was: Step, steps: Step[], task: Record<string, any>): Step {
  if (was.task.type === "turn" && was.task.to !== undefined && task.to === undefined && !byHandForm(task)) return was;
  const index = steps.findIndex((s) => s.id === was.id);
  const fields = turnFieldsOf(task, lieBefore(steps, index));
  return { ...was, task: { type: "turn", ...fields } };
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
export async function sidesFor(project: Project): Promise<SidesSaid> {
  if (sidesKey(project.steps) === "") return { sides: [] };
  try {
    // Without the drawing, which the sides do not read, but for the size as the bar lies at a slant: the core works it out from it.
    const sides = await core.call("stepSides", hasSlantTurn(project) ? project : { ...project, design: null });
    // On the axis the words of how the bar lies hang on its shape, which the core's sides do not say.
    return { sides: project.base.held === "axis" ? sides.map((s) => ({ ...s, bar: project.base.bar ?? "rectangular" })) : sides };
  } catch (e) {
    return { sides: [], error: e instanceof Error ? e.message : String(e) };
  }
}

/** What the core said of the sides: them, or in words why it could not. */
export interface SidesSaid {
  sides: StepSide[];
  error?: string;
}

/** For an answer made without asking the core: nothing is known of how the material lies, and a list with a turn is told so. */
export const UNASKED: SidesSaid = { sides: [], error: "the sides were not asked for in this answer" };

/**
 * What every answer that leaves the side lines out says when the core could not tell the sides: the reason, once, in the same field
 * (`sidesError`) as project_get has always said it. The side lines and the places that depend on how the material lies are then left
 * out of the answer, and nothing of them is guessed.
 */
export function sidesError(said: SidesSaid): { sidesError?: string } {
  return said.error ? { sidesError: said.error } : {};
}

/**
 * The tabs a build leaves, in the drawing's frame, as the shapes are: a step after a turn is built from the material as it lies, and
 * its places are taken back. Undefined where they cannot be told: the core could not say how the material lies, or it lies in a way
 * with an edge up. A list with no turn needs nothing asked.
 */
function drawnTabs(steps: Step[], said: SidesSaid, stepId: string, board: Board, tabs: BuiltTab[]): BuiltTab[] | undefined {
  if (sidesKey(steps) === "") return tabs;
  if (said.error) return undefined;
  const lie = drawnLieOfStep(said.sides, stepId);
  return lie ? tabsOfFile(lie, board, tabs) : undefined;
}

/** A tab a file leaves, as an agent is told of it: its middle, mm on the drawing, and whether it was placed. */
export const builtTab = (tab: BuiltTab) => ({ x: r3(tab.at[0]), y: r3(tab.at[1]), placed: tab.placed });

/** A build's tabs as step_build says them, in the drawing's frame: none where the core could not say how the material lies. */
export function tabsOfBuilt(built: Built, said: SidesSaid, stepId: string, steps: Step[]) {
  const tabs = built.tabs ? drawnTabs(steps, said, stepId, built.stock, built.tabs) : undefined;
  return tabs ? { tabs: tabs.map(builtTab) } : {};
}

/** The tabs of a step's files, each with its part, in the drawing's frame; each by the board its own file is cut on. */
export function tabsAsDrawn(
  steps: Step[],
  said: SidesSaid,
  stepId: string,
  boardOf: (part: "pocket" | "plug") => Board,
  tabs: { part: "pocket" | "plug"; tab: BuiltTab }[],
): { part: "pocket" | "plug"; tab: BuiltTab }[] | undefined {
  const out: { part: "pocket" | "plug"; tab: BuiltTab }[] = [];
  for (const { part, tab } of tabs) {
    const back = drawnTabs(steps, said, stepId, boardOf(part), [tab]);
    if (!back) return undefined;
    out.push({ part, tab: back[0] });
  }
  return out;
}

/** "Side 2": the name the page gives a side. */
export const sideName = (side: number) => `Side ${side}`;

/** How the material lies where a step is cut, as the core says it: the face up and at the front as the material first lay, how large it lies, and the lie in words. */
export interface LieSaid {
  up?: string;
  front?: string;
  size?: { width: number; depth: number; thickness: number };
  lie?: string;
}

/** The stock's size as it first lay, width, depth and thickness, for what lies in another way: from the project. */
export const stockSizeOf = (project: Pick<Project, "design" | "base">): [number, number, number] | undefined =>
  project.design ? [...sizeOfStock(project.design, project.base.thickness)] as [number, number, number] : undefined;

/** What the core says of how the material lies at a step, with the size as it lies worked out from the stock's (the core is asked without the drawing). */
export function lieSaid(said: StepSide, stock?: readonly [number, number, number]): LieSaid {
  const slant = said.face === null;
  // At a slant the size is the core's own where it has all of it, and nothing is said else.
  const size = slant ? sizeSaid(said.size) : stock && Array.isArray(said.rotation) && said.rotation.length === 3 ? sizeLying(said.rotation, stock as [number, number, number]) : null;
  // A bar on the axis: the angle, and the face up as the list's headings say it. A round bar has no faces.
  const { angle, bar } = said as AxisSide;
  const round = angle !== undefined && bar === "round";
  const up = said.up ?? said.face;
  return {
    ...(round || !up ? {} : { up }),
    ...(said.front && !round ? { front: said.front } : {}),
    ...(size ? { size: { width: r3(size[0]), depth: r3(size[1]), thickness: r3(size[2]) } } : {}),
    lie: lieWords(said),
  };
}

/** A side as `sidesFor` gives it on the axis. */
type AxisSide = StepSide & { bar?: BarShape };

/** How the material lies, in words: the core's, and of a bar on the axis the angle, since the core's words there are the bed's. */
function lieWords(said: AxisSide): string {
  if (said.angle === undefined) return said.lie ?? "as laid down";
  // At a slant the core's words name the faces either side, of a rectangular bar.
  if (isSlantAngle(said.angle)) return said.lie ?? `turned to ${said.angle}°`;
  // The heading's own words for the face, asked as of a later side: of side 1 it says only that it lies as it first did.
  return said.bar === "round" ? `at ${said.angle}°` : `at ${said.angle}°, ${axisLieWords(2, said.angle, "rectangular")}`;
}

/**
 * What is said of the side a step is cut from: nothing for a list with no turn; else the number and the name, and how the material lies
 * there (`up`, `front`, `size`, `lie`). A turn also says itself, in the core's words: what it did, its moves one by one (`moves`) and
 * where the material ends up (`ends`).
 */
export function sideSaid(step: Step, sides: StepSide[], stock?: readonly [number, number, number]): { side?: number; sideName?: string; turn?: string; moves?: string[]; ends?: string } & LieSaid {
  if (!hasTurnCounted(sides)) return {};
  const said = sides.find((s) => s.stepId === step.id);
  if (!said) return {};
  return {
    side: said.side,
    sideName: sideName(said.side),
    ...lieSaid(said, stock),
    ...(isTurn(step.task)
      ? {
          turn: turnInWords(step.task, said),
          // Where the material ends up is said in the bed's words: left out on the axis, whose `lie` says it.
          ...(said.moves && said.moves.length > 0 && said.angle === undefined ? { moves: said.moves.map((m) => m.words) } : {}),
          ...(said.ends && said.angle === undefined ? { ends: said.ends } : {}),
        }
      : {}),
  };
}

/** A step's description with its side, where the list has a turn. */
export function withSide<D extends { id: string }>(described: D, steps: Step[], sides: StepSide[], stock?: readonly [number, number, number]): D {
  const step = steps.find((s) => s.id === described.id);
  return step ? { ...described, ...sideSaid(step, sides, stock) } : described;
}

/** How the material lies on each side of the list, from the core: the side's number and name and its lie against how it first lay. */
export function sidesOfList(sides: StepSide[]): { side: number; name: string; lie: string }[] | undefined {
  if (!hasTurnCounted(sides)) return undefined;
  const seen = new Map<number, string>();
  for (const s of sides) if (!seen.has(s.side)) seen.set(s.side, lieWords(s));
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
    if (said.stretch > before) return turnInWords(task, said);
  }
  return null;
}

/**
 * For the file of some steps: the side it is cut from, the turn before it in words and how the material lies, as the core says them.
 * Nothing for a list with no turn. The side of the first of the steps is the file's: a turn stands between files.
 */
export function fileSide(steps: Step[], sides: StepSide[], stepIds: readonly string[], stock?: readonly [number, number, number]): { side?: number; sideName?: string; turnBefore?: string; onEdge?: string } & LieSaid {
  if (!hasTurnCounted(sides) || stepIds.length === 0) return {};
  const at = steps.findIndex((s) => s.id === stepIds[0]);
  const said = sides.find((s) => s.stepId === stepIds[0]);
  if (at < 0 || !said) return {};
  // On the axis one file holds the turns: none stands before it, and the bar is not said to stand on an edge. A file of more than one
  // side has no side or lie of its own.
  if (said.angle !== undefined) {
    const by = (id: string) => sides.find((s) => s.stepId === id);
    const cut = new Set(steps.filter((s) => stepIds.includes(s.id) && !isTurn(s.task)).map((s) => by(s.id)?.side));
    return cut.size > 1 ? {} : { side: said.side, sideName: sideName(said.side), ...lieSaid(said, stock) };
  }
  const turn = turnBefore(steps, sides, at);
  return {
    side: said.side,
    sideName: sideName(said.side),
    ...(turn ? { turnBefore: turn } : {}),
    ...lieSaid(said, stock),
    // The file's name names the side, not the edge the material stands on: the header of the file and this say it.
    ...(said.up && said.up !== "top" && said.up !== "bottom" ? { onEdge: `${faceShort(said.up)} up` } : {}),
  };
}

/** The turns of the list that count, each with the sides it stands between: what gcode_export says besides its files. */
export function turnsBetween(steps: Step[], sides: StepSide[]): { id: string; name: string; turn: string; from: string; to: string }[] | undefined {
  if (!hasTurnCounted(sides) || sides.some((s) => s.angle !== undefined)) return undefined;
  const by = new Map(sides.map((s) => [s.stepId, s]));
  const out: { id: string; name: string; turn: string; from: string; to: string }[] = [];
  steps.forEach((step, j) => {
    const said = by.get(step.id);
    if (!said || !isTurn(step.task)) return;
    const before = j > 0 ? (by.get(steps[j - 1].id)?.stretch ?? 0) : 0;
    if (said.stretch <= before) return;
    out.push({ id: step.id, name: step.name, turn: turnInWords(step.task, said), from: sideName(said.side - 1), to: sideName(said.side) });
  });
  return out;
}

// ---- The stock seen from below

/** What stock_render's `from` takes. */
export type From = "above" | "below";

/**
 * The picture's heights for the underside of the stock after `at` steps, drawn as the top is: 0 where the face is uncut, down to
 * -(how far it was cut) where it was. `underside` is the face now down as the core gives it, in the stock's Z (0 the top, the
 * thickness down to the bed), from the worker's snapshot, as a field the snapshot may or may not carry yet. A cell that is open right
 * through, its top at or below its underside (`heights`, where the snapshot has them), is drawn as open. The picture is seen from
 * below, so left and right are as one sees them looking up. Null where there is no underside (before the first turn, or a worker that
 * does not give it), with the reason in words.
 */
export function belowHeights(
  snapshot: unknown,
  nx: number,
  ny: number,
  thickness: number,
  axis = false,
): { heights: Float32Array; open: number } | { why: string } {
  const { underside: under, heights: top } = (snapshot ?? {}) as { underside?: ArrayLike<number>; heights?: ArrayLike<number> };
  if (!under) return { why: "The underside is not available: this page's core does not give it with the stock yet. Look from above." };
  if (under.length === 0 && axis) return { why: "There is no underside to look at: the bar has not been turned by this point (at), so it has been cut from one side only." };
  if (under.length === 0) return { why: "There is no underside to look at: the list has no turn over by this point (at), so the stock has been cut from one side only." };
  if (under.length !== nx * ny) return { why: "The underside is not available: its grid does not match the stock's." };
  const tops = top && top.length === nx * ny ? top : null;
  const heights = new Float32Array(nx * ny);
  let open = 0;
  for (let y = 0; y < ny; y++)
    for (let x = 0; x < nx; x++) {
      const at = y * nx + x;
      const u = under[at];
      let h = Number.isFinite(u) ? 0 - (thickness + u) : 0;
      // Open right through: the top has been cut down to the underside, or below it.
      if (tops && Number.isFinite(u) && Number.isFinite(tops[at]) && tops[at] <= u) {
        h = -thickness;
        open++;
      }
      heights[y * nx + (nx - 1 - x)] = h;
    }
  return { heights, open };
}

/**
 * stock_render's picture from below, the stock after `at` steps of the timeline: the answer, or in `why` what is in the way. It shows
 * the cuts of the face now down, and the cells open right through where the snapshot gives them.
 */
export async function belowSaid(
  result: StockTimeline,
  project: Project,
  lists: Parameters<typeof stockColor>[1],
  at: number,
  width: number,
): Promise<{ why: string } | { said: Record<string, unknown> }> {
  // The snapshot's own grid and thickness: after a quarter spin or with an edge up they are not the first lie's.
  const grid = snapshotGrid(result, at);
  const seen = belowHeights(result.snapshots[at], grid.nx, grid.ny, grid.thickness, project.base.held === "axis");
  if ("why" in seen) return seen;
  const picture = reliefPng({ nx: grid.nx, ny: grid.ny, cell: result.cell, heights: seen.heights, colors: [stockColor(project, lists)], thickness: grid.thickness }, width);
  const said = await sidesFor(project);
  // The side that is up as the list stands there: the one the steps now cut from.
  const side = said.sides.find((s) => s.stepId === result.steps[Math.max(at, 1) - 1]?.stepId)?.side;
  const last = at === 0 ? undefined : project.steps.find((j) => j.id === result.steps[at - 1].stepId);
  return {
    said: {
      what: `the underside of the stock after ${at === 0 ? "none of the steps" : `"${last?.name ?? at}"`}`,
      from: "below",
      at,
      of: result.steps.length,
      ...(side ? { sideUp: side, sideUpName: sideName(side) } : {}),
      ...sidesError(said),
      shows: "the cuts of the face now down; cells open right through (cut down from the side up to the underside) are clear",
      deepest: r3(-picture.lowest),
      ...(picture.through ? { cutThrough: true } : {}),
      images: [{ mimeType: "image/png", data: picture.data, label: "From below: the face now down, as simulated, left and right as one sees them looking up; darker where it is cut further, clear where it is open right through." }],
    },
  };
}
