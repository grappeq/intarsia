// What a made file's card says of it: the line on its simulation, and its
// board, time and tools in one line.

import type { Built, BuildStats, Project, StepSide } from "../core/types";
import { isSlantAngle, saidOfStep } from "../model/slant";
import { barAngle } from "../state/axisTurn";

/**
 * The line and its style, when the simulation found no problems. A file
 * with something to check is not said to be all clear: the checks are
 * listed under the line. Routine notes leave it all clear. `alone`: the step
 * was simulated by itself, and what stands before it in the list was not.
 */
export function cleanStatus(checks: number, alone = false): { className: string; text: string } {
  if (checks === 0) return { className: "ok", text: `Simulated without problems${alone ? ", this step alone" : ""}.` };
  return { className: "status-line to-check", text: `▲ ${checks} thing${checks === 1 ? "" : "s"} to check. The simulation${alone ? " of this step alone" : ""} found no problems.` };
}

/**
 * What a file's card lists to check: its own warnings, then what its
 * simulation found, each once. `checks` may be missing, from a core older
 * than the field.
 */
export function fileChecks(warnings: string[], checks?: string[]): string[] {
  const out = [...warnings];
  for (const check of checks ?? []) if (!out.includes(check)) out.push(check);
  return out;
}

export function formatMinutes(minutes: number): string {
  if (minutes < 1) return "under a minute";
  const whole = Math.round(minutes);
  if (whole < 60) return `${whole} min`;
  return `${Math.floor(whole / 60)} h ${whole % 60} min`;
}

/** A time as said in a sentence: "about 5 min", but "under a minute". */
export function aboutTime(minutes: number): string {
  return minutes < 1 ? "under a minute" : `about ${formatMinutes(minutes)}`;
}

/**
 * Whether the time of a file that holds steps of these kinds is to be said to be an estimate: one that finishes to the model,
 * whose many short moves the machine slows down on by an amount not yet measured.
 */
export const timeIsEstimate = (types: readonly string[]): boolean => types.includes("finish");

/** What follows such a time. */
export const ESTIMATE = ", an estimate";

/**
 * The stock a single step's file is said to be cut from: the built one, but at a slant the size the core says of the step's side
 * (`said`, from `stepSides`), as the list's heading has it, and without one the bar's own sizes.
 */
export function cardStock(project: Pick<Project, "steps" | "design" | "base">, stepId: string, built: Built["stock"], said?: Pick<StepSide, "face" | "angle" | "size">): Built["stock"] {
  const at = project.steps.findIndex((step) => step.id === stepId);
  const { design, base } = project;
  if (base.held !== "axis" || !design || at < 0 || !isSlantAngle(barAngle(project.steps, at + 1))) return built;
  const side = saidOfStep(said);
  // An answer for an earlier angle is none.
  if (side.size && side.angle === barAngle(project.steps, at + 1)) return { ...built, width: tenth(side.size[0]), height: tenth(side.size[1]), thickness: tenth(side.size[2]) };
  return { ...built, width: design.width * design.scale, height: design.height * design.scale, thickness: base.thickness };
}

/** A size of a bar at a slant, to a tenth, as the headings say it. */
const tenth = (v: number) => Math.round(v * 10) / 10;

/** A length to two decimals, without trailing zeros. */
const two = (v: number) => String(Math.round(v * 100) / 100);

/**
 * The board, the time and the tools, as one line: `80 × 40 × 5 mm · about
 * 3 min, plus loading the tool · T1 Ø3 drill`. With more than one tool,
 * each is given its time; a file that cuts past the board's bottom says how far.
 */
export function fileFacts(stock: Built["stock"], stats: BuildStats, roundBar = false, estimate = false): string {
  const changes = stats.toolChanges === 1 ? "loading the tool" : `${stats.toolChanges} tool changes`;
  const said = estimate ? ESTIMATE + "," : ",";
  const time =
    stats.toolChangeMinutes > 0
      ? `${aboutTime(stats.minutes + stats.toolChangeMinutes)}${said} with ${changes}`
      : `${aboutTime(stats.minutes)}${said} plus ${changes}`;
  const many = stats.perTool.length > 1;
  const tools = stats.perTool.map((t) => `T${t.number} ${t.name}${many ? ` (${formatMinutes(t.minutes)})` : ""}`).join(", ");
  const through = stock.through > 0 ? `cuts ${two(stock.through)} mm past the bottom` : "";
  const size = roundBar ? `${two(stock.width)} mm long, ${two(stock.thickness)} mm across` : `${two(stock.width)} × ${two(stock.height)} × ${two(stock.thickness)} mm`;
  return [size, time, tools, through].filter(Boolean).join(" · ");
}
