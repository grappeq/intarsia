// What the agent's commands know of the two steps that turn the bar as they cut: the core builds them and a file may hold them, but no command or panel adds one and their files are held back.

import type { StepType } from "../core/types";
import { STEP_LABELS } from "../state/model";

/** The types an agent may add. */
export const STEP_TYPES = (Object.keys(STEP_LABELS) as StepType[]).filter((type) => type !== "lathe" && type !== "part_off");

/** The settings a default of theirs does not have. */
export const TURNING_KEYS = { lathe: ["from", "to"], part_off: [] as string[] };

/** What of a step's setup they take. */
export const TURNING_SETUP = { lathe: "None can be set: no command adds this step.", part_off: "None can be set: no command adds this step." };
