// What is said of a part in the panel, in a word or two. The panel is a
// list of parts, and a list has no room for sentences: the sentence is the
// core's, and is there for whoever points at the mark. Free of the window.

import type { ModelCheck } from "../core/types";
import type { Known } from "./outlines";

/** What the core says of how a part sits, by which thing it says. */
export const CHECK_MARKS: Record<ModelCheck["kind"], string> = {
  tooHigh: "Higher than the stock",
  pastEdge: "Past the stock's edge",
  lifted: "Underside not cut",
};

/** What is said of a part whose model cannot be had, or nothing. */
export function unreadMark(known: Known<unknown> | undefined): string {
  if (!known || "outlines" in known) return "";
  return "missing" in known ? "STEP file not kept here" : "STEP file not read";
}
