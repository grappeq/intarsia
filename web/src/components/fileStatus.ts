// What a made file's card says of it: the line on its simulation, and its
// board, time and tools in one line.

import type { Built, BuildStats, Project } from "../core/types";
import { isSlantAngle } from "../model/slant";
import { barAngle } from "../state/axisTurn";

/**
 * The line and its style, when the simulation found no problems. A file
 * with something to check is not said to be all clear: the checks are
 * listed under the line. Routine notes leave it all clear.
 */
export function cleanStatus(checks: number): { className: string; text: string } {
  if (checks === 0) return { className: "ok", text: "Simulated without problems." };
  return { className: "status-line to-check", text: `▲ ${checks} thing${checks === 1 ? "" : "s"} to check. The simulation found no problems.` };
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
 * The stock a single step's file is said to be cut from: the built one, but at a slant the bar's own sizes, since the built ones are
 * then of the box round the bar as it lies.
 */
export function cardStock(project: Pick<Project, "steps" | "design" | "base">, stepId: string, built: Built["stock"]): Built["stock"] {
  const at = project.steps.findIndex((step) => step.id === stepId);
  const { design, base } = project;
  if (base.held !== "axis" || !design || at < 0 || !isSlantAngle(barAngle(project.steps, at + 1))) return built;
  return { ...built, width: design.width * design.scale, height: design.height * design.scale, thickness: base.thickness };
}

/** A length to two decimals, without trailing zeros. */
const two = (v: number) => String(Math.round(v * 100) / 100);

/**
 * The board, the time and the tools, as one line: `80 × 40 × 5 mm · about
 * 3 min, plus loading the tool · T1 Ø3 drill`. With more than one tool,
 * each is given its time; a file that cuts past the board's bottom says how far.
 */
export function fileFacts(stock: Built["stock"], stats: BuildStats, roundBar = false): string {
  const changes = stats.toolChanges === 1 ? "loading the tool" : `${stats.toolChanges} tool changes`;
  const time =
    stats.toolChangeMinutes > 0
      ? `${aboutTime(stats.minutes + stats.toolChangeMinutes)}, with ${changes}`
      : `${aboutTime(stats.minutes)}, plus ${changes}`;
  const many = stats.perTool.length > 1;
  const tools = stats.perTool.map((t) => `T${t.number} ${t.name}${many ? ` (${formatMinutes(t.minutes)})` : ""}`).join(", ");
  const through = stock.through > 0 ? `cuts ${two(stock.through)} mm past the bottom` : "";
  const size = roundBar ? `${two(stock.width)} mm long, ${two(stock.thickness)} mm across` : `${two(stock.width)} × ${two(stock.height)} × ${two(stock.thickness)} mm`;
  return [size, time, tools, through].filter(Boolean).join(" · ");
}
