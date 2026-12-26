// What the check did not look at, said as a fact and apart from what it found. A cut standing on an edge is held against the part from that edge; only where the
// part as that edge sees it was not at hand is that side not checked. Where the list ends with an edge up, what is left between the sides,
// what still joins the part and the tabs held are not said; nor are tabs cut standing on an edge held against the stock. None of it is "nothing found": an agent is told it as what the check cannot say. Free of the window and of the core.

import type { PartChecked } from "../core/types";
import { cutsTurning, notCheckedSides } from "../model/notChecked";
import { NONE_NOT_MADE, type NotMade } from "../model/sidesNotMade";
import { sideName } from "./turn";

/** What not being checked means, in one line, for the answer's own meaning text. */
export const NOT_CHECKED_MEANING =
  " What the check did not look at is told apart, in notChecked, never as a finding: a side whose part's map for its edge was not at hand, or at a slant where the part or the bar as seen from there was not at hand or no step there could be made, is not checked, and its absence from what was found says nothing of those cuts.";

const REASONS = {
  endsOnEdge: "The material ends the list standing on an edge, so what is left between the sides, what still joins the part and the tabs held are not said.",
  hasSlant: "What is left between the sides, what still joins and the tabs held are not said: the list turns the bar to a slant.",
  cutsTurning: "What is left between the sides, what still joins and the tabs held are not said: the list cuts while the bar turns.",
} as const;

/** How the core's own line of the sides at a slant begins (`slant::NOT_CHECKED`), which gives one reason for all of them. */
const CORE_SLANT_LINE = "What was cut with the bar at a slant is not checked against the part";

/** The core's lines of what is not said, its line of the slants without the sides of `notMade`, which `says` gives their own reason. */
function coreLines(notSaid: readonly string[], slant: readonly number[], notMade: NotMade): string[] {
  if (notMade.size === 0) return [...notSaid];
  return notSaid.flatMap((line) => {
    if (!line.startsWith(CORE_SLANT_LINE)) return [line];
    return slant.length > 0 ? [`${line.slice(0, line.lastIndexOf(": "))}: ${slant.map((n) => sideName(n).toLowerCase()).join(", ")}.`] : [];
  });
}

/** The sides at a slant not checked, those where a step could not be made apart from the rest. */
function split(slanted: readonly number[], notMade: NotMade) {
  return { failed: slanted.filter((side) => notMade.has(side)), slant: slanted.filter((side) => !notMade.has(side)) };
}

/** "Side 2 ("Face")": a side with the steps of it that could not be made. */
const withSteps = (sides: readonly number[], notMade: NotMade): string => sides.map((side) => `${sideName(side)} (${notMade.get(side)!.join(", ")})`).join(", ");

/** For a part: the sides whose cuts were not checked against it (its map for their edge or slant, or the bar as seen at the slant, was not at hand), and why what stands between the sides is not said, and the core's lines of what is not said. Nothing where the check said all of it. */
export function notCheckedAs(part: Pick<PartChecked, "notCheckedOn" | "betweenUnsaid" | "notSaid" | "sides">, notMade: NotMade = NONE_NOT_MADE) {
  const sides = [...new Set([...(part.notCheckedOn ?? []), ...(part.sides ?? []).filter((s) => s.notChecked).map((s) => s.side)])].sort((a, b) => a - b);
  const unsaid = part.betweenUnsaid;
  if (sides.length === 0 && !unsaid && !part.notSaid?.length) return {};
  const { edge, slant: slanted } = notCheckedSides(part, sides);
  const { failed, slant } = split(slanted, notMade);
  const notSaid = coreLines(part.notSaid ?? [], slant, notMade);
  const says = [
    ...(edge.length > 0 ? [`The part as the edge sees it was not at hand, so the cuts of ${edge.map(sideName).join(", ")} are not checked: nothing is known of them, and none being found says nothing of them.`] : []),
    ...(failed.length > 0 ? [`Not checked against the part, as a step there could not be made: ${withSteps(failed, notMade)}. Nothing was looked for there, so none being found says nothing of it.`] : []),
    ...(slant.length > 0 ? [`What was cut with the bar at a slant is not checked against the part where the part or the bar as seen from there was not at hand: ${slant.map(sideName).join(", ")}.`] : []),
  ].join(" ");
  return {
    notChecked: {
      ...(sides.length > 0
        ? {
            onSides: sides,
            sideNames: sides.map(sideName),
            says,
          }
        : {}),
      ...(unsaid ? { betweenSidesUnsaid: unsaid, betweenSidesSays: REASONS[unsaid === "hasSlant" && cutsTurning(part) ? "cutsTurning" : unsaid] } : {}),
      ...(notSaid.length > 0 ? { notSaid } : {}),
    },
  };
}

/** The line a part's check ends with where something was not checked: so that "the stock is as the part has it" is never read of what was not looked at. */
export function notCheckedLine(part: Pick<PartChecked, "notCheckedOn" | "betweenUnsaid" | "notSaid" | "sides">, notMade: NotMade = NONE_NOT_MADE): string | null {
  const said = notCheckedAs(part, notMade).notChecked;
  if (!said) return null;
  const { edge, slant: slanted } = notCheckedSides(part, said.onSides ?? []);
  const { failed, slant } = split(slanted, notMade);
  const sides = [
    edge.length > 0 ? `the part as the edge sees it was not at hand, so the cuts of ${edge.map(sideName).join(", ")} are not checked` : null,
    failed.length > 0 ? `not checked against the part, as a step there could not be made: ${withSteps(failed, notMade)}` : null,
    slant.length > 0 ? `what was cut with the bar at a slant is not checked against the part where the part or the bar as seen from there was not at hand: ${slant.map(sideName).join(", ")}` : null,
  ].filter(Boolean).join("; ");
  const between =
    said.betweenSidesUnsaid === "hasSlant"
      ? `what is left between the sides, what still joins the part and the tabs held are not said: the list ${cutsTurning(part) ? "cuts while the bar turns" : "turns the bar to a slant"}`
      : said.betweenSidesUnsaid
        ? "what is left between the sides and what still joins the part are not said"
        : null;
  // Tabs cut standing on an edge have no fact of their own, only the core's line: without it the part could read as the part has it.
  const tabs = (said.notSaid ?? []).filter((line) => line.startsWith("The tabs cut standing on an edge")).map((line) => line.replace(/\.$/, ""));
  return [sides, between, ...tabs].filter(Boolean).join("; ");
}
