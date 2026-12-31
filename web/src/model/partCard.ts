// What the list came to for one part, as its card says it: a few short facts, each only where there is something to say, and what
// a click on each leads to. The sentences are on hover. Free of the window; the part's row in the layers, opened
// (components/PartRow.tsx), draws it.
//
// With no turn there is one line to a kind of fact: the part cut loose, a cut by a tied step, by a drawn step or by none known, the parts
// it overlaps, what is to cut, the outline held, material left, and material left on slopes. After a turn each side says rows of its own,
// so there is no fixed most.

import { anglesOfPlacing } from "./turnAngles";
import type { Design, Found, PartChecked, PlacedModel, Project, ShapeJudged, StockTimeline } from "../core/types";
import { changeLayer, layersOf, pickable, shapesOn } from "../state/layers";
import { partsLayer } from "../state/arrange";
import { wholePartOf } from "./levels";
import { kindWord, partLayer } from "./features";
import type { Action } from "../state/store";
import { hasAgainst } from "./againstSeen";
import { partWords, type Named } from "./partName";
import { smallestSaid } from "./smallest";
import { cleanSides, leftBetweenRow, sideRows, stillJoinedRow, type JoinedTable, type Say } from "./between";
import { fromSideLine, sideToCutLines } from "./sideLines";
import { otherFaceComesUp } from "./shapeFaces";
import { NOT_CHECKED_KEY, somethingUnsaid, TONES, unsaidRows } from "./notChecked";
import { sidesNotMade } from "./sidesNotMade";
import { sidesOf } from "./undersideWaits";
import type { Figures, HelpKind } from "./cardGroups";
import { isInlay } from "../state/model";
import { drilledHoles, type EdgeParts } from "./sideLeft";
import { turnedWords } from "./slant";
import { cutAsTurned, turnedRows } from "./turnedCard";
import { farHeld } from "./turningNew";
import { facedRow } from "./facedCard";
import { leftSaidRound, saidRound, shapesToSay, stemAtTheFarEnd } from "./turnedParts";

/** Where a click on a line leads: the stock at a point of the list, with the colours on where there are any, or shapes lit in the drawing. */
export type Go = { to: "stock"; at: number; colours: boolean } | { to: "shapes"; ids: number[]; side?: number };

/** One thing the card says. A check is marked with the ▲ and is something to mend; plain is a fact; quiet is no news. */
export interface CardLine {
  key: string;
  text: string;
  tone: "check" | "plain" | "quiet";
  /** The longer sentence, for whoever points at it. */
  title?: string;
  go?: Go;
  /** The words of the button that works the stock out, where the line says there is nothing to go by yet. */
  action?: string;
  /** What the part's line over the 3D view says in its place, where that is not the row's words. */
  lineText?: string;
  /** The places a row opens into: what still joins a part. */
  table?: JoinedTable;
  /** The words as the part's opened row sets them, a label at the left and a value at the right; `text` whole where there is none. */
  row?: { label: string; value?: string };
  /** Where on the part it is, as the sentence behind the line says it. */
  place?: string;
  /** What sort of fact it is, where its key does not tell (`helpOf`). */
  help?: HelpKind;
  /** Its numbers and names, for the tip and its picture. */
  figures?: Figures;
}

/** What the card says of a part. */
export type Card =
  /** Nothing: no list to go through, a list from a core that does not say it, or a part that is not among its parts. */
  | { state: "nothing" }
  /** The stock is not worked out: say so, with the button that does it. */
  | { state: "notWorked"; text: string; action: string }
  /** It was called off. */
  | { state: "calledOff"; text: string; action: string }
  /** It could not be worked out: the first error on hover. */
  | { state: "failed"; text: string; title: string; action: string }
  /** The stock was worked out for the project as it was: the numbers are not given as if they were now. */
  | { state: "stale"; text: string; action: string }
  /** The part could not be held against the stock; `bring`: its STEP file is missing, and the user can bring it. */
  | { state: "unchecked"; text: string; title: string; bring: boolean }
  | { state: "checked"; lines: CardLine[] };

/** The longest a name is in a line, letters; more is cut with an ellipsis, and is whole on hover. */
const NAME = 24;

/** A name in quotes: a quote inside it is made a single one, so that the quoting is not doubled; shortened when `short`. */
export function quoted(name: string, short = true): string {
  const plain = name.replaceAll('"', "'");
  return `"${short && plain.length > NAME ? `${plain.slice(0, NAME - 1).trimEnd()}…` : plain}"`;
}

const usable = (n: unknown): n is number => typeof n === "number" && Number.isFinite(n);

/** Millimetres of material or of a cut: one decimal, two under a tenth. */
export function depth(mm: number): string {
  return mm < 0.1 ? mm.toFixed(2) : mm.toFixed(1);
}

/** An area, mm². */
function area(mm2: number): string {
  return !usable(mm2) ? "an area" : mm2 < 0.1 ? "under 0.1 mm²" : `${mm2 < 100 ? mm2.toFixed(1) : Math.round(mm2)} mm²`;
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** Why a part is not checked, in a few words; the core's sentence is the title. */
function whyShort(part: PartChecked): string {
  const why = part.why;
  if (why === "notHere") return "Not checked: STEP file missing";
  if (why === "noRoom") return "Not checked: too much to compare";
  if (why === "tooHigh") return "Not checked: higher than the stock";
  if (why && typeof why === "object") return "Not checked: the STEP file could not be read";
  return "Not checked";
}

/** Where a difference is deepest, for a hover: nothing where the core did not say. */
function where(found: Found): string {
  const [x, y] = found.at ?? [];
  const at = usable(x) && usable(y) ? `, deepest at X ${x.toFixed(1)} Y ${y.toFixed(1)} mm` : "";
  return `${at}${usable(found.area) ? `, over about ${area(found.area)}` : ""}`;
}

/** Place words as a line keeps them: without the comma they are joined to a sentence with. */
export function placeOf(words: string): string | undefined {
  return words.replace(/^, /, "").trim() || undefined;
}

/**
 * What the stock taken through the list came to for this part. `timeline` is what the store keeps, with the project it was worked
 * out for; `project` is the one now; `calledOff` is that the run was called off. Every field the core may not give (an older one)
 * is allowed to be missing.
 */
export function cardOf(timeline: { project: Project; result: StockTimeline | null; errors?: string[] } | null, project: Project, model: PlacedModel, calledOff = false): Card {
  if (project.steps.length === 0) return { state: "nothing" };
  if (!timeline) {
    return calledOff ? { state: "calledOff", text: "Cancelled: the stock is not worked out", action: "Work it out" } : { state: "notWorked", text: "The stock is not worked out yet", action: "Work it out" };
  }
  if (!timeline.result) {
    const error = timeline.errors?.[0];
    return error === undefined ? { state: "notWorked", text: "The stock is not worked out yet", action: "Work it out" } : { state: "failed", text: "The stock could not be worked out", title: error, action: "Try again" };
  }
  if (timeline.project !== project) return { state: "stale", text: "The project has changed since the stock was worked out", action: "Work it out again" };
  const result = timeline.result;
  const part = result.models?.find((m) => m.model === model.id);
  if (!part) return { state: "nothing" };
  if (typeof part.unchecked === "string") return { state: "unchecked", text: whyShort(part), title: part.unchecked, bring: part.why === "notHere" };

  const end = result.steps.length;
  const smallest = usable(result.smallest) ? result.smallest : smallestSaid(project);
  const names = new Map(timeline.project.steps.map((s) => [s.id, s.name]));
  const colours = hasAgainst(result);
  const final = part.end ?? { left: null, leftSloped: null, cutInto: null };
  /** A click to the stock after a step; to the end of the list where the step is gone, but only where something stands there. */
  const toStep = (stepId: string): Go | undefined => {
    const index = result.steps.findIndex((s) => s.stepId === stepId);
    if (index >= 0) return { to: "stock", at: index + 1, colours };
    return usable(final.cutInto?.most) ? { to: "stock", at: end, colours } : undefined;
  };
  const toEnd: Go = { to: "stock", at: end, colours };
  /** A step's whole name in quotes, for a tip. */
  const whole = (id: string) => {
    const name = names.get(id);
    return name !== undefined ? quoted(name, false) : undefined;
  };
  // The rows: faults first, then what is still to cut as one line, then the plain facts. One line to a row.
  const faults: CardLine[] = [];
  const facts: CardLine[] = [];
  // In a list with a turn each side says its own; the rows of the list as a whole (what a step took, what is left) are not said twice.
  const turned = (part.sides?.length ?? 0) > 0;
  const say: Say = {
    names,
    quoted,
    unaccounted: (side) => unaccountedCut(side as PartChecked, smallest),
    // What a side shows may then be that cut: it is said all the same, as perhaps that.
    perhapsTurned: cutAsTurned(part) || !!part.notCheckedRoundSteps?.length,
    toStep,
    toEnd,
  };

  // A step cut the part free of the stock and nothing holds it at the end: the worst there is.
  const loose = (part as PartChecked & { cutLoose?: CutLoose | null }).cutLoose;
  if (loose && typeof loose.stepId === "string") {
    const name = names.get(loose.stepId);
    const index = result.steps.findIndex((s) => s.stepId === loose.stepId);
    const near = Array.isArray(loose.at) && usable(loose.at[0]) && usable(loose.at[1]) ? ` near X ${loose.at[0].toFixed(1)} Y ${loose.at[1].toFixed(1)} mm` : "";
    // Of a step at a slant the place is on the page of the bar turned so, not in the drawing's frame.
    const side = result.steps[index]?.side;
    const turnedTo = near && side?.face === null ? ` ${turnedWords(side.angle)}` : "";
    faults.push({
      key: "loose",
      tone: "check",
      text: `Cut loose by ${name !== undefined ? quoted(name) : "a step"}: nothing holds it`,
      place: placeOf(`${near}${turnedTo}`),
      figures: { step: whole(loose.stepId), tabs: tabsStep(timeline.project.steps.find((s) => s.id === loose.stepId)) },
      title: `${name !== undefined ? quoted(name, false) : "A step"} cuts the part free of the stock, about ${area(loose.area)}${near}${turnedTo}, and nothing holds it at the end of the list: it is loose once cut and can be thrown by the tool.`,
      go: { to: "stock", at: index >= 0 ? index + 1 : end, colours },
    });
  }

  // What was cut into the part, and by whom. Of a step the worst it ever took: the part may have been filled again since.
  const worst = (found: (Found & { stepId: string }) | null | undefined) => (found && usable(found.most) ? found : null);
  const tied = worst(part.tied);
  const drawn = worst(part.drawn);
  if (tied && !turned) {
    const name = names.get(tied.stepId);
    faults.push({
      key: "tied",
      tone: "check",
      text: `Cut into by ${name !== undefined ? quoted(name) : "an operation with depths from the part"}: up to ${depth(tied.most)} mm`,
      place: placeOf(where(tied)),
      figures: { step: whole(tied.stepId), by: "step", amount: `${depth(tied.most)} mm` },
      title: `${name !== undefined ? `${quoted(name, false)}, an operation with depths from the part, ` : "An operation with depths from the part "}took ${depth(tied.most)} mm out of the part${where(tied)}. The picture after that step shows it. The file is still given.`,
      go: toStep(tied.stepId),
    });
  }
  if (part.faced && usable(part.faced.most) && !turned) faults.push(facedRow(part.faced, { names, quoted, toStep }, `${depth(part.faced.most)} mm`, where(part.faced)));
  // A cut standing at the end that no step named accounts for: where none is named, or where it is deeper than the worst of them.
  const standing = unaccountedCut(part, smallest);
  // Seen from above, a part cut as the bar turned may show that cut, or a deeper one that nothing explains: it is said either way.
  const unlooked = (part.notCheckedRoundSteps?.length ?? 0) > 0;
  if (standing && !turned && (cutAsTurned(part) || unlooked)) {
    faults.push({
      key: "cut",
      tone: "check",
      text: `Cut into, perhaps as the bar turned: up to ${depth(standing.most)} mm`,
      place: placeOf(where(standing)),
      figures: { by: "perhaps", amount: `${depth(standing.most)} mm` },
      title: `Seen from above the stock stands below the part${where(standing)}, which may be what was cut while the bar turned.`,
      go: toEnd,
    });
  } else if (standing && !turned) {
    faults.push({
      key: "cut",
      tone: "check",
      text: `Cut into, by no step known: up to ${depth(standing.most)} mm`,
      place: placeOf(where(standing)),
      figures: { by: "unknown", amount: `${depth(standing.most)} mm` },
      title: `The stock stands below the part${where(standing)}, deeper than any step named took it.`,
      go: toEnd,
    });
  }
  // What was found round the bar, where a step turned it as it cut: of the whole part, whatever sides the list has.
  const farStem = stemAtTheFarEnd(result, timeline.project, model) && farHeld(timeline.project);
  const round = turnedRows(result, part, model, timeline.project.steps, { quoted, depth, toStep, toEnd }, (part.notCheckedOn?.length ?? 0) > 0, farStem);
  faults.push(...round.faults);

  // The parts that hold the same material, in one line.
  const overlaps = (result.overlaps ?? []).filter((o) => o.models.includes(model.id));
  if (overlaps.length > 0) {
    // The parts as the project had them: two of one name are told apart by where each lies.
    const placed = (timeline.project.design?.models ?? []) as Named[];
    const named = overlaps.map((o) => {
      const other = o.models[0] === model.id ? o.models[1] : o.models[0];
      return {
        short: partWords(placed, other, "another part", quoted),
        whole: partWords(placed, other, "another part", (n) => quoted(n, false)),
        area: o.area,
        at: o.at,
      };
    });
    faults.push({
      key: "overlap",
      tone: "check",
      text: overlaps.length === 1 ? `Overlaps ${named[0].short}: ${area(named[0].area)}` : `Overlaps ${overlaps.length} parts`,
      figures: { count: overlaps.length, amount: overlaps.length === 1 ? area(named[0].area) : undefined },
      title: `Holds the same material as ${named.map((n) => `${n.whole}, about ${area(n.area)}${usable(n.at?.[0]) && usable(n.at?.[1]) ? ` near X ${n.at[0].toFixed(1)} Y ${n.at[1].toFixed(1)} mm` : ""}`).join("; ")}. Each is held to the stock on its own.`,
    });
  }

  // What is still to cut, as one line.
  // Once a turn brings the underside up each side says its own: the first side's line says so, and the others follow it.
  const stepSides = project.design ? sidesOf(project) : [];
  const twoFaced = otherFaceComesUp(stepSides);
  // Not what was turned, nor the outline the parting off's row speaks for.
  const shapes = shapesToSay(result, part, project);
  const first = toCutLine(shapes, project);
  const todo = twoFaced && first ? { ...first, text: `Side 1 · ${first.text}`, row: first.row && { ...first.row, label: `Side 1 · ${first.row.label}` }, go: first.go && first.go.to === "shapes" ? { ...first.go, side: 1 } : first.go } : first;
  const otherSides = twoFaced && project.design ? [...sideToCutLines(project.design, model.id, stepSides, project.steps, first), fromSideLine(project.design, model.id, stepSides)].filter((line): line is CardLine => line !== null) : [];
  // What the check did not say of a side where the part as its edge sees it was not at hand: a quiet line where the fact would be (see `notChecked.ts`), a ▲ where it is made one.
  const unsaid = unsaidRows(part, TONES, sidesNotMade(result, part, (id) => {
    const name = names.get(id);
    return name !== undefined ? quoted(name, false) : "A step";
  }));
  faults.push(...unsaid.filter((line) => line.tone === "check"));
  // After a turn what still joins the part is said place by place; a part cut loose, or a list with no turn, keeps the outline's row.
  const joined = turned && !loose ? stillJoinedRow(part.stillJoined, say, Math.max(0, result.models?.indexOf(part) ?? 0)) : null;
  const held = turned && !loose ? joined : heldOutlineRow(shapes, project);
  const between = turned ? leftBetweenRow(part.leftBetween, say) : null;
  const edge: EdgeParts = {
    outlineNotCut: (part.shapes ?? []).some((s) => s.kind === "outline" && s.verdict === "notCut"),
    drilled: (face) => drilledHoles(project, model.id, face, (id) => result.steps.some((s) => s.stepId === id && (s.errors?.length ?? 0) === 0)),
  };
  const eachSide = turned ? sideRows(part.sides ?? [], say, part.leftBetween, edge, part.notCheckedOn) : { faults: [], facts: [] };
  if (between) faults.push(between);
  faults.push(...eachSide.faults);
  // Nothing to say of any side (what is left between them is said by its own row): one quiet line, after what joins.
  // Not where a side was not checked: "every side is as the part has it" would read as nothing found.
  const sidesClean = turned && eachSide.faults.length === 0 && eachSide.facts.length === 0 && !somethingUnsaid(part) && !cutAsTurned(part) && !unlooked ? [cleanSides(part.sides?.length ?? 0)] : [];
  facts.unshift(...eachSide.facts);

  // What a drawn step did, plainly; material left; material on slopes.
  if (drawn && !turned) {
    const name = names.get(drawn.stepId);
    facts.push({
      key: "drawn",
      tone: "plain",
      text: `Cut as drawn${name !== undefined ? ` by ${quoted(name)}` : ""}: up to ${depth(drawn.most)} mm`,
      row: { label: name !== undefined ? `By ${quoted(name)}` : "Cut as drawn", value: `up to ${depth(drawn.most)} mm` },
      place: placeOf(where(drawn)),
      figures: { step: whole(drawn.stepId), amount: `${depth(drawn.most)} mm` },
      title: `${name !== undefined ? `${quoted(name, false)}, an operation on drawn shapes, ` : "An operation on drawn shapes "}took ${depth(drawn.most)} mm out of the part${where(drawn)}: an inlay or an engraving over it, as meant. The picture after that step shows it.`,
      go: toStep(drawn.stepId),
    });
  }
  // Seen from above, what is left round the bar shows again: its own lines say it, where they are of the same material, all of it.
  if (!turned && usable(final.left?.most) && !leftSaidRound(final.left, part, project, smallest)) {
    const places = part.places?.count;
    facts.push({
      key: "left",
      tone: "plain",
      // The area of all the places says how little it may be: the corners a round bit leaves are many and small.
      text: `Material left: up to ${depth(final.left.most)} mm${places ? ` in ${plural(places, "place", "places")}${usable(part.places?.area) ? `, ${area(part.places.area)} in all` : ""}` : ""}`,
      row: { label: places ? `On level faces, ${plural(places, "place", "places")}${usable(part.places?.area) ? `, ${area(part.places.area)} in all` : ""}` : "On level faces", value: `up to ${depth(final.left.most)} mm` },
      place: placeOf(where(final.left)),
      figures: { amount: `${depth(final.left.most)} mm` },
      title: `Material stands over the part's level faces by up to ${depth(final.left.most)} mm${where(final.left)}.`,
      go: toEnd,
    });
  }
  // On slopes the deepest is enough: the lines round the bar give the most that stands anywhere on the part.
  if (!turned && usable(final.leftSloped?.most) && !saidRound(final.leftSloped, part, project, smallest)) {
    facts.push({
      key: "sloped",
      tone: "plain",
      text: `Material left on slopes: up to ${depth(final.leftSloped.most)} mm`,
      row: { label: "On slopes", value: `up to ${depth(final.leftSloped.most)} mm` },
      place: placeOf(where(final.leftSloped)),
      figures: { amount: `${depth(final.leftSloped.most)} mm` },
      title: `Material stands on sloped or curved faces by up to ${depth(final.leftSloped.most)} mm${where(final.leftSloped)}. A pocket down to the part cuts it as stairs, and Finish to the model goes over those, but for corners its ball does not get into.`,
      go: toEnd,
    });
  }
  const lines = [...faults, ...(todo ? [todo] : []), ...otherSides, ...(held ? [held] : []), ...sidesClean, ...unsaid.filter((line) => line.tone !== "check"), ...round.unchecked, ...facts, ...round.facts];
  if (lines.length === 0) lines.push({ key: "none", tone: "quiet", text: "The stock is as the part has it", title: `Nothing differs by ${depth(smallest)} mm or more.` });
  return { state: "checked", lines };
}

/**
 * The cut standing below a part at the end of the list that no step named accounts for: where no step tied to the model, no Facing and
 * no other drawn step is named for it, or where it is deeper than the worst of them by the smallest difference said or more. Null where
 * there is none. The card and an agent's answers both say it by this.
 */
export function unaccountedCut(part: PartChecked, smallest: number): Found | null {
  const standing = part.end?.cutInto;
  if (!standing || !usable(standing.most)) return null;
  const tied = part.tied && usable(part.tied.most) ? part.tied.most : null;
  const faced = part.faced && usable(part.faced.most) ? part.faced.most : null;
  const drawn = part.drawn && usable(part.drawn.most) ? part.drawn.most : null;
  if (tied === null && faced === null && drawn === null) return standing;
  return standing.most >= Math.max(tied ?? 0, faced ?? 0, drawn ?? 0) + smallest ? standing : null;
}

/** Whether a step is one that leaves tabs where asked: a contour or an inlay. */
function tabsStep(step: Project["steps"][number] | undefined): boolean {
  return !!step?.task && (step.task.type === "contour" || isInlay(step.task));
}

/** What kind a shape is, for a hover. A wall other than the outline that is judged by the material beside it is a way through. */
function kindName(shape: ShapeJudged, count: number): string {
  const one = shape.kind !== "outline" && shape.wall !== null ? "way through" : shape.kind === "area" ? "area" : kindWord(shape.kind);
  return one === "way through" ? (count === 1 ? one : "ways through") : count === 1 ? one : `${one}s`;
}

/** What a step that cuts a part free of the stock says, as the core gives it: the step, where, and how much. */
export interface CutLoose {
  stepId: string;
  at: [number, number];
  area: number;
}

/**
 * An outline that is held, by tabs or by material left: as meant where it is tabs, so a fact and no part of what is to cut. Not said where
 * another outline is not cut at all, which is the worse of the two and is said.
 */
export function heldOutlineRow(shapes: ShapeJudged[] | undefined, project: Project): CardLine | null {
  if (!shapes) return null;
  const outline = shapes.filter((s) => s.kind === "outline");
  const held = outline.filter((s) => s.verdict === "inPart");
  if (held.length === 0 || outline.some((s) => s.verdict === "notCut")) return null;
  const pick = project.design ? pickable(project.design, false) : () => true;
  const ids = held.map((s) => s.shape).filter(pick);
  const places = held.reduce((sum, s) => sum + (usable(s.wall?.places) ? s.wall.places : 0), 0);
  return {
    key: "held",
    tone: "plain",
    text: places > 0 ? `Outline held in ${plural(places, "place", "places")}` : "Outline held",
    row: { label: "Outline held", value: places > 0 ? `in ${plural(places, "place", "places")}` : undefined },
    figures: { count: places > 0 ? places : undefined, hidden: ids.length === 0 },
    title: `The material beside the outline is not cut down to the part's bottom all round: the part is still held to the stock there. If these are your tabs, this is as meant.${ids.length > 0 ? "" : " The part's layer is hidden, so they cannot be lit."}`,
    go: ids.length > 0 ? { to: "shapes", ids } : undefined,
  };
}

/**
 * What is still to cut of a part's shapes, as one line: "To cut: the outline and 8 shapes", "To cut: 3 shapes, 1 partly cut"; where
 * the outline is the only thing, in its own words ("Outline not cut yet"). An outline held is no part of it: see `heldOutlineRow`. Null where nothing is. The
 * kinds are on hover.
 */
export function toCutLine(shapes: ShapeJudged[] | undefined, project: Project): CardLine | null {
  if (!shapes) return null;
  // Shapes on a hidden layer cannot be lit, and a click on them leads nowhere.
  const pick = project.design ? pickable(project.design, false) : () => true;
  const goTo = (list: ShapeJudged[]): { go?: Go; hidden: string } => {
    const ids = list.map((s) => s.shape).filter(pick);
    return ids.length > 0 ? { go: { to: "shapes", ids }, hidden: "" } : { hidden: " The part's layer is hidden, so they cannot be lit." };
  };
  const outline = shapes.filter((s) => s.kind === "outline");
  const outlineNot = outline.filter((s) => s.verdict === "notCut");
  const rest = shapes.filter((s) => s.kind !== "outline");
  const notCut = rest.filter((s) => s.verdict === "notCut");
  const partly = rest.filter((s) => s.verdict === "inPart");

  // The outline alone, in its own words: not cut is the worse of the two.
  if (notCut.length + partly.length === 0) {
    if (outlineNot.length > 0) {
      const { go, hidden } = goTo(outlineNot);
      return { key: "tocut", tone: "plain", text: "Outline not cut yet", title: `The material beside the outline is not cut down anywhere.${hidden}`, go };
    }
    return null;
  }
  const kinds = (list: ShapeJudged[]) => {
    const counts = new Map<string, { n: number; shape: ShapeJudged }>();
    for (const s of list) {
      const key = kindName(s, 1);
      counts.set(key, { n: (counts.get(key)?.n ?? 0) + 1, shape: s });
    }
    return [...counts.values()].map(({ n, shape }) => plural(n, kindName(shape, 1), kindName(shape, 2))).join(", ");
  };
  const head = [outlineNot.length > 0 ? "the outline" : "", notCut.length > 0 ? plural(notCut.length, "shape", "shapes") : ""].filter(Boolean).join(" and ");
  const partlyWords = partly.length > 0 ? (notCut.length > 0 ? `${partly.length} partly cut` : `${plural(partly.length, "shape", "shapes")} partly cut`) : "";
  const { go, hidden } = goTo([...outlineNot, ...notCut, ...partly]);
  const title = [
    outlineNot.length > 0 ? "The material beside the outline is not cut down anywhere." : "",
    notCut.length > 0 ? `Not cut: ${kinds(notCut)}. Material is left on three quarters of a shape or more, or beside a way through nowhere is it cut down.` : "",
    partly.length > 0 ? `Partly cut: ${kinds(partly)}.` : "",
  ]
    .filter(Boolean)
    .join(" ");
  const todo = [head, partlyWords].filter(Boolean).join(", ");
  return { key: "tocut", tone: "plain", text: `To cut: ${todo}`, row: { label: "To cut", value: todo }, title: title + hidden, go };
}

/**
 * What a click on a line does to the page, as actions for the store's reducer. To the stock: that stage at the point, with the colours
 * on where there are any (the stage is shown whether the drawing is being edited or not, as the stage tabs leave it). To shapes: the
 * drawing, which is no longer edited (its part's layer is locked, and a locked layer's shapes are not picked then) and has no step
 * open, and the shapes selected.
 */
export function goActions(go: Go, now: { arranging: boolean; activeStepId: string | null }): Action[] {
  if (go.to === "stock") {
    return [{ type: "setStage", stage: "timeline" }, { type: "setTimelineAt", at: go.at }, ...(go.colours ? [{ type: "setStockAgainst", on: true } as const] : [])];
  }
  return [
    ...(now.arranging ? [{ type: "setArranging", on: false } as const] : []),
    ...(now.activeStepId !== null ? [{ type: "setActiveStep", id: null } as const] : []),
    { type: "setStage", stage: "drawing" },
    { type: "setSelection", ids: go.ids },
  ];
}

/**
 * What a click on a row of the table of what still joins a part does: on the row already ringed, it clears the ring; on another, it
 * goes to the stock where the row's "Show" goes and rings that place.
 */
export function ringClickActions(table: { model: number }, place: number, go: Go | undefined, ringed: { model: number; place: number } | null, now: { arranging: boolean; activeStepId: string | null }): Action[] {
  if (ringed && ringed.model === table.model && ringed.place === place) return [{ type: "setRingedPlace", place: null }];
  return [...(go ? goActions(go, now) : []), { type: "setRingedPlace", place: { model: table.model, place } }];
}

/** One line of the stock view, and of Export, for a part: its name, and the one thing most worth saying of it. */
export interface PartLine {
  /** The part's id; -1 for the line that says how many more parts there are. */
  model: number;
  /** The part as it is named in a line: in quotes, and told from another of the same name by where it lies. */
  name: string;
  tone: CardLine["tone"];
  text: string;
  title?: string;
  go?: Go;
  /** The words of the button that works the stock out, where there is no verdict to give yet. */
  action?: string;
  /** What was not checked of the part (`notChecked.ts`), said beside the line where the line is of something else: its tone is the pick's, quiet or a warning. */
  unsaid?: { text: string; title?: string; tone: CardLine["tone"] };
}

/**
 * The one line of a card that is worth saying where there is room for one: a fault where there is one (the first), otherwise what is
 * still to cut, otherwise the first plain fact, otherwise that nothing differs. Where the card has no verdict because the stock is not
 * worked out, was called off, failed or is out of date, that, with the button that works it out. Null where the card says nothing.
 */
export function lineOf(card: Card): CardLine | null {
  if (card.state === "unchecked") return { key: "unchecked", tone: "check", text: card.text, title: card.title };
  if (card.state === "notWorked" || card.state === "calledOff" || card.state === "stale") return { key: "state", tone: "quiet", text: card.text, action: card.action };
  if (card.state === "failed") return { key: "state", tone: "check", text: card.text, title: card.title, action: card.action };
  if (card.state !== "checked") return null;
  const first = card.lines.find((l) => l.tone === "check") ?? card.lines.find((l) => l.key === "tocut") ?? card.lines.find((l) => l.key === NOT_CHECKED_KEY) ?? card.lines[0] ?? null;
  // The line over the 3D view may say a row in other words; the row's own are the card's.
  return first?.lineText !== undefined ? { ...first, text: first.lineText, lineText: undefined, table: undefined } : first;
}

/** The most lines of parts there are room for: the faults first, and a word for the rest. */
export const PART_LINES_MOST = 4;

/**
 * A line for each placed part of the project, from the card's own function, in the order of the drawing's parts: `project` is the project
 * as it is now, so that a stock worked out for another says so and is not given as current. Never none for a part where there is a
 * list to work out: a reader sees a verdict, or that there is none. More than four: the faults first, four lines, then how many more.
 */
export function partLines(timeline: { project: Project; result: StockTimeline | null; errors?: string[] } | null, project: Project, calledOff = false): PartLine[] {
  const models = (project.design?.models ?? []) as PlacedModel[];
  const placed = models as unknown as Named[];
  const out: PartLine[] = [];
  for (const model of models) {
    const card = cardOf(timeline, project, model, calledOff);
    const line = lineOf(card) ?? (card.state === "nothing" && project.steps.length > 0 ? { key: "none", tone: "quiet" as const, text: "Not checked: the stock's list says nothing of it" } : null);
    if (!line) continue;
    // The check's fact that it did not look is said whichever line leads: a line of something to cut must not leave it unsaid.
    const unsaid = card.state === "checked" && line.key !== NOT_CHECKED_KEY ? card.lines.find((l) => l.key === NOT_CHECKED_KEY) : undefined;
    out.push({ model: model.id, name: partWords(placed, model.id, model.name, quoted), tone: line.tone, text: line.text, title: line.title, go: line.go, action: line.action, ...(unsaid ? { unsaid: { text: unsaid.text, title: unsaid.title, tone: unsaid.tone } } : {}) });
  }
  if (out.length <= PART_LINES_MOST) return out;
  const ordered = [...out.filter((l) => l.tone === "check"), ...out.filter((l) => l.tone !== "check")];
  const more = out.length - PART_LINES_MOST;
  return [...ordered.slice(0, PART_LINES_MOST), { model: -1, name: "", tone: "quiet", text: `${more} more parts: see Layers` }];
}

/** The lines of parts for what the store holds: its timeline, and the project as it is now. */
export function partLinesFor(state: { timeline: { project: Project; result: StockTimeline | null; errors: string[] } | null; project: Project }, calledOff = false): PartLine[] {
  return partLines(state.timeline, state.project, calledOff);
}

/** What the line of a part says first where the point shown is not the end of the list: the numbers are the end's. */
export function endNote(at: number, count: number): string {
  return at < count ? "At the end of the list: " : "";
}

/** What a "Details" link does: the drawing shown, over which the layers list the parts; the list opens the part's row (`partAsk`). */
export function detailsActions(): Action[] {
  return [{ type: "setStage", stage: "drawing" }];
}

/** The side up as the card says it: by the view of the CAD program the part was drawn in. */
const SIDE_UP: Record<PlacedModel["up"], string> = { "+z": "Top", "-z": "Bottom", "-y": "Front", "+y": "Back", "+x": "Right", "-x": "Left" };

const said = (mm: number) => `${Math.round(mm * 100) / 100 + 0}`;

/**
 * Where a part lies, in one short line for its card: the side up, where its box's lower left corner is on the stock, its turn about
 * the upright where it has one, and its height in the stock: "Top side up · X 20, Y 30 mm · on the bottom". A tilted part has no
 * side up: its angles are said in place of the side and the turn, "Turned X 0°, Y 32.5°, Z 15°".
 */
export function partWhere(model: Pick<PlacedModel, "up" | "tilt" | "turn" | "at" | "lift">): string {
  const { wayUp, turned, position, lift } = whereParts(model);
  return [wayUp, position, ...(turned ? [turned] : []), lift > 0 ? `${said(lift)} mm off the bottom` : "on the bottom"].join(" · ");
}

/** A fact of where a part lies, as a row of its details. */
export interface WhereRow {
  help: "way-up" | "position" | "height";
  figures?: Figures;
  label: string;
  value?: string;
  title?: string;
}

/** Where a part lies, as the rows of its details: the side up with the turn, where it is, and its height off the bottom. */
export function partWhereRows(model: Pick<PlacedModel, "up" | "tilt" | "turn" | "at" | "lift">): WhereRow[] {
  const { wayUp, turned, position, lift } = whereParts(model);
  return [
    { help: "way-up", label: [wayUp, turned].filter(Boolean).join(", ") },
    { help: "position", label: "Position", value: position, figures: { x: `${said(model.at[0])}`, y: `${said(model.at[1])}` }, title: "X and Y are of the lower left corner of its box, from the stock's lower left corner. Change where it lies under Edit, with the part selected." },
    { help: "height", label: "Off the bottom", value: `${said(lift)} mm` },
  ];
}

function whereParts(model: Pick<PlacedModel, "up" | "tilt" | "turn" | "at" | "lift">): { wayUp: string; turned: string; position: string; lift: number } {
  const turn = model.turn ?? 0;
  const lift = model.lift ?? 0;
  const { tilt } = model;
  // Said the simplest way, as the angle fields say it: not as the placing keeps it.
  const angles = tilt ? anglesOfPlacing(model) : undefined;
  return {
    // "Top side up": "top up" and "back up" read as other words.
    wayUp: angles ? `Turned X ${said(angles[0])}°, Y ${said(angles[1])}°, Z ${said(angles[2])}°` : `${SIDE_UP[model.up]} side up`,
    turned: !tilt && turn !== 0 ? `turned ${said(turn)}°` : "",
    position: `X ${said(model.at[0])}, Y ${said(model.at[1])} mm`,
    lift: lift > 0 ? lift : 0,
  };
}

/**
 * What a double click on a row of the layers does, `layer` the row's: a part's row takes the part whole, as its own click does while
 * the drawing is edited, and while shapes are picked its outline with all its levels; a row of drawn shapes selects them all, as its
 * count does. Nothing where that count could not: a hidden layer, a locked one while the drawing is edited, or with a step open,
 * where a click puts a shape into it.
 */
export function layerRowActions(design: Design, layer: number, now: { arranging: boolean; activeStepId: string | null }): Action[] {
  const row = layersOf(design).find((one) => one.id === layer);
  const ids = shapesOn(design, layer);
  const part = partsLayer(design, layer);
  if (!row || now.activeStepId !== null) return [];
  const model = part ? design.models?.find((one) => one.id === row.model) : undefined;
  if (now.arranging && model) return selectPartActions(design, model.id, { edit: false });
  if (ids.length === 0 || row.hidden || (now.arranging && row.locked && !part)) return [];
  const whole = model && !now.arranging ? wholePartOf(design, ids[0]) : null;
  return [{ type: "setSelection", ids: whole !== null ? [whole] : ids }];
}

/**
 * What a click on a part's name in the layers does: the drawing is edited, with the part alone
 * selected. A part whose layer is hidden is shown first, as the layer's eye shows it, so that the part can always be reached. With
 * `edit` false the drawing is edited already, and the selection is left as it is but for the part: `add` adds it to it.
 */
export function selectPartActions(design: Pick<Design, "layers" | "models">, id: number, options: { edit?: boolean; add?: boolean } = {}): Action[] {
  const layer = partLayer(design as Design, id);
  const show: Action[] = layer?.hidden ? [{ type: "editDrawing", update: (p) => (p.design ? { ...p, design: changeLayer(p.design, layer.id, { hidden: false }) } : p) }] : [];
  const pick: Action = { type: "clickPart", id, add: options.add };
  return options.edit === false ? [...show, pick] : [{ type: "setArranging", on: true }, ...show, pick];
}
