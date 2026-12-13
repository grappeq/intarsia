// The short warnings under a row of the depth table that need to know where the wood stands: "Wood still stands here from 3 mm" and
// "Too deep for this bit: it reaches 12 mm here", each with the number that mends it, and the one that does not, "0.75 mm into the
// part". The wood comes from the core's `stepWood`, which may be slow or missing: without it the first two are not said. Free of
// the window and the core, so that it can be tested.

import { fmt } from "../state/model";
import type { Tool } from "../core/types";
import { toThousandths } from "./depths";
import type { End } from "./depths";

/** How much the numbers may differ and not be said to, mm: what the eye cannot tell. */
export const WOOD_SLACK = 0.005;

/** One warning of a row: a line, and where there is a number that mends it, the button that types it. */
export interface RowWarning {
  text: string;
  /** What the button says, and which end of the row's cut it types, with what. */
  fix?: { label: string; end: End; value: number };
}

const n = (value: number) => fmt(toThousandths(value));

/**
 * Where a row starts, `start`, mm below the surface, against the top of the wood over it, `woodTop`: a cut that starts below where
 * the wood stands would drop the bit into it. Null where the wood is not known, or the cut starts at it or above it. The button
 * starts the cut where the wood does.
 */
export function woodWarning(start: number, woodTop: number | null | undefined): RowWarning | null {
  if (woodTop === null || woodTop === undefined || !Number.isFinite(woodTop)) return null;
  if (start <= woodTop + WOOD_SLACK) return null;
  // Something glued in stands above the surface: no start is above it, so there is nothing that mends it.
  if (woodTop < -WOOD_SLACK) return { text: `Wood stands ${n(-woodTop)} mm above the surface here` };
  return { text: `Wood still stands here from ${n(woodTop)} mm`, fix: { label: `Start at ${n(woodTop)}`, end: "start", value: toThousandths(woodTop) } };
}

/**
 * How long the cutting edges of `tool` are, mm, where a step of `type` is held to them from the wood beside its cut: a pocket's or a
 * contour's end mill, a contour's ball end mill or tapered ball (a groove, held to its flutes). Null for a V-bit, whose reach hangs on
 * its cone, for any other step, and where the length is not known (a tapered ball with none is held to the height of its taper).
 */
export function edgeHeld(type: string, tool: Pick<Tool, "kind" | "fluteLength"> | undefined): number | null {
  const held = tool?.kind === "flat_end" ? type === "pocket" || type === "contour" : (tool?.kind === "ball_end" || tool?.kind === "tapered_ball") && type === "contour";
  if (!held || !tool) return null;
  return tool.fluteLength && tool.fluteLength > 0 ? tool.fluteLength : null;
}

/** How deep a bit with cutting edges `edge` mm long reaches into wood whose top is `reachFrom`, mm below the surface. */
export const reachOf = (reachFrom: number, edge: number): number => toThousandths(reachFrom + edge);

/**
 * Where a row ends, `end`, against how deep the bit reaches there: the wood a bit's reach is measured from, `reachFrom`, and the
 * length of its cutting edges, `edge`. Null where either is not known, or the cut is within the bit's reach. The button ends the cut
 * where the bit reaches; a cut right `through` has none, as it would no longer go through.
 */
export function reachWarning(end: number, reachFrom: number | null | undefined, edge: number | null | undefined, through = false): RowWarning | null {
  if (reachFrom === null || reachFrom === undefined || edge === null || edge === undefined || !(edge > 0) || !Number.isFinite(reachFrom)) return null;
  const reaches = reachOf(reachFrom, edge);
  if (end <= reaches + WOOD_SLACK) return null;
  const text = `Too deep for this bit: it reaches ${n(reaches)} mm here`;
  if (through) return { text: `${text}, and through is ${n(end)} mm` };
  return { text, fix: { label: `Stop at ${n(reaches)}`, end: "depth", value: reaches } };
}

/** A depth typed past where the part ends the cut: "0.75 mm into the part". Null where it stops at the part's floor or short of it, or the part has no floor to name. */
export function intoPartWarning(end: number, partEnd: number | null | undefined): RowWarning | null {
  if (partEnd === null || partEnd === undefined) return null;
  const past = end - partEnd;
  return past > WOOD_SLACK ? { text: `${n(past)} mm into the part` } : null;
}

/** What a member of a group knows of the wood: the top of the wood over it, and the wood its bit's reach is measured from. */
export interface WoodKnown {
  woodTop: number | null;
  reachFrom: number | null;
}

/**
 * The warnings of a row of several shapes, one line each: of each kind the one of the member it is worst for, so that the number on
 * its button mends them all: the start at the highest wood, the end at the shortest reach. `members`: where each starts and ends,
 * what is known of the wood at it, and where the part ends it. `edge`: the bit's cutting edges, null where it has none to reach
 * with or the step is neither a pocket nor a contour; `typedStart`: wood is warned of for a start typed only.
 */
export function rowWarnings(
  members: readonly { start: number; end: number; wood: WoodKnown; partEnd: number | null; through: boolean }[],
  edge: number | null,
  typedStart: boolean,
  typedEnd: boolean,
): RowWarning[] {
  const out: RowWarning[] = [];
  /** The one whose number, `by`, is the least. */
  const worst = (found: readonly (RowWarning | null)[], by: readonly (number | null)[]): RowWarning | undefined => {
    let at = -1;
    found.forEach((w, i) => {
      if (w && (at < 0 || (by[i] ?? Infinity) < (by[at] ?? Infinity))) at = i;
    });
    return at < 0 ? undefined : (found[at] ?? undefined);
  };
  const wood = typedStart
    ? worst(
        members.map((m) => woodWarning(m.start, m.wood.woodTop)),
        members.map((m) => m.wood.woodTop),
      )
    : undefined;
  if (wood) out.push(wood);
  const reach = worst(
    members.map((m) => reachWarning(m.end, m.wood.reachFrom, edge, m.through)),
    members.map((m) => m.wood.reachFrom),
  );
  if (reach) out.push(reach);
  if (typedEnd) {
    // The deepest into the part of them all.
    const deepest = Math.max(...members.map((m) => (m.through || m.partEnd === null ? -Infinity : m.end - m.partEnd)));
    const at = members.find((m) => !m.through && m.partEnd !== null && m.end - m.partEnd === deepest);
    const into = at ? intoPartWarning(at.end, at.partEnd) : null;
    if (into) out.push(into);
  }
  return out;
}
