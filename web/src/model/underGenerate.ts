// What stands under a step's Generate button. A step that waits says why in the callout at the top of its own detail
// (`WaitingNote`), so that sentence is not said again under the button. A step with files made earlier opens scrolled to them, the
// callout out of view, so there the reason is said under the button too. Free of the window.

/** A line under the button, warning or not. */
export interface BarLine {
  text: string;
  warn: boolean;
}

/**
 * `missing`: what keeps the files from being made, or null; while it is not null the button is greyed. `noted`: what the step's detail
 * warns of above (`waitingOf`). `made`: the step has files made earlier. `otherwise`: the line when nothing is missing. The list's sides not yet known (`heldFor`) is not
 * warned of above, so it is said here.
 */
export function underGenerate(missing: string | null, noted: { detail: string } | null, made: boolean, otherwise: BarLine): BarLine | null {
  if (missing === null) return otherwise;
  return missing === noted?.detail && !made ? null : { text: missing, warn: true };
}
