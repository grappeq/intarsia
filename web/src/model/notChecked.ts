// What the check does not say once the material has stood on an edge, as the part's card says it. The core gives two facts, not warnings:
// the sides whose cuts were not held against the part, the part as their edge sees it not being at hand (`notCheckedOn`; a cut made
// standing on an edge is otherwise checked from that edge, and one at a slant from that angle), and why what is left between the sides, what still joins the part and the
// tabs held are not worked out (`betweenUnsaid`). The owner's pick is a quiet line for each, never a ▲ and never worded as "nothing
// found": it says plainly that it was not checked. Whether such a line is quiet or a warning is decided in one place, `TONES`, so that
// turning it into a warning is the change of a word there. Free of the window.

import type { PartChecked } from "../core/types";
import type { CardLine } from "./partCard";
import { sidesWords } from "./undersideWaits";
import { coreAngle } from "./slant";
import { NONE_NOT_MADE, type NotMade } from "./sidesNotMade";

/** The two facts the core gives. */
export type Unsaid = "notChecked" | "between";

/** How a line looks: muted (`quiet`), or a ▲ mark to mend (`check`, the card's word for a warning). */
export type Tone = Extract<CardLine["tone"], "quiet" | "check">;

/** The pick, for each fact: the one place that says whether it is quiet or a warning. */
export const TONES: Readonly<Record<Unsaid, Tone>> = { notChecked: "quiet", between: "quiet" };

/** The tone of a line of `fact`, by `tones` (the pick, unless a test asks for another). */
export const toneOf = (fact: Unsaid, tones: Readonly<Record<Unsaid, Tone>> = TONES): Tone => tones[fact];

/** "Side 2 at 30°", "Sides 2 at 30° and 3 at 45°": sides at a slant, each with the angle the bar is at. */
function slantHead(sides: readonly number[], of: Pick<PartChecked, "sides">["sides"]): string {
  const named = sides.map((number) => {
    const angle = of?.find((side) => side.side === number)?.angle;
    return angle === undefined ? `${number}` : `${number} at ${coreAngle(angle)}°`;
  });
  return named.length === 1 ? `Side ${named[0]}` : `Sides ${named.slice(0, -1).join(", ")} and ${named[named.length - 1]}`;
}

/** "Side 2", "Sides 2 and 4". */
const head = (sides: readonly number[]): string => sidesWords(sides).replace(/^./, (c) => c.toUpperCase());

/** True where the core did not check a side, or did not work out what is left between the sides: "every side is as the part has it" is then not said. */
export const somethingUnsaid = (part: Pick<PartChecked, "notCheckedOn" | "betweenUnsaid">): boolean => (part.notCheckedOn?.length ?? 0) > 0 || !!part.betweenUnsaid;

/** The sides `numbers` in order, those at a slant (no face up) apart from those on an edge. */
export function cutsTurning(part: Pick<PartChecked, "notSaid">): boolean {
  // The core gives one reason, "hasSlant", for a list with a slant and for one with no slant that cuts while the bar turns: its line tells them apart.
  return part.notSaid?.some((line) => line.endsWith("the list cuts while the bar turns.")) ?? false;
}

export function notCheckedSides(part: Pick<PartChecked, "sides">, numbers: readonly number[]): { edge: number[]; slant: number[] } {
  const slanted = new Set((part.sides ?? []).filter((side) => side.face === null).map((side) => side.side));
  const all = [...new Set(numbers)].sort((a, b) => a - b);
  return { edge: all.filter((side) => !slanted.has(side)), slant: all.filter((side) => slanted.has(side)) };
}

/** The key of the line that says what was not checked: the stock view's line for a part prefers it where nothing is to cut. */
export const NOT_CHECKED_KEY = "not-checked";

/**
 * The lines for what the core did not check of a part: one for the sides where the part as their edge sees it was not at hand, one
 * for those where a step could not be made (`notMade`, of `sidesNotMade`), and one
 * for what is left between the sides ("Left between the sides: not worked out across an edge"). None where the core says nothing of either, as for every list with no quarter
 * turn onto an edge.
 */
export function unsaidRows(part: Pick<PartChecked, "notCheckedOn" | "betweenUnsaid" | "notSaid" | "sides">, tones: Readonly<Record<Unsaid, Tone>> = TONES, notMade: NotMade = NONE_NOT_MADE): CardLine[] {
  const rows: CardLine[] = [];
  const { edge: sides, slant: slanted } = notCheckedSides(part, part.notCheckedOn ?? []);
  const failed = slanted.filter((side) => notMade.has(side));
  const slant = slanted.filter((side) => !notMade.has(side));
  // On the 4th axis, where a side has an angle, the bar stands on a face; on the bed, on an edge.
  const onAxis = (part.sides ?? []).some((side) => side.angle !== undefined);
  const [one, many] = onAxis ? ["face", "faces"] : ["edge", "edges"];
  if (sides.length > 0) {
    rows.push({
      key: NOT_CHECKED_KEY,
      tone: toneOf("notChecked", tones),
      text: `${head(sides)} · Not checked: the part from ${sides.length === 1 ? `this ${one}` : `their ${many}`} was not at hand`,
      title: `The part as the ${one} sees it was not at hand, so what ${sidesWords(sides)} cut is not held against the part: nothing was looked for there, so it is not a finding of none. The files are still given.`,
    });
  }
  if (failed.length > 0) {
    const steps = [...new Set(failed.flatMap((side) => notMade.get(side)!))];
    const named = steps.length > 1 ? `${steps.slice(0, -1).join(", ")} and ${steps[steps.length - 1]}` : steps[0];
    rows.push({
      key: sides.length > 0 ? `${NOT_CHECKED_KEY}-not-made` : NOT_CHECKED_KEY,
      tone: toneOf("notChecked", tones),
      text: `${slantHead(failed, part.sides)} · Not checked: a step of ${failed.length === 1 ? "this side" : "each side"} could not be made`,
      title: `${named} of ${sidesWords(failed)} could not be made, so what is cut there is not held against the part: nothing was looked for there, so it is not a finding of none.`,
    });
  }
  if (slant.length > 0) {
    rows.push({
      key: sides.length + failed.length > 0 ? `${NOT_CHECKED_KEY}-slant` : NOT_CHECKED_KEY,
      tone: toneOf("notChecked", tones),
      text: `${slantHead(slant, part.sides)} · Not checked: the part or the bar as seen from there was not at hand`,
      title: `What was cut with the bar at a slant is not checked against the part where the part or the bar as seen from there was not at hand: ${sidesWords(slant)}. Nothing was looked for there, so it is not a finding of none.`,
    });
  }
  if (part.betweenUnsaid === "hasSlant" && cutsTurning(part)) {
    rows.push({
      key: "between-unsaid",
      tone: toneOf("between", tones),
      text: "Left between the sides: not worked out for cuts as the bar turns",
      title: "What is left standing between the cuts of the sides is not worked out: the list cuts while the bar turns. It is not a finding of none.",
    });
    rows.push({
      key: "joined-unsaid",
      tone: toneOf("between", tones),
      text: "Still joined: not worked out for cuts as the bar turns",
      title: "Whether material still joins the part to the rest of the stock is not worked out: the list cuts while the bar turns. It is not a finding of none.",
    });
  } else if (part.betweenUnsaid === "hasSlant") {
    // Two lines, as an edge would have the two rows they stand for. The tabs held are said by the core's warning on their step.
    rows.push({
      key: "between-unsaid",
      tone: toneOf("between", tones),
      text: "Left between the sides: not worked out at a slant",
      title: "What is left standing between the cuts of the sides is not worked out: the list turns the bar to a slant. It is not a finding of none.",
    });
    rows.push({
      key: "joined-unsaid",
      tone: toneOf("between", tones),
      text: "Still joined: not worked out at a slant",
      title: "Whether material still joins the part to the rest of the stock is not worked out: the list turns the bar to a slant. It is not a finding of none.",
    });
  } else if (part.betweenUnsaid) {
    rows.push({
      key: "between-unsaid",
      tone: toneOf("between", tones),
      text: `Left between the sides: not worked out across ${onAxis ? "a face" : "an edge"}`,
      title: `The list ends with the material ${onAxis ? "turned to a face" : "standing on an edge"}, so what is left between the sides, what still joins the part and the tabs held are not worked out.`,
    });
  }
  return rows;
}
