// What a list that turns the material says of a part and of its steps once the sides are held against one another: what stands between
// two sides' cuts, each side's own check, what still joins the part, a step that stops short of another side's cut and the tabs of a
// step held. Plain functions free of the window; the part's card (model/partCard.ts), the step's panel and an agent's answers say them.
// Nothing here is called for a list with no turn: the core gives none of it there.

import type { Found, Joint, LeftBetween, PartChecked, ShortOf, SideChecked, StillJoined, TabsHeld } from "../core/types";
import { placeOf, type CardLine, type Go } from "./partCard";
import { isEdgeFace } from "./shapeFaces";
import { coreAngle } from "./slant";
import { facedRow } from "./facedCard";
import { placeWords, sideFace, splitLeft, type EdgeParts } from "./sideLeft";

/** What the words of the rows need from the card: the steps' names, how a name and a depth are said, and where a click leads. */
export interface Say {
  names: ReadonlyMap<string, string>;
  quoted: (name: string, short?: boolean) => string;
  /** The cut into a part at the end of a side that no step named accounts for, or null. */
  unaccounted: (part: Pick<PartChecked, "end" | "tied" | "faced" | "drawn">) => Found | null;
  /** That a step cut into the part as the bar turned, or was not looked at: a cut a side shows may be that. */
  perhapsTurned?: boolean;
  toStep: (stepId: string) => Go | undefined;
  toEnd: Go;
}

/** One row of the table of what still joins a part. */
export interface JoinedRow {
  what: string;
  at: string;
  thick: string;
}

/** The table behind the row "Still joined": the rows the core listed, and how many more places there are that it did not. */
export interface JoinedTable {
  rows: JoinedRow[];
  more: number;
  /** The part's index among the timeline's models, as the rings of the 3D view number it (`ringsOf`); a row's place is its index in `rows`. */
  model: number;
}

const usable = (n: unknown): n is number => typeof n === "number" && Number.isFinite(n);
const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** Millimetres to a hundredth, without a trailing zero: 0.36, 3, 0.4. */
export function mmShort(n: number): string {
  return `${Math.round(n * 100) / 100 + 0}`;
}

/** Millimetres to a hundredth with at least one decimal, to set two thicknesses beside each other: 1.0, 0.4, 0.36. */
export function mmOne(n: number): string {
  const text = mmShort(n);
  return text.includes(".") ? text : `${text}.0`;
}

/** How far a thickness is said to, to go after it: ", to 0.1 mm". Rounded up to a hundredth, as the core's words round it. Nothing where it is exact. */
export function toWords(saidTo: number | undefined): string {
  return usable(saidTo) && saidTo > 0 ? `, to ${mmShort(Math.ceil(saidTo * 100 - 0.01) / 100)} mm` : "";
}

/** The words for a thickness that is no more than what it is said to. */
export const PERHAPS = ", perhaps cut through";
const perhapsWords = (perhaps: boolean | undefined) => (perhaps ? PERHAPS : "");

/** The further of two "said to": undefined where both are exact. */
export function furthest(a: number | undefined, b: number | undefined): number | undefined {
  return usable(a) && usable(b) ? Math.max(a, b) : (a ?? b);
}

/** A side as the screen names it, from its number: "Side 2". */
export function sideLabel(side: number, slant?: number): string {
  return slant === undefined ? `Side ${side}` : `Side ${side} at ${coreAngle(slant)}°`;
}

/** Where, for a hover or a row: "X 30.0 Y 10.0". */
function whereAt(at: [number, number]): string {
  return `X ${at[0].toFixed(1)} Y ${at[1].toFixed(1)}`;
}

/** The sides' numbers said together: "side 1", "sides 1 and 3". */
function sidesWords(sides: number[]): string {
  const sorted = [...new Set(sides)].sort((a, b) => a - b);
  if (sorted.length === 1) return `side ${sorted[0]}`;
  return `sides ${sorted.slice(0, -1).join(", ")} and ${sorted[sorted.length - 1]}`;
}

/** The words after the thinnest where a face's cut has broken into the edge's cut beside the place it stands at. */
export const BESIDE_BREAK = ", beside a break into the cut from an edge";

/** Whether the place the thinnest stands at is beside such a break, as far as the places listed tell: not said where it is not among them. */
export function thinnestBesideBreak({ thinnest, thinnestAt, largest }: LeftBetween): boolean {
  return usable(thinnest) && largest.some((p) => p.brokenIntoBeside === true && p.thinnest === thinnest && p.at[0] === thinnestAt?.[0] && p.at[1] === thinnestAt?.[1]);
}

/** The row of what stands between two sides at a part, a fault: the file is still given. Null where nothing does. */
export function leftBetweenRow(between: LeftBetween | undefined, say: Say): CardLine | null {
  if (!between || between.places < 1 || !usable(between.thickest)) return null;
  // Beside the thickest, the least where a cut from an edge made an end: neither figure hides the other.
  const thinnest = usable(between.thinnest) ? `, the thinnest ${mmShort(between.thinnest)} mm${toWords(between.saidTo)}${thinnestBesideBreak(between) ? BESIDE_BREAK : ""}` : "";
  const last = between.lastCut;
  const name = last ? say.names.get(last.stepId) : undefined;
  const lastWords = last
    ? ` The last step to cut there, ${name !== undefined ? say.quoted(name, false) : "a later step"}, stops ${mmShort(last.shortBy)} mm${last.saidTo !== undefined ? `${toWords(last.saidTo)},` : ""} short of the cut from side ${between.between[0] === last.side ? between.between[1] : between.between[0]}: a depth of ${mmShort(last.meets)} mm meets it.`
    : "";
  return {
    key: "between",
    tone: "check",
    text: `Left between the sides: up to ${mmShort(between.thickest)} mm${toWords(between.thickestSaidTo)} in ${plural(between.places, "place", "places")}${thinnest}${perhapsWords(between.perhapsCutThrough)}`,
    figures: { amount: `${mmShort(between.thickest)} mm`, perhaps: !!between.perhapsCutThrough },
    place: `at ${whereAt(between.at)} mm, about ${mmShort(between.area)} mm² in all`,
    title: `Material is left standing between the cuts of ${sidesWords(between.between)}, and it joins the part to the rest of the stock: ${between.places === 1 ? "one place" : `${between.places} places`}, the thickest ${mmShort(between.thickest)} mm${between.thickestSaidTo !== undefined ? `${toWords(between.thickestSaidTo)},` : ""} at ${whereAt(between.at)}, about ${mmShort(between.area)} mm² in all.${lastWords} The file is still given.`,
    go: say.toEnd,
  };
}

/**
 * The rows of what each side did to a part, a side only where it has something to say, its number at the start of the row: a cut into
 * by a step tied to the model (a fault), by a Facing (a fault), a cut no step named accounts for (a fault), a cut as drawn, material
 * left, material left on slopes. `faults` and `facts` are kept apart so that the card sets faults first. `between` is what stands between the sides: material
 * left that is only that is not said again for a side. On a side with an edge up, `edge` makes the material left quiet while the part's
 * outline is not cut, and says apart what a drill's point left (`sideLeft.ts`). A side at a slant is named with its angle, and one
 * the core checked and found nothing on says so in a quiet row, as no row for all the sides is said of a list with a slant;
 * `unchecked` are the sides the core names as not checked (`notCheckedOn`).
 */
export function sideRows(sides: SideChecked[], say: Say, between?: LeftBetween, edge?: EdgeParts, unchecked: readonly number[] = []): { faults: CardLine[]; facts: CardLine[] } {
  const faults: CardLine[] = [];
  const facts: CardLine[] = [];
  const worst = (found: (Found & { stepId: string }) | null | undefined) => (found && usable(found.most) ? found : null);
  for (const side of sides) {
    const label = sideLabel(side.side, side.face === null ? side.angle : undefined);
    const rowsBefore = faults.length + facts.length;
    // At a slant no face is up: the side is seen from, and its places are on the page of the bar turned to its angle.
    const seen = side.face === null ? `Seen from ${side.sideName}` : `Seen from the face of ${side.sideName}`;
    const tied = worst(side.tied);
    const drawn = worst(side.drawn);
    const tiedName = tied ? say.names.get(tied.stepId) : undefined;
    const drawnName = drawn ? say.names.get(drawn.stepId) : undefined;
    if (tied) {
      faults.push({
        key: `side${side.side}-tied`,
        tone: "check",
        text: `${label} · Cut into by ${tiedName !== undefined ? say.quoted(tiedName) : "an operation with depths from the part"}: up to ${mmShort(tied.most)} mm`,
        place: placeOf(placeWords(tied.at, side.face, true, side.angle)),
        figures: { step: tiedName !== undefined ? say.quoted(tiedName, false) : undefined, by: "step", amount: `${mmShort(tied.most)} mm` },
        title: `${tiedName !== undefined ? say.quoted(tiedName, false) : "An operation with depths from the part"}, cut from ${side.sideName}, took ${mmShort(tied.most)} mm out of the part${placeWords(tied.at, side.face, true, side.angle)}. The picture after that step shows it. The file is still given.`,
        go: say.toStep(tied.stepId),
      });
    }
    const faced = worst(side.faced);
    if (faced) faults.push(facedRow(faced, say, `${mmShort(faced.most)} mm`, placeWords(faced.at, side.face, true, side.angle), { side: side.side, label, sideName: side.sideName }));
    const standing = say.unaccounted({ end: side.end ?? { left: null, leftSloped: null, cutInto: null }, tied: side.tied, faced: side.faced, drawn: side.drawn });
    if (standing) {
      faults.push({
        key: `side${side.side}-cut`,
        tone: "check",
        text: `${label} · Cut into, ${say.perhapsTurned ? "perhaps as the bar turned" : "by no step known"}: up to ${mmShort(standing.most)} mm`,
        place: placeOf(placeWords(standing.at, side.face, true, side.angle)),
        figures: { by: say.perhapsTurned ? "perhaps" : "unknown", amount: `${mmShort(standing.most)} mm` },
        title: `${seen}, the stock stands below the part${placeWords(standing.at, side.face, true, side.angle)}, ${say.perhapsTurned ? "which may be what was cut while the bar turned" : "deeper than any step named took it"}.`,
        go: say.toEnd,
      });
    }
    if (drawn) {
      facts.push({
        key: `side${side.side}-drawn`,
        tone: "plain",
        text: `${label} · Cut as drawn${drawnName !== undefined ? ` by ${say.quoted(drawnName)}` : ""}: up to ${mmShort(drawn.most)} mm`,
        row: { label: drawnName !== undefined ? `${label} · by ${say.quoted(drawnName)}` : label, value: `up to ${mmShort(drawn.most)} mm` },
        place: placeOf(placeWords(drawn.at, side.face, true, side.angle)),
        figures: { step: drawnName !== undefined ? say.quoted(drawnName, false) : undefined, amount: `${mmShort(drawn.most)} mm` },
        title: `${drawnName !== undefined ? say.quoted(drawnName, false) : "An operation on drawn shapes"}, cut from ${side.sideName}, took ${mmShort(drawn.most)} mm out of the part${placeWords(drawn.at, side.face, true, side.angle)}: an inlay or an engraving over it, as meant.`,
        go: say.toStep(drawn.stepId),
      });
    }
    const left = side.end?.left;
    // Material left that is only the web between the sides is what the row "Left between the sides" says: not a second thing to say.
    const onlyTheWeb = !!left && !!between && between.between.includes(side.side) && usable(between.thickest) && Math.abs(left.most - between.thickest) < 0.01;
    if (left && usable(left.most) && !onlyTheWeb) {
      const onEdge = isEdgeFace(side.face);
      const { drill, rest } = splitLeft(side, onEdge && edge ? edge.drilled(side.face!) : []);
      // While the outline is not cut, what stands over an edge is mostly the stock round the part: said quietly, and not counted.
      if (rest && onEdge && edge?.outlineNotCut) {
        facts.push({
          key: `side${side.side}-left`,
          tone: "quiet",
          text: `${label} · Uncut over the ${side.angle === undefined ? "edge" : "face"}: up to ${mmShort(rest.most)} mm`,
          row: { label: `${label} · Uncut over the ${side.angle === undefined ? "edge" : "face"}`, value: `up to ${mmShort(rest.most)} mm` },
          place: placeOf(placeWords(rest.at, side.face, rest.deepest, side.angle)),
          figures: { amount: `${mmShort(rest.most)} mm`, seen: `${label}, seen from the ${sideFace(side.face!, side.angle)}` },
          title: `Seen from the ${sideFace(side.face!, side.angle)}, material stands over the part by up to ${mmShort(rest.most)} mm${placeWords(rest.at, side.face, rest.deepest, side.angle)}. The outline is not cut yet, so most of it is the stock around the part.`,
          go: say.toEnd,
        });
      } else if (rest) {
        facts.push({
          key: `side${side.side}-left`,
          tone: "plain",
          text: `${label} · Material left: up to ${mmShort(rest.most)} mm${rest.places ? ` in ${plural(rest.places, "place", "places")}` : ""}`,
          row: { label: rest.places ? `${label}, ${plural(rest.places, "place", "places")}` : label, value: `up to ${mmShort(rest.most)} mm` },
          place: placeOf(placeWords(rest.at, side.face, rest.deepest, side.angle)),
          figures: { amount: `${mmShort(rest.most)} mm`, seen: `${label}, ${seen.replace(/^S/, "s")}` },
          title: `${seen}, material stands over the part's level faces by up to ${mmShort(rest.most)} mm${placeWords(rest.at, side.face, rest.deepest, side.angle)}.`,
          go: say.toEnd,
        });
      }
      if (drill) {
        facts.push({
          key: `side${side.side}-drill-left`,
          tone: "quiet",
          text: `${label} · Left by a drill's point: up to ${mmShort(drill.most)} mm`,
          row: { label: `${label} · Left by a drill's point`, value: `up to ${mmShort(drill.most)} mm` },
          place: placeOf(placeWords(drill.at, side.face, true, side.angle)),
          figures: { amount: `${mmShort(drill.most)} mm`, seen: label },
          title: "A drill's point is a cone: it leaves this at the corner of the hole's flat floor. A flat end mill takes it.",
          go: say.toEnd,
        });
      }
    }
    const sloped = side.end?.leftSloped;
    if (sloped && usable(sloped.most)) {
      facts.push({
        key: `side${side.side}-sloped`,
        tone: "plain",
        text: `${label} · Material left on slopes: up to ${mmShort(sloped.most)} mm`,
        row: { label: `${label} · On slopes`, value: `up to ${mmShort(sloped.most)} mm` },
        place: placeOf(placeWords(sloped.at, side.face, true, side.angle)),
        figures: { amount: `${mmShort(sloped.most)} mm`, seen: `${label}, ${seen.replace(/^S/, "s")}` },
        title: `${seen}, material stands on sloped or curved faces by up to ${mmShort(sloped.most)} mm${placeWords(sloped.at, side.face, true, side.angle)}. A pocket down to the part cuts it as stairs, and Finish to the model goes over those, but for corners its ball does not get into.`,
        go: say.toEnd,
      });
    }
    if (side.face === null && faults.length + facts.length === rowsBefore && cleanSlant(side, sides, unchecked)) {
      facts.push({ key: `side${side.side}-clean`, tone: "quiet", text: `${label} · As the part has it`, title: `${seen}, nothing is found cut into the part or left over it.` });
    }
  }
  return { faults, facts };
}

/**
 * True where the core's answer for a slant side is that nothing differs: it has the end of that side with nothing in it, and neither
 * it nor another side at the same angle is named as not checked. A side with no answer is not clean.
 */
function cleanSlant(side: SideChecked, sides: readonly SideChecked[], unchecked: readonly number[]): boolean {
  const { end, tied, faced, drawn } = side;
  if (!end || tied || faced || drawn || end.left || end.leftSloped || end.cutInto) return false;
  return !sides.some((one) => one.face === null && one.angle === side.angle && (one.notChecked || unchecked.includes(one.side)));
}

/** The one quiet row for sides that have nothing to say. */
export function cleanSides(count: number): CardLine {
  return { key: "sides-clean", tone: "quiet", text: count === 2 ? "Both sides are as the part has them" : "Every side is as the part has it" };
}

/** A length along an edge, short: whole millimetres from 10 on, a tenth below ("40", "2.5"). */
function lengthShort(mm: number): string {
  return mm >= 10 ? `${Math.round(mm)}` : mmShort(Math.round(mm * 10) / 10);
}

/** Where, in a row of the table, whole millimetres: "X 10, Y 30". */
function placeShort(at: [number, number]): string {
  return `X ${Math.round(at[0])}, Y ${Math.round(at[1])}`;
}

/** One place that joins, as a row of the table: what holds it (and where, as a muted second line), how thick. */
export function joinedRow(joint: Joint): JoinedRow {
  const at = placeShort(joint.at);
  if (joint.kind === "tab") {
    const holds = perhapsWords(joint.perhapsCutThrough);
    // The core gives `left` for every tab (what stands of it, 0 where nothing), but says it was cut into only with `cutIntoFrom`: a tab
    // that stands as cut reads as its thickness, whatever `thinnest` says of the cells round it.
    const asCut = joint.asCut ?? joint.thickest;
    const cut = joint.cutIntoFrom !== undefined;
    const left = joint.left ?? 0;
    // What is left of a tab cut into is said to a figure of its own, and held to the same rule.
    const perhaps = cut && left > 0 ? perhapsWords(joint.perhapsCutThrough || (usable(joint.leftSaidTo) && left <= joint.leftSaidTo)) : holds;
    const thick = !cut ? `${mmOne(asCut)} mm` : left > 0 ? `${mmOne(left)} of ${mmOne(asCut)} mm${toWords(joint.leftSaidTo)}` : `nothing left of ${mmOne(asCut)} mm`;
    return { what: cut ? `Tab, cut into from side ${joint.cutIntoFrom}` : "Tab", at, thick: `${thick}${perhaps}` };
  }
  // Two thicknesses in one figure are said to the further of the two.
  const thick = Math.abs(joint.thickest - joint.thinnest) < 0.005 ? `${mmShort(joint.thickest)} mm` : `${mmShort(joint.thinnest)} to ${mmShort(joint.thickest)} mm`;
  return {
    what: `Other material, ${lengthShort(joint.length)} mm long`,
    at,
    thick: `${thick}${toWords(furthest(joint.saidTo, joint.thickestSaidTo))}${perhapsWords(joint.perhapsCutThrough)}`,
  };
}

/**
 * The one row of what still joins a part after the last step, which opens a table of the places. `lineText` is what the part's line
 * over the 3D view says: the thinnest as well. Null where nothing joins it.
 */
export function stillJoinedRow(joined: StillJoined | undefined, say: Say, model = 0): (CardLine & { table: JoinedTable }) | null {
  if (!joined || joined.places < 1) return null;
  const kinds = [joined.tabs > 0 ? plural(joined.tabs, "tab", "tabs") : "", joined.others > 0 ? plural(joined.others, "other", "others") : ""].filter(Boolean).join(", ");
  // A listed place perhaps cut through may join nothing: the line says so, and warns.
  const doubted = joined.list.some((j) => j.perhapsCutThrough);
  const perhaps = !doubted ? "" : joined.places === 1 ? PERHAPS : ", some perhaps cut through";
  const counted = `Still joined in ${plural(joined.places, "place", "places")}${kinds ? `: ${kinds}` : ""}`;
  const thinnest = usable(joined.thinnest) ? `, the thinnest ${mmShort(joined.thinnest)} mm${toWords(joined.saidTo)}` : "";
  const text = `${counted}${perhaps}`;
  return {
    key: "joined",
    tone: doubted ? "check" : "plain",
    text,
    row: { label: `Still joined${kinds ? `: ${kinds}` : ""}`, value: `in ${plural(joined.places, "place", "places")}${perhaps}` },
    lineText: `${counted}${thinnest}${perhaps}`,
    figures: { count: joined.places, perhaps: doubted },
    title: `After the last step, material still runs from the part to the rest of the stock in ${plural(joined.places, "place", "places")}. Tabs are as meant; other material is left beside the part and holds it too.`,
    go: say.toEnd,
    table: { rows: joined.list.map(joinedRow), more: joined.more, model },
  };
}

/** What a step that stops short of another side's cut says in its panel, under Depth. */
export function shortOfWords(short: ShortOf | undefined): string | null {
  if (!short || !usable(short.shortBy) || !usable(short.meets)) return null;
  return `${mmShort(short.shortBy)} mm${short.saidTo !== undefined ? `${toWords(short.saidTo)},` : ""} short of the cut from side ${short.fromSide}. ${mmShort(short.meets)} mm meets it.`;
}

/**
 * What a step with tabs says under its Tabs once the list is done: how many are cut into, from which side, and what is left. A
 * fault only where nothing is left of a tab. Null where every tab stands whole.
 */
export function tabsHeldWords(held: TabsHeld | undefined): { text: string; warn: boolean } | null {
  if (!held || held.tabs < 1) return null;
  const cut = held.tabs - held.whole;
  if (cut < 1) return null;
  // `cutInto` lists the first few only: with more behind them, what the listed say of the sides and of the least left may not hold of
  // the rest, so only the counts, which are of all of them, are said.
  const listed = held.more === 0;
  const sides = !listed ? [] : held.cutInto.flatMap((t) => (t.side !== undefined ? [t.side] : []));
  const from = sides.length > 0 ? ` from ${sidesWords(sides)}` : "";
  const lefts = !listed ? [] : held.cutInto.flatMap((t) => (t.left !== null && usable(t.left) ? [{ left: t.left, saidTo: t.saidTo }] : []));
  // The least left, of those as little the one said to the furthest.
  const least = lefts.length > 0 ? lefts.reduce((m, t) => (t.left < m.left || (t.left === m.left && (t.saidTo ?? 0) > (m.saidTo ?? 0)) ? t : m)) : null;
  const to = toWords(least?.saidTo);
  // A tab perhaps cut through is a fault whether or not all are listed; how many only where all are.
  const doubted = held.cutInto.filter((t) => t.perhapsCutThrough).length;
  const perhaps = doubted === 0 ? "" : cut === 1 ? PERHAPS : listed ? `, ${doubted} perhaps cut through` : ", some perhaps cut through";
  const tail =
    held.gone > 0
      ? `, nothing left of ${held.gone === cut ? (cut === 1 ? "it" : "them") : `${held.gone} of them`}`
      : least !== null
        ? cut === 1
          ? `, ${mmShort(least.left)} mm${to ? `${to},` : ""} left`
          : `, the least left ${mmShort(least.left)} mm${to}`
        : "";
  return { text: `After the last step: ${cut} of ${plural(held.tabs, "tab", "tabs")} cut into${from}${tail}${perhaps}.`, warn: held.gone > 0 || doubted > 0 };
}

/**
 * The words under a step's Depth and Tabs, from what the stock was last worked out to be. Nothing where it is not worked out, was
 * worked out for another project than the one now (its numbers would not be this step's), or the step says nothing.
 */
export function stepAfterWords(
  timeline: { project: unknown; result: { steps: { stepId: string; shortOf?: ShortOf; tabsHeld?: TabsHeld }[] } | null } | null,
  project: unknown,
  stepId: string,
): { short: string | null; tabs: { text: string; warn: boolean } | null } {
  const step = timeline && timeline.project === project ? timeline.result?.steps.find((s) => s.stepId === stepId) : undefined;
  return { short: shortOfWords(step?.shortOf), tabs: tabsHeldWords(step?.tabsHeld) };
}
