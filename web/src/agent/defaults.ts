// What a change to a setup comes to, setting by setting, and how the page's question to the user says it: for the commands that
// read and set the toolpath defaults and the project's setup (commands.ts). Free of the window.

import type { Setup } from "../core/types";

/** A setting as the Toolpath defaults page names it. One the page has no name for here is said by its key. */
const LABELS: Record<string, string> = {
  safeHeight: "Travel height",
  plungeClearance: "Plunge from",
  rampAngle: "Ramp angle",
  rampByMaterial: "Ramp angle by material",
  helix: "Helix where there is room",
  finishAllowance: "Left for a finishing pass",
  tabWidth: "Tab width",
  tabSpacing: "Tab spacing",
  tabThickness: "Tab thickness",
  throughCut: "Cut past the bottom",
  cutOutBorder: "Board around a cut-out plug",
  insertFitExtra: "Sharp corners: extra depth",
};

/** One setting that a change makes different. */
export interface SetupDifference {
  key: string;
  from: unknown;
  to: unknown;
}

/** The settings that differ between two setups, whatever settings a setup has, in the order the later one holds them. */
export function setupDifferences(before: Setup, after: Setup): SetupDifference[] {
  const a = before as unknown as Record<string, unknown>;
  const b = after as unknown as Record<string, unknown>;
  return [...new Set([...Object.keys(b), ...Object.keys(a)])]
    .filter((key) => a[key] !== b[key])
    .map((key) => ({ key, from: a[key], to: b[key] }));
}

/** Only the settings named, out of a setup: what a command answers as `before` and `after`. */
export function settingsOf(setup: Setup, keys: readonly string[]): Record<string, unknown> {
  const all = setup as unknown as Record<string, unknown>;
  // `helix` is left out of a setup while it is off: answered as false, so that a change of it has both its sides.
  return Object.fromEntries(keys.map((key) => [key, key === "helix" ? all[key] === true : all[key]]));
}

function shown(value: unknown, unit: string): string {
  if (value === undefined) return "none";
  if (typeof value === "boolean") return value ? "on" : "off";
  if (typeof value !== "number") return String(value);
  return unit.startsWith("degrees") ? `${value}°` : unit ? `${value} ${unit}` : `${value}`;
}

/** A switch a setup leaves out while it is off, as `helix` is, is off: told by the other side being on or off. */
function switched(value: unknown, other: unknown): unknown {
  return value === undefined && typeof other === "boolean" ? false : value;
}

/** The lines the user reads before allowing a change: one for each setting, by its name on the page, from what it is to what it would be. */
export function differencesSaid(differences: readonly SetupDifference[], unitOf: (key: string) => string): string {
  return differences
    .map(({ key, from, to }) => `${LABELS[key] ?? key}: ${shown(switched(from, to), unitOf(key))} → ${shown(switched(to, from), unitOf(key))}`)
    .join("\n");
}
