// The jaw as it is typed in the machine's settings, a size at a time: the core takes a whole jaw or none, so what is typed is kept
// here until it is one. Free of the window.

import type { ChuckJaws, Machine } from "../core/types";
import { jawsRefusal, LEAST_STEPS, MOST_STEPS, typedJaws, withJaws } from "./axisJaws";
import { JAWS_DEFAULT } from "./machineAxis";

export interface JawDraft {
  steps: { wide?: number; out?: number }[];
  thick?: number;
}

/** The draft of a stored jaw, or of a new one: two empty steps. */
export function draftOf(jaws: ChuckJaws | undefined): JawDraft {
  return jaws ? { steps: jaws.steps.map(({ wide, out }) => ({ wide, out })), thick: jaws.thick } : { steps: Array.from({ length: LEAST_STEPS }, () => ({})) };
}

export const canAddStep = (draft: JawDraft): boolean => draft.steps.length < MOST_STEPS;
export const canRemoveStep = (draft: JawDraft): boolean => draft.steps.length > LEAST_STEPS;

/** An empty step after the last, which is the one that stands least far out. */
export const addStep = (draft: JawDraft): JawDraft => (canAddStep(draft) ? { ...draft, steps: [...draft.steps, {}] } : draft);

export const removeStep = (draft: JawDraft, at: number): JawDraft => (canRemoveStep(draft) ? { ...draft, steps: draft.steps.filter((_, i) => i !== at) } : draft);

export const setStep = (draft: JawDraft, at: number, side: "wide" | "out", value: number | undefined): JawDraft => ({
  ...draft,
  steps: draft.steps.map((step, i) => (i === at ? { ...step, [side]: value } : step)),
});

/** What the draft comes to: a jaw to keep, one with sizes still to type, or one the core would not take, with its line. */
export function jawOfDraft(draft: JawDraft): { jaws: ChuckJaws } | { waiting: true } | { refused: string } {
  const { thick } = draft;
  if (thick === undefined || draft.steps.some((s) => s.wide === undefined || s.out === undefined)) return { waiting: true };
  const jaws = { steps: draft.steps.map((s) => ({ wide: s.wide!, out: s.out! })), thick };
  const why = jawsRefusal(jaws);
  return why ? { refused: why } : { jaws };
}

/** What a change of the draft comes to for the machine: its jaws kept once the draft is a whole jaw, and the line where the core would not take it. */
export function applyDraft(machine: Machine, draft: JawDraft): { refused: string | null; machine?: Machine } {
  const made = jawOfDraft(draft);
  if ("refused" in made) return { refused: made.refused };
  if ("waiting" in made) return { refused: null };
  const kept = withJaws(machine, made.jaws);
  return "refused" in kept ? { refused: kept.refused } : { refused: null, machine: kept.machine };
}

/** A step added or removed. With no jaw typed, one that comes back to the default jaw stores nothing: the user typed none of it. */
export function applySteps(machine: Machine, draft: JawDraft): { refused: string | null; machine?: Machine } {
  const made = applyDraft(machine, draft);
  const asDefault = !typedJaws(machine.axis) && JSON.stringify(made.machine?.axis?.jaws) === JSON.stringify(JAWS_DEFAULT);
  return asDefault ? { refused: null } : made;
}
