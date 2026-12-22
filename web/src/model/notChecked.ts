// What the check does not say once the material has stood on an edge, as the part's card says it. The core gives two facts, not warnings:
// the sides whose cuts were not held against the part, the part as their edge sees it not being at hand (`notCheckedOn`; a cut made
// standing on an edge is otherwise checked from that edge), and why what is left between the sides, what still joins the part and the
// tabs held are not worked out (`betweenUnsaid`). The owner's pick is a quiet line for each, never a ▲ and never worded as "nothing
// found": it says plainly that it was not checked. Whether such a line is quiet or a warning is decided in one place, `TONES`, so that
// turning it into a warning is the change of a word there. Free of the window.

import type { PartChecked } from "../core/types";
import type { CardLine } from "./partCard";
import { sidesWords } from "./undersideWaits";

/** The two facts the core gives. */
export type Unsaid = "notChecked" | "between";

/** How a line looks: muted (`quiet`), or a ▲ mark to mend (`check`, the card's word for a warning). */
export type Tone = Extract<CardLine["tone"], "quiet" | "check">;

/** The pick, for each fact: the one place that says whether it is quiet or a warning. */
export const TONES: Readonly<Record<Unsaid, Tone>> = { notChecked: "quiet", between: "quiet" };

/** The tone of a line of `fact`, by `tones` (the pick, unless a test asks for another). */
export const toneOf = (fact: Unsaid, tones: Readonly<Record<Unsaid, Tone>> = TONES): Tone => tones[fact];

/** "Side 2", "Sides 2 and 4". */
const head = (sides: readonly number[]): string => sidesWords(sides).replace(/^./, (c) => c.toUpperCase());

/** True where the core did not check a side, or did not work out what is left between the sides: "every side is as the part has it" is then not said. */
export const somethingUnsaid = (part: Pick<PartChecked, "notCheckedOn" | "betweenUnsaid">): boolean => (part.notCheckedOn?.length ?? 0) > 0 || !!part.betweenUnsaid;

/** The key of the line that says what was not checked: the stock view's line for a part prefers it where nothing is to cut. */
export const NOT_CHECKED_KEY = "not-checked";

/**
 * The lines for what the core did not check of a part: one for the sides where the part as their edge sees it was not at hand, and one
 * for what is left between the sides ("Left between the sides: not worked out across an edge"). The first line's text still reads
 * "cut standing on an edge"; its hover gives the reason. None where the core says nothing of either, as for every list with no quarter
 * turn onto an edge.
 */
export function unsaidRows(part: Pick<PartChecked, "notCheckedOn" | "betweenUnsaid">, tones: Readonly<Record<Unsaid, Tone>> = TONES): CardLine[] {
  const rows: CardLine[] = [];
  const sides = [...new Set(part.notCheckedOn ?? [])].sort((a, b) => a - b);
  if (sides.length > 0) {
    rows.push({
      key: NOT_CHECKED_KEY,
      tone: toneOf("notChecked", tones),
      text: `${head(sides)} · Not checked against the part: cut standing on an edge`,
      title: `The part as the edge sees it was not at hand, so what ${sidesWords(sides)} cut is not held against the part: nothing was looked for there, so it is not a finding of none. The files are still given.`,
    });
  }
  if (part.betweenUnsaid) {
    rows.push({
      key: "between-unsaid",
      tone: toneOf("between", tones),
      text: "Left between the sides: not worked out across an edge",
      title:
        part.betweenUnsaid === "endsOnEdge"
          ? "The list ends with the material standing on an edge, so what is left between the sides, what still joins the part and the tabs held are not worked out."
          : "The material was cut standing on an edge, so what is left between the sides, what still joins the part and the tabs held are not worked out.",
    });
  }
  return rows;
}
