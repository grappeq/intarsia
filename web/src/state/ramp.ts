// Ramp angles by material: which angle each file of a step goes down at, and
// the project's copies of the library's angles. Pure: no React, no storage.

import type { Material, MaterialInfo, Part, Project, Setup, Step, ToolLists } from "../core/types";
import { isBuiltInMaterial, materialLabel, partName, partsOf, stepMaterial } from "./model";

/** The most a ramp angle may be, degrees: as a setup's own. */
export const MOST_RAMP_ANGLE = 45;

/** The angle a file ramps at: the material's own under `rampByMaterial` when it has one, else the setup's. */
export function rampFor(setup: Setup, material: Material, angles: Record<Material, number> | undefined): number {
  if (!setup.rampByMaterial) return setup.rampAngle;
  const own = angles?.[material];
  return typeof own === "number" ? own : setup.rampAngle;
}

export interface FileRamp {
  part: Part;
  /** "pocket", "plug", "insert", or the operation's own name. */
  name: string;
  material: Material;
  angle: number;
}

/** The angle each file of a step ramps at, from the project's copies of the library's angles. */
export function stepRamps(step: Step, project: Project, setup: Setup): FileRamp[] {
  return partsOf(step).map((part) => {
    const material = stepMaterial(step, project, part);
    return { part, name: partName(part, step), material, angle: rampFor(setup, material, project.rampAngles) };
  });
}

const fmtAngle = (n: number) => `${Math.round(n * 100) / 100}°`;

/** The angles of a step in one short line: "Pocket in Oak 8°, plug in Brass 2°". */
export function rampLine(step: Step, project: Project, setup: Setup, lists: ToolLists): string {
  const items = stepRamps(step, project, setup).map((r) => `${r.name} in ${materialLabel(r.material, lists)} ${fmtAngle(r.angle)}`);
  const line = items.join(", ");
  return line.charAt(0).toUpperCase() + line.slice(1);
}

/** The materials a project cuts: the stock's, and each inlay's own wood. */
export function cutMaterials(project: Project): Material[] {
  const out = new Set<Material>([project.base.material]);
  for (const step of project.steps) for (const part of partsOf(step)) out.add(stepMaterial(step, project, part));
  return [...out];
}

/**
 * The project's copies of the library's ramp angles, for the materials it cuts:
 * the library's angle wins while it has one; with none, the project's copy stays
 * (a file opens as it was made); but a material whose angle the library had in
 * `before` and has no more was cleared on purpose, and its copy goes.
 * Copies of materials the project no longer cuts go. An empty map is `undefined`.
 * Returns `project.rampAngles` itself when nothing changed.
 */
export function rampSnapshots(project: Project, lists: ToolLists, before?: ToolLists): Record<Material, number> | undefined {
  const out: Record<Material, number> = {};
  const angle = (l: ToolLists | undefined, m: Material) => l?.materials?.find((i) => i.key === m)?.rampAngle;
  for (const material of cutMaterials(project).sort()) {
    const own = angle(lists, material);
    const kept = project.rampAngles?.[material];
    if (typeof own === "number") out[material] = own;
    else if (typeof kept === "number" && typeof angle(before, material) !== "number") out[material] = kept;
  }
  const had = project.rampAngles;
  const same = Object.keys(out).length === Object.keys(had ?? {}).length && Object.entries(out).every(([k, v]) => had?.[k] === v);
  if (same) return had;
  return Object.keys(out).length > 0 ? out : undefined;
}

/** A ramp angle as typed: a plain decimal from 0 to 45 (comma as the point); blank is none (`null`); anything else is `"bad"`. */
export function parseRampAngle(text: string): number | null | "bad" {
  const t = text.trim().replace(",", ".");
  if (t === "") return null;
  if (!/^(\d+(\.\d+)?|\.\d+)$/.test(t)) return "bad";
  const n = Number(t);
  return n >= 0 && n <= MOST_RAMP_ANGLE ? n : "bad";
}

/** The library's own materials with one's ramp angle set, or taken away with `undefined`. A built-in material is listed once it has an angle, and left out again once it has nothing but its key. */
export function withRampAngle(own: MaterialInfo[], key: Material, angle: number | undefined): MaterialInfo[] {
  const has = own.some((m) => m.key === key);
  const next = has ? own.map((m) => (m.key === key ? { ...m, rampAngle: angle } : m)) : angle === undefined ? own : [...own, { key, rampAngle: angle }];
  return next
    .map((m) => (m.rampAngle === undefined ? omitRamp(m) : m))
    .filter((m) => !(isBuiltInMaterial(m.key) && Object.keys(m).length === 1));
}

function omitRamp(m: MaterialInfo): MaterialInfo {
  const { rampAngle: _gone, ...rest } = m;
  return rest;
}
