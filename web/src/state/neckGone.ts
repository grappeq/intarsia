// Before version 35 a lathe profile cut a neck at a held far end. Whether an older file had one that did, which the page and an agent
// say once as it opens. Read from the file's own text, before the core makes it new. Free of the window.

import type { PlacedModel } from "../core/types";
import { lengthAlong } from "../model/turnedParts";

/** The first version whose lathe profile cuts no neck. */
const NO_NECK = 35;

/** A profile's end within this of the part's takes it, mm. */
const AT_END = 0.05;

type OldBase = { held?: unknown; farEnd?: unknown; tailstock?: unknown; inFarChuck?: unknown };
type OldStep = { suppressed?: unknown; task?: { type?: unknown; faces?: unknown; model?: unknown; to?: unknown } };
type OldModel = Partial<PlacedModel>;

/** Whether something held the bar's far end: as version 32 says it, or before. */
const wasHeld = (base: OldBase): boolean => (base.farEnd ?? null) !== null || base.tailstock === true || (base.inFarChuck ?? null) !== null;

/** Whether the step cut a neck: a lathe profile all round, not suppressed, that goes to the part's far end. */
function cutNeck(step: OldStep, models: readonly OldModel[]): boolean {
  const { task, suppressed } = step;
  if (suppressed === true || task?.type !== "lathe" || (task.faces ?? null) !== null) return false;
  if (typeof task.to !== "number") return true;
  const model = models.find((m) => m.id === task.model);
  return !model?.size || task.to >= lengthAlong(model as PlacedModel) - AT_END;
}

/** Whether the file `text` is of an older version and a lathe profile of it cut a neck at a held far end. */
export function neckGoneFrom(text: string): boolean {
  try {
    const file = JSON.parse(text) as { formatVersion?: unknown; project?: { base?: OldBase; steps?: OldStep[]; design?: { models?: OldModel[] } | null } };
    const { base, steps, design } = file.project ?? {};
    if (typeof file.formatVersion !== "number" || file.formatVersion >= NO_NECK || base?.held !== "axis" || !wasHeld(base)) return false;
    return (steps ?? []).some((step) => cutNeck(step, design?.models ?? []));
  } catch {
    return false;
  }
}
