// How an agent is told what the stock, step by step, finds of a file `step_build` made (`state/listSays.ts`).

import type { Project, SimProblem } from "../core/types";
import { fitInList } from "../state/fitSays";
import type { ListSays } from "../state/listSays";
import type { Timeline } from "../state/store";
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

/** Beside `fit`: where the list rests the plug otherwise than designed. Nothing where it does not, or where the list is not known. */
export function fitListSaid(timeline: Pick<Timeline, "project" | "result"> | null, project: Project, stepId: string) {
  const list = fitInList(timeline, project, stepId);
  return list ? { stockList: { proud: Math.round(list.proud * 1000) / 1000, note: list.line } } : {};
}

/** The sentences `step_build`'s description ends with. */
export const STOCK_LIST_ABOUT =
  " Each part's `stockList` says what the stock, step by step, finds of its file on the stock as the earlier steps leave it, its problems without line numbers, and its warnings are among the part's `warnings` (known only where timeline_build has been run for the project as it is; `checked` false otherwise): a file with problems or errors there must not be run, even where its own simulation finds none. `fit` is of the pocket and the plug each cut alone; where the list's glue-up rests the plug higher or lower than designed, `fit.stockList` says by how much (`proud`, mm, lower where negative): do not report that the plug seats as designed then. On the 4th axis, where a step of the list is a lathe profile or a parting off, each step's file (a plug's aside) is simulated on the round stock as the list has it, whether timeline_build was run or not: the first such step_build takes the whole list through, which can take minutes.";
