// How an agent is told what the stock, step by step, finds of a file `step_build` made (`state/listSays.ts`).

import type { SimProblem } from "../core/types";
import type { ListSays } from "../state/listSays";
import { problemsSaid } from "./rapidProblems";

export function stockListSaid(says: ListSays) {
  if (!says.known)
    return {
      checked: false,
      note: "The stock, step by step, is not worked out for the project as it is: what is told here is of this step's file alone. timeline_build says how the step goes on the stock as the earlier steps leave it.",
    };
  return {
    checked: true,
    // Without their lines: those are of the file the list runs the step in, not of the one this answer names.
    ...problemsSaid(says.problems.map(({ line: _, ...rest }) => rest as SimProblem)),
    errors: says.errors,
    ...(says.problems.length > 0 || says.errors.length > 0 ? { note: "Stock, step by step finds problems in this step: do not run this file." } : {}),
  };
}

/** The sentence `step_build`'s description ends with. */
export const STOCK_LIST_ABOUT =
  " Each part's `stockList` says what the stock, step by step, finds of its file on the stock as the earlier steps leave it, its problems without line numbers, and its warnings are among the part's `warnings` (known only where timeline_build has been run for the project as it is; `checked` false otherwise): a file with problems or errors there must not be run, even where its own simulation finds none.";
