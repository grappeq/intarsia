// Ramp angles by material: which angle each file of a step goes down at, and
// the project's copies of the library's angles. Pure: no React, no storage.

import coreValues from "../core/core-values.json";
import type { Material, MaterialInfo, Part, Project, Setup, Step, ToolLists } from "../core/types";
import { isBuiltInMaterial, materialLabel, partName, partsOf, stepMaterial } from "./model";

/** The built-in ramp angle of each material that has one, degrees, by key: the core's table, which the library never holds. */
export const DEFAULT_RAMP_ANGLES: Readonly<Record<Material, number>> = coreValues.rampAngles.defaults;

/** The built-in ramp angle of a material, or undefined for one of the user's own. */
export function defaultRampAngle(material: Material): number | undefined {
  return Object.hasOwn(DEFAULT_RAMP_ANGLES, material) ? DEFAULT_RAMP_ANGLES[material] : undefined;
}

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

/** The materials a project cuts: the stock's, and each inlay's own material. */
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
 * In a project made with the built-in angles (`rampDefaults`), a material with
 * no copy then has its built-in angle, so that it is the copy that is cut by,
 * and a built-in table that changes later changes no project already made.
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
    else if (project.rampDefaults) {
      const built = defaultRampAngle(material);
      if (built !== undefined) out[material] = built;
    }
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

/** A material's ramp angle as the user set it in the library, or undefined for none. */
export function libraryRampAngle(lists: ToolLists, key: Material): number | undefined {
  return lists.materials?.find((m) => m.key === key)?.rampAngle;
}

/** The ramp angle a material has in the library: the user's own, else the built-in one; `own` tells which. Undefined for a material of the user's with none. */
export function rampAngleOf(lists: ToolLists, key: Material): { angle: number; own: boolean } | undefined {
  const own = libraryRampAngle(lists, key);
  if (own !== undefined) return { angle: own, own: true };
  const built = defaultRampAngle(key);
  return built === undefined ? undefined : { angle: built, own: false };
}

/** The library's own materials with each angle in `angles` set, or taken away with `null`: `withRampAngle` for many at once. */
export function withRampAngles(own: MaterialInfo[], angles: Record<Material, number | null>): MaterialInfo[] {
  return Object.entries(angles).reduce((list, [key, angle]) => withRampAngle(list, key, angle ?? undefined), own);
}

/** Whether setting a material's ramp angle to `next` (a number, or `null`/`undefined` for none) changes what the library holds, where it holds `own` (the user's own angle, `undefined` for none). A number is the user's own even where it equals the built-in one, so it changes nothing only where the own angle is already that number; taking the angle away changes nothing only where there is no own angle. The Ramp column and `material_ramp_set` both go by this. */
export function rampAngleChanged(own: number | undefined, next: number | null | undefined): boolean {
  return (next ?? undefined) !== own;
}
