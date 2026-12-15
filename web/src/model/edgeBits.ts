// Which bits of the tool list cut a part's edge, for the row of a chamfer
// tied to the model, before a file is made: judged as the core judges them
// when it builds the step (`chamfer_tied` in build/chamfer.rs, `validate` in
// tools.rs), so that the two say the same. Free of the window and the
// core, so that it can be tested.

import type { EdgeShape, Material, Project, Step, Tool } from "../core/types";
import { DEFAULT_TIP_CLEARANCE, fmt } from "../state/model";
import type { FitWords } from "./cuts";

const deg = (value: number) => fmt(Math.round(value * 10) / 10);
const mm = (value: number) => fmt(Math.round(value * 100) / 100);

/** How far a V-bit's half-angle may be from a bevel's angle off upright, degrees, as the core lets it. */
export const ANGLE_WITHIN = 0.5;
/** How far a corner-rounding bit's radius may be from a rounding's, mm, as the core lets it. */
export const RADIUS_WITHIN = 0.05;

/**
 * Whether a tool cuts an edge as the core takes it: a V-bit with a tip angle whose half is the bevel's angle off upright (one
 * without a tip angle the core refuses), or a corner-rounding bit of its radius.
 */
export function cutsEdge(tool: Tool, edge: EdgeShape): boolean {
  if (edge.angle !== undefined) return tool.kind === "v_bit" && tool.tipAngle !== undefined && Math.abs(tool.tipAngle / 2 - edge.angle) <= ANGLE_WITHIN;
  if (edge.radius !== undefined) return tool.kind === "corner_round" && Math.abs((tool.cornerRadius ?? 0) - edge.radius) <= RADIUS_WITHIN;
  return false;
}

/** Whether a tool has a row to cut `material` with, as the core asks of the bit it is to run. */
export const hasRowFor = (tool: Tool, material: Material): boolean => tool.cutting.some((row) => row.material === material);

/**
 * The step's bit as the core will see it when it builds the step: the project's copy of it, else the tool list's. Undefined for
 * none chosen, or one that is in neither.
 */
export function chosenBit(toolId: string | null, project: Pick<Project, "tools">, tools: readonly Tool[]): Tool | undefined {
  if (toolId === null) return undefined;
  return project.tools.find((t) => t.id === toolId) ?? tools.find((t) => t.id === toolId);
}

/** How a chamfer's bit shapes a part's plain edge, which has no bevel or rounding of its own: bevelled at an angle off upright, or rounded to a radius. */
export type PlainCut = { bevel: number } | { round: number };

/**
 * How the step's bit, `toolId`, shapes a plain edge, as the core has it (`plain_cut` in heights.rs): a corner-rounding bit with a
 * radius rounds it to that radius; a V-bit bevels it at half its tip angle (90° where it has none); no bit, or another, at 45°.
 */
export function plainCutOf(toolId: string | null, project: Pick<Project, "tools">, tools: readonly Tool[]): PlainCut {
  const bit = chosenBit(toolId, project, tools);
  if (bit?.kind === "corner_round" && (bit.cornerRadius ?? 0) > 0) return { round: bit.cornerRadius! };
  if (bit?.kind === "v_bit") return { bevel: (bit.tipAngle ?? 90) / 2 };
  return { bevel: 45 };
}

/** The bit an edge needs, in a few words: "V-bit of 60°", "bit of r 2". */
const needed = (edge: EdgeShape) => (edge.angle !== undefined ? `V-bit of ${deg(2 * edge.angle)}°` : `bit of r ${mm(edge.radius!)}`);

/** What a bit cuts, for a sentence. */
function cutBy(tool: Tool): string {
  if (tool.kind === "v_bit") return tool.tipAngle === undefined ? "nothing the core can tell, having no tip angle" : `a bevel of ${deg(tool.tipAngle / 2)}° off upright`;
  if (tool.kind === "corner_round") return `a rounding of ${mm(tool.cornerRadius ?? 0)} mm`;
  return "no edge";
}

/**
 * What a row of an edge says of the bits that cut it, or nothing where all is well. Where the tool list, `tools`, has no bit that
 * cuts it, "no V-bit of 60°" or "no bit of r 2"; where it has one but none with a row for the stock's `material`, so; where the
 * step's bit, `chosen`, as the core sees it (`chosenBit`), does not cut it and one of the list with such a row does, which one.
 * Each with its sentence. Nothing for an edge that is neither a bevel nor a rounding, as a plain edge, which any V-bit bevels and any
 * corner-rounding bit rounds; and nothing more while no bit is chosen.
 */
export function edgeFit(edge: EdgeShape | undefined, tools: readonly Tool[], chosen: Tool | null | undefined, material: Material): FitWords | null {
  if (!edge || (edge.angle === undefined && edge.radius === undefined)) return null;
  if (chosen && cutsEdge(chosen, edge)) return null;
  const fitting = tools.filter((tool) => cutsEdge(tool, edge));
  const usable = fitting.filter((tool) => hasRowFor(tool, material));
  const what = edge.angle !== undefined ? `this bevel, ${deg(edge.angle)}° off upright,` : `this edge, rounded to a radius of ${mm(edge.radius!)} mm,`;
  const kind = edge.angle !== undefined ? `a V-bit of ${deg(2 * edge.angle)}°` : `a corner-rounding bit of ${mm(edge.radius!)} mm`;
  if (fitting.length === 0) return { text: `no ${needed(edge)}`, title: `The tool list has no bit that cuts ${what} which takes ${kind}: add one, or the step cannot be generated.` };
  if (usable.length === 0) {
    const names = fitting.map((tool) => `"${tool.name}"`).join(", ");
    return { text: `no ${needed(edge)} for ${material}`, title: `${names} of the tool list ${fitting.length === 1 ? "cuts" : "cut"} ${what.replace(/,$/, "")}, but ${fitting.length === 1 ? "has" : "have"} no cutting settings for ${material}: add them in the tool list.` };
  }
  if (!chosen) return null;
  const names = usable.map((tool) => `"${tool.name}"`);
  return {
    text: `use "${usable[0].name}"`,
    title: `The step's bit, "${chosen.name}", cuts ${cutBy(chosen)}, not ${what.replace(/,$/, "")}: ${names.length === 1 ? `${names[0]} of the tool list does` : `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]} of the tool list do`}.`,
  };
}

/** By tool id, how wide a bevel each V-bit cuts from one track at a step's tip clearance, mm, as the core works it out. */
export type OneTrackWidths = ReadonlyMap<string, number>;

/**
 * What the core is to be asked to name a V-bit in a chamfer's notes: the V-bits of the tool list and the project's tools, the list's
 * first, of the step's bit's angle and not the bit itself, with a plain row for the stock's material; and the step's tip clearance.
 * The core alone says how wide a bit bevels from one track (`oneTrackWidths`, `one_track_width` in ops/chamfer.rs). Null for a step
 * that is no chamfer, whose bit is no V-bit, or where no bit could be named.
 */
export function oneTrackAsk(step: Pick<Step, "task">, project: Pick<Project, "tools" | "base">, tools: readonly Tool[]): { tools: Tool[]; tipClearance: number } | null {
  if (step.task.type !== "chamfer") return null;
  const bit = chosenBit(step.task.toolId, project, tools);
  if (!bit || bit.kind !== "v_bit") return null;
  const angle = bit.tipAngle ?? 90;
  const every = [...tools, ...project.tools.filter((t) => !tools.some((own) => own.id === t.id))];
  const could = every
    .filter((t) => t.kind === "v_bit" && t.id !== bit.id && Math.abs((t.tipAngle ?? 90) - angle) < 0.5)
    .filter((t) => t.cutting.some((row) => row.material === project.base.material && !row.profile));
  return could.length > 0 ? { tools: could, tipClearance: step.task.tipClearance ?? DEFAULT_TIP_CLEARANCE } : null;
}

/** The core's widths, given in the order of the tools asked of, by tool id; a tool it gives none for is left out. */
export function widthsById(tools: readonly Tool[], widths: readonly (number | null)[]): Map<string, number> {
  const out = new Map<string, number>();
  tools.forEach((tool, i) => {
    const width = widths[i];
    if (typeof width === "number" && Number.isFinite(width)) out.set(tool.id, width);
  });
  return out;
}

/** How the core is asked how wide each tool bevels from one track: `oneTrackWidths`. */
export type AskWidths = (tools: Tool[], tipClearance: number) => Promise<(number | null)[]>;

/** The one-track widths of each chamfer among `stepIds`, by step id, as the core gives them; a step it fails on, or that asks nothing, has none. */
export async function oneTrackWidthsOf(stepIds: readonly string[], project: Pick<Project, "tools" | "base" | "steps">, tools: readonly Tool[], ask: AskWidths): Promise<Map<string, OneTrackWidths>> {
  const out = new Map<string, OneTrackWidths>();
  for (const id of new Set(stepIds)) {
    const step = project.steps.find((j) => j.id === id);
    const asked = step && oneTrackAsk(step, project, tools);
    if (!asked) continue;
    try {
      out.set(id, widthsById(asked.tools, await ask(asked.tools, asked.tipClearance)));
    } catch {
      // Not named: the notes stay as the core wrote them.
    }
  }
  return out;
}

/** What the core says of a bevel cut in layers: the bit, how wide the bevel is, and what follows, which may name a bit. */
const LAYERS = /^("(.+)" bevels [\d.]+ mm from one track, so (?:a|this) ([\d.]+) mm bevel is cut in \d+ layers, \d+ times (?:round each outline|along each edge)\.)(.*)$/;
/** The sentence of the core's that names a bit that would cut it from one track. */
const NAMED = / "(?:[^"]|"(?! would cut))*" would cut it from one track\./;

/**
 * A chamfer's notes, with the V-bit named that would cut a bevel the core says is cut in layers from one track: the narrowest of the
 * bits `oneTrackAsk` gives that bevels that wide from one track by `widths`, the core's (`oneTrackWidthsOf`), as the core would name
 * it (`one_track_bit` in build/chamfer.rs). The core knows only the tools the project carries, which are those its steps use, so it may name
 * none, or a wider one than the list has. Its own naming stays where none of these fits, as at a width it rounded in the note, and
 * while the widths are not known. The notes as they are for any other step.
 */
export function withOneTrackBit(notes: readonly string[], step: Pick<Step, "task">, project: Pick<Project, "tools" | "base">, tools: readonly Tool[], widths: OneTrackWidths | undefined): string[] {
  const asked = widths && oneTrackAsk(step, project, tools);
  if (!asked || step.task.type !== "chamfer") return [...notes];
  const bit = chosenBit(step.task.toolId, project, tools)!;
  return notes.map((note) => {
    const said = LAYERS.exec(note);
    if (!said || said[2] !== bit.name) return note;
    const width = Number(said[3]);
    const fits = asked.tools.filter((t) => width <= (widths.get(t.id) ?? -Infinity)).sort((a, b) => a.diameter - b.diameter);
    if (fits.length === 0) return note;
    return `${said[1]}${said[4].replace(NAMED, "")} "${fits[0].name}" would cut it from one track.`;
  });
}
