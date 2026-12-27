// Whether the text of a made file is given out, and why not, asked by every way of the page that saves it; and the line a file of a
// bar on the 4th axis has under its name. Free of the window.

import type { Built, StepSide } from "../core/types";

/**
 * Why this file is not given out, in the core's own line, or null where it is. A file with a line has its text empty: it is never
 * saved, and nothing is recorded as made of it.
 */
export function whyNotGiven(built: Built): string | null {
  return built.notGivenOut ?? null;
}

/**
 * The core's lines a file on the 4th axis is held by: a cut while the bar turns, which it holds none by while its lock is lifted, and a file that turns no A. A call that makes a
 * file to be saved refuses in such a line, so there is no `Built` to ask.
 */
export const HELD_LINES: readonly string[] = [
  "Not given out: a cut while the bar turns has not been tried on this machine.",
  "None of its steps finds anything to cut: there is no file to run.",
];

/** Whether a file is held back rather than failed: the made one by its own line, one refused to be made by a line of `HELD_LINES`. */
export function isHeld(built: Built | null, errors: readonly string[]): boolean {
  return built ? whyNotGiven(built) !== null : errors.some((line) => HELD_LINES.includes(line));
}

/** Saves those of `files` that are given out, with `save`, and gives the ones saved. */
export function saveGiven<F extends Built>(files: readonly F[], save: (name: string, text: string, type: string) => void): F[] {
  const given = files.filter((file) => whyNotGiven(file) === null);
  for (const file of given) save(file.fileName, file.gcode, "text/plain");
  return given;
}

/** The core's lines of the files that are not given out, each once. */
export function notGivenLines(files: readonly Built[]): string[] {
  return [...new Set(files.flatMap((file) => whyNotGiven(file) ?? []))];
}

/** Saves the files that are given out, and gives the steps cut by those saved: what is to be recorded as made. */
export function takeFiles(outs: readonly { built: Built | null; cuts: readonly { stepId: string }[] }[], save: (name: string, text: string, type: string) => void): string[] {
  const taken = outs.filter((out) => out.built && saveGiven([out.built], save).length > 0);
  return [...new Set(taken.flatMap((out) => out.cuts.map((cut) => cut.stepId)))];
}

function listed(parts: string[]): string {
  return parts.length < 2 ? parts.join("") : `${parts.slice(0, -1).join(", ")} and ${parts[parts.length - 1]}`;
}

/**
 * "Sides 1 to 3 · turns to 90° and 180° · 2 tools": of a file of a bar on the axis. `sides` are those of the steps it cuts, in the
 * order they are cut; the bar begins at 0, and each change of its angle is a turn.
 */
export function axisFileSummary(sides: readonly (Pick<StepSide, "side" | "angle"> | undefined)[], tools: number): string {
  const numbers = [...new Set(sides.flatMap((s) => (s ? [s.side] : [])))].sort((a, b) => a - b);
  const turns: number[] = [];
  let at = 0;
  for (const side of sides) {
    if (side?.angle === undefined || side.angle === at) continue;
    at = side.angle;
    turns.push(at);
  }
  const out: string[] = [];
  if (numbers.length === 1) out.push(`Side ${numbers[0]}`);
  else if (numbers.length > 2 && numbers[numbers.length - 1] - numbers[0] === numbers.length - 1) out.push(`Sides ${numbers[0]} to ${numbers[numbers.length - 1]}`);
  else if (numbers.length > 1) out.push(`Sides ${listed(numbers.map(String))}`);
  if (turns.length > 0) out.push(`${turns.length === 1 ? "turn" : "turns"} to ${listed(turns.map((t) => `${t}°`))}`);
  out.push(`${tools} tool${tools === 1 ? "" : "s"}`);
  return out.join(" · ");
}
