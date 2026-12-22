// What the check did not look at, said as a fact and apart from what it found. A cut standing on an edge is held against the part from that edge; only where the
// part as that edge sees it was not at hand is that side not checked. Where the list ends with an edge up, what is left between the sides,
// what still joins the part and the tabs held are not said; nor are tabs cut standing on an edge held against the stock. None of it is "nothing found": an agent is told it as what the check cannot say. Free of the window and of the core.

import type { PartChecked } from "../core/types";
import { sideName } from "./turn";

/** What not being checked means, in one line, for the answer's own meaning text. */
export const NOT_CHECKED_MEANING =
  " What the check did not look at is told apart, in notChecked, never as a finding: a side whose part's map for its edge was not at hand is not checked, and its absence from what was found says nothing of those cuts.";

const REASONS = {
  endsOnEdge: "The material ends the list standing on an edge, so what is left between the sides, what still joins the part and the tabs held are not said.",
} as const;

/** For a part: the sides whose cuts were not checked against it (its map for their edge was not at hand), and why what stands between the sides is not said, and the core's lines of what is not said. Nothing where the check said all of it. */
export function notCheckedAs(part: Pick<PartChecked, "notCheckedOn" | "betweenUnsaid" | "notSaid" | "sides">) {
  const sides = [...new Set([...(part.notCheckedOn ?? []), ...(part.sides ?? []).filter((s) => s.notChecked).map((s) => s.side)])].sort((a, b) => a - b);
  const unsaid = part.betweenUnsaid;
  if (sides.length === 0 && !unsaid && !part.notSaid?.length) return {};
  return {
    notChecked: {
      ...(sides.length > 0
        ? {
            onSides: sides,
            sideNames: sides.map(sideName),
            says: `The part as the edge sees it was not at hand, so the cuts of ${sides.map(sideName).join(", ")} are not checked: nothing is known of them, and none being found says nothing of them.`,
          }
        : {}),
      ...(unsaid ? { betweenSidesUnsaid: unsaid, betweenSidesSays: REASONS[unsaid] } : {}),
      ...(part.notSaid && part.notSaid.length > 0 ? { notSaid: part.notSaid } : {}),
    },
  };
}

/** The line a part's check ends with where something was not checked: so that "the stock is as the part has it" is never read of what was not looked at. */
export function notCheckedLine(part: Pick<PartChecked, "notCheckedOn" | "betweenUnsaid" | "notSaid" | "sides">): string | null {
  const said = notCheckedAs(part).notChecked;
  if (!said) return null;
  const sides = said.onSides ? `the part as the edge sees it was not at hand, so the cuts of ${said.sideNames!.join(", ")} are not checked` : null;
  const between = said.betweenSidesUnsaid ? "what is left between the sides and what still joins the part are not said" : null;
  // Tabs cut standing on an edge have no fact of their own, only the core's line: without it the part could read as the part has it.
  const tabs = (said.notSaid ?? []).filter((line) => line.startsWith("The tabs cut standing on an edge")).map((line) => line.replace(/\.$/, ""));
  return [sides, between, ...tabs].filter(Boolean).join("; ");
}
