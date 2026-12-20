// How a step that waits (`stepWaiting`) is marked where steps are listed: a "!" with the sentence behind it, and in Export why no file
// is made. Free of the window, so that it can be tested.

import type { RowMark } from "./restMarks";
import type { Waiting } from "./undersideWaits";

/** The "!" on the step's line: the short line is its small text, the sentence is what the mark says. */
export const waitingMark = (waiting: Waiting): RowMark => ({ text: "!", title: waiting.detail });

/** Why no file is made, for Export: the first sentence of the detail, "its shapes are on side 2.", after "Cannot be made:". */
export function waitingWhy(waiting: Waiting): string {
  const first = waiting.detail.split(/(?<=\.) /)[0];
  return first.charAt(0).toLowerCase() + first.slice(1);
}
