// What the check did not look at, said as a fact and apart from what it found. After a turn that stands the material on an edge, what a
// step cut standing there is not held against the part, and what is left between the sides, what still joins the part and the tabs held
// are not said. None of it is "nothing found": an agent is told it as what the check cannot say. Free of the window and of the core.

import type { PartChecked } from "../core/types";
import { sideName } from "./turn";

/** What not being checked means, in one line, for the answer's own meaning text. */
export const NOT_CHECKED_MEANING =
  " What the check did not look at is told apart, in notChecked, never as a finding: what was cut standing on an edge is not checked against the part, and its absence from what was found says nothing of those cuts.";

const REASONS = {
  endsOnEdge: "The material ends the list standing on an edge, so what is left between the sides, what still joins the part and the tabs held are not said.",
  cutOnEdge: "A step cut standing on an edge, so what is left between the sides, what still joins the part and the tabs held are not said.",
} as const;

/** For a part: the sides whose cuts were not checked against it, and why what stands between the sides is not said. Nothing where the check said all of it. */
export function notCheckedAs(part: Pick<PartChecked, "notCheckedOn" | "betweenUnsaid" | "notSaid" | "sides">) {
  const sides = [...new Set([...(part.notCheckedOn ?? []), ...(part.sides ?? []).filter((s) => s.notChecked).map((s) => s.side)])].sort((a, b) => a - b);
  const unsaid = part.betweenUnsaid;
  if (sides.length === 0 && !unsaid) return {};
  return {
    notChecked: {
      ...(sides.length > 0
        ? {
            onSides: sides,
            sideNames: sides.map(sideName),
            says: `What was cut standing on an edge is not checked against the part (${sides.map(sideName).join(", ")}): nothing is known of those cuts, and none being found says nothing of them.`,
          }
        : {}),
      ...(unsaid ? { betweenSidesUnsaid: unsaid, betweenSidesSays: REASONS[unsaid] } : {}),
      ...(part.notSaid && part.notSaid.length > 0 ? { notSaid: part.notSaid } : {}),
    },
  };
}

/** The line a part's check ends with where something was not checked: so that "the stock is as the part has it" is never read of what was not looked at. */
export function notCheckedLine(part: Pick<PartChecked, "notCheckedOn" | "betweenUnsaid" | "sides">): string | null {
  const said = notCheckedAs(part).notChecked;
  if (!said) return null;
  const sides = said.onSides ? `what was cut standing on an edge is not checked (${said.sideNames!.join(", ")})` : null;
  const between = said.betweenSidesUnsaid ? "what is left between the sides and what still joins the part are not said" : null;
  return [sides, between].filter(Boolean).join("; ");
}
