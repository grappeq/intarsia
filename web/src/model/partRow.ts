// A part's row in the layers, opened: what the part's card in the panel used to say, as facts and marks, with the state of the
// stock said once at the foot of the list and not for each part. Which rows are open, how many warnings a closed row holds, what a
// click on a part's name does, and the one row another view asks to be shown. Free of the window; the list (components/Layers.tsx)
// draws it.

import type { Design, ModelCheck, PlacedModel, Project, StockTimeline } from "../core/types";
import { allShapesOf, isSlope, partLayer, shapesOf } from "./features";
import { holesBehind, noteMarks, notesTurnedWhole, PLAIN_BEHIND, plainBehind, type NoteMark, type Noted } from "./notes";
import { cardOf, type Card } from "./partCard";
import type { ReadPart } from "./reader";
import { sidesOf } from "./undersideWaits";
import { otherFaceComesUp } from "./shapeFaces";
import { cannotLayOver, unlaidWords } from "./unlaid";
import { turnCounts } from "./undersides";
import { wholeTurned } from "./turnedParts";

/**
 * The marks of a part's shapes: how many are lost first, then what the core found that is no shape. A part of a project kept before
 * parts had shapes has none until they are asked for, and is not said to be behind. `undersideUp`: a turn over in the list brings the
 * underside up, so that what is not reached from above is a fact (`noteMarks`). `unlaid`: the core's words for a part that cannot be laid on
 * its other face while a turn over counts, said as a mark of its own.
 */
export function shapeMarks(design: Design, model: Pick<PlacedModel, "id">, noted: Noted | undefined, undersideUp = false, unlaid: string | null = null): NoteMark[] {
  // A lost one a step holds is lost, a plain edge among them, and one of the underside among them as well.
  const lost = allShapesOf(design, model.id).filter((region) => region.feature?.lost).length;
  const never = !partLayer(design, model.id);
  const out: NoteMark[] = [];
  if (unlaid) out.push({ text: "Cannot be laid over", title: unlaid, help: "cannot-lay-over" });
  if (lost > 0) out.push({ text: `${lost} lost`, title: "Not in the part as it stands now, and used by a step: cut by nothing", help: "lost-shapes", figures: { count: lost } });
  if (!never && noted && holesBehind(noted, design, model.id)) {
    out.push({ text: "Holes not told apart", help: "holes-not-told-apart", title: "Its shapes were written before the app told round holes apart by how they end: through, flat or to a point. Write the shapes anew for that." });
  }
  if (!never && noted && plainBehind(noted, design, model.id)) out.push({ ...PLAIN_BEHIND });
  return [...out, ...(noted ? noteMarks(noted.notes, undersideUp).map((mark) => slopesMark(mark, design, model.id, never)) : [])];
}

/** What the mark of a part's slopes says where the core made slopes of it and the drawing has none: its shapes were written before. */
export const SLOPES_BEHIND = {
  help: "no-slopes",
  text: "No slopes yet",
  title: "Its shapes were written before the app found a part's slopes, which a pocket down to the part can be held to. Write the shapes anew for them.",
} as const;

/**
 * The mark of a part's slopes as the row shows it: "Slopes: 2", counted from the drawing's slopes of the part that are not lost, a fact
 * and no warning, the core's sentence behind it and a click that lights them; where the drawing has none, that its shapes are behind
 * (`SLOPES_BEHIND`). Any other mark as it is, and so is one of sloped faces too small to be shapes.
 */
function slopesMark(mark: NoteMark, design: Design, modelId: number, never: boolean): NoteMark {
  if (mark.slopes === undefined || mark.slopes === 0) return mark;
  const { slopes: _said, ...rest } = mark;
  const ids = shapesOf(design, modelId)
    .filter((region) => isSlope(region.feature) && !region.feature!.lost)
    .map((region) => region.id);
  // Shapes never written, or slopes all lost from the part: the core's count, a fact, with nothing to light.
  const any = shapesOf(design, modelId).some((region) => isSlope(region.feature));
  if (ids.length === 0) return never || any ? { ...rest, quiet: true } : { ...SLOPES_BEHIND };
  const all = shapesOf(design, modelId).filter((region) => !region.feature!.lost).length;
  return { ...rest, text: `Slopes: ${ids.length}`, row: { label: "Slopes", value: `${ids.length} of ${all} shape${all === 1 ? "" : "s"}` }, go: { to: "shapes", ids }, quiet: true, figures: { count: ids.length, all } };
}

/** What the row says of a part whose curves were read coarser than the file has them, to fit the core (`meshToFit`). */
export const SIMPLIFIED = {
  help: "curves-simplified",
  text: "Curves slightly simplified",
  row: { label: "Curves simplified", value: "within 0.01 mm" },
  title: "This part is more detailed than the app can work with, so its curves were simplified a little. They are still within 0.01 mm of your file.",
  quiet: true,
} as const;

/**
 * `SIMPLIFIED` for a placed model whose own body was read coarser, or, placed as the whole file, any body of it. None while its file
 * is not read. A fact of the part as read, so it is said in every state of the project.
 */
export function simplifiedMarks(model: Pick<PlacedModel, "body">, part: Pick<ReadPart, "coarser"> | undefined): NoteMark[] {
  const listed = part?.coarser?.some(({ body }) => model.body === undefined || body === model.body);
  return listed ? [{ ...SIMPLIFIED }] : [];
}

/** What an opened row says of a part beside its size and place: each is a mark or a line of its own. */
export interface PartSays {
  /** The marks of its shapes: `shapeMarks`. */
  marks: readonly NoteMark[];
  /** How many things the core says of how it sits: higher than the stock, past its edge, its underside not cut. */
  checks: number;
  /** That its STEP file is missing or not read, or "". Not said of a part that could not be checked: its card says why. */
  unread: string;
  card: Card;
}

/**
 * How many warnings a part's row holds: one for each mark that is no mere fact (`NoteMark.quiet`), each thing said of how it sits, its file not read, each row of the card
 * marked ▲, and a part that could not be checked (whose file not read is that same thing, and not counted again). The state of the
 * stock is not the part's: the foot of the list says it.
 */
export function partWarnings(says: PartSays): number {
  const unchecked = says.card.state === "unchecked";
  const rows = says.card.state === "checked" ? says.card.lines.filter((line) => line.tone === "check").length : 0;
  return says.marks.filter((mark) => !mark.quiet).length + says.checks + (says.unread && !unchecked ? 1 : 0) + rows + (unchecked ? 1 : 0);
}

/** A count of warnings, as a row's dot is named. */
export const warningWords = (count: number): string => `${count} warning${count === 1 ? "" : "s"}`;

/** What the foot of the list says of the stock, in a few words, with the sentence behind them and the button that works it out. */
export interface StockSaid {
  text: string;
  title: string;
  action: string;
  /** It could not be worked out: a warning, and not only news. */
  warn: boolean;
}

/**
 * The state of the stock, said once for all the parts: `card` is any part's, as the state is the same for each (`cardOf` decides it
 * before it looks for the part). Null where there is a verdict to give per part, or nothing to say: the parts' own rows say that.
 */
export function stockSaid(card: Card): StockSaid | null {
  switch (card.state) {
    case "notWorked":
      return { text: "Stock not worked out", title: `${card.text}: the parts are held against it once it is.`, action: card.action, warn: false };
    case "calledOff":
      return { text: "Working out cancelled", title: card.text, action: card.action, warn: false };
    case "failed":
      return { text: "Working out failed", title: `${card.text}: ${card.title}`, action: card.action, warn: true };
    case "stale":
      return { text: "Stock out of date", title: `${card.text}: what it found of the parts is not said until it is worked out again.`, action: card.action, warn: false };
    default:
      return null;
  }
}

/** What is said of one part, with how many warnings that is and whether its shapes are being written. */
export interface PartSaid extends PartSays {
  marks: NoteMark[];
  /** What the core says of how it sits, each a mark. */
  sits: ModelCheck[];
  writing: boolean;
  warnings: number;
}

/** What the folded list's button says: every warning of every part, and a stock that could not be worked out. */
export interface FoldSaid {
  count: number;
  words: string;
}

/** The warnings the folded list's button stands for: the sum of the rows' own, and one for a stock that could not be worked out. */
export function foldSaid(parts: readonly Pick<PartSaid, "warnings">[], stock: StockSaid | null): FoldSaid {
  const warned = parts.filter((part) => part.warnings > 0);
  const sum = warned.reduce((total, part) => total + part.warnings, 0);
  const failed = stock?.warn === true;
  const onParts = sum > 0 ? `${warningWords(sum)} on ${warned.length} part${warned.length === 1 ? "" : "s"}` : "";
  const words = [onParts, failed ? "the stock could not be worked out" : ""].filter(Boolean).join(", and ");
  return { count: sum + (failed ? 1 : 0), words: words.replace(/^./, (c) => c.toUpperCase()) };
}

/** What `partsSaid` reads of each part beside the project: the core's notes, what it says of how it sits, its file, its writing. */
export interface PartLooks {
  noted(model: PlacedModel): Noted | undefined;
  sits(model: PlacedModel): ModelCheck[];
  /** That its file is missing or not read (`unreadMark`), or "". */
  unread(model: PlacedModel): string;
  writing(model: PlacedModel): boolean;
  /** What the reader made of its file, undefined while it is not read. */
  read(model: PlacedModel): Pick<ReadPart, "coarser"> | undefined;
}

/**
 * What is said of each part of the drawing, by its number; the state of the stock, said once, from the first part's card (it is the
 * same for every part, and the card is not worked out twice); and what the folded list says.
 */
export function partsSaid(
  timeline: { project: Project; result: StockTimeline | null; errors?: string[] } | null,
  project: Project,
  design: Design,
  calledOff: boolean,
  look: PartLooks,
): { said: Map<number, PartSaid>; stock: StockSaid | null; fold: FoldSaid } {
  const said = new Map<number, PartSaid>();
  let first: Card | null = null;
  for (const model of design.models ?? []) {
    const card = cardOf(timeline, project, model, calledOff);
    first ??= card;
    const unlaid = turnCounts(project.steps) && cannotLayOver(model, project.base.thickness) ? unlaidWords(model.name) : null;
    // Of a part turned all over its length, the underside is cut and no face is out of reach for lying underneath.
    const round = wholeTurned(timeline, project, model);
    const noted = look.noted(model);
    const marks = [
      ...shapeMarks(design, model, noted && round ? { ...noted, notes: notesTurnedWhole(noted.notes) } : noted, otherFaceComesUp(sidesOf(project)), unlaid),
      ...simplifiedMarks(model, look.read(model)),
    ];
    const sits = look.sits(model).filter((check) => !(round && check.kind === "lifted"));
    // A part that could not be checked says why on its own: its file not read is that.
    const unread = card.state === "unchecked" ? "" : look.unread(model);
    said.set(model.id, { marks, sits, checks: sits.length, unread, card, writing: look.writing(model), warnings: partWarnings({ marks, checks: sits.length, unread, card }) });
  }
  const stock = first ? stockSaid(first) : null;
  return { said, stock, fold: foldSaid([...said.values()], stock) };
}

/** What a click on a part's name in the layers does: selects it while the drawing is edited, edits the drawing with it selected where no step is open, and nothing with a step open. */
export type NameDoes = "select" | "edit" | "none";

export function nameDoes(arranging: boolean, activeStepId: string | null): NameDoes {
  return arranging ? "select" : activeStepId === null ? "edit" : "none";
}

/** The parts whose shapes were never written: they have no layer, and a row of their own under the layers. */
export function unlayeredParts(design: Design): PlacedModel[] {
  return (design.models ?? []).filter((model) => !partLayer(design, model.id));
}

/** Where a part's shapes that were never written are written, from where the page stands (`nameDoes`): the menu is in Edit, with the part alone selected. */
export function unwrittenTitle(does: NameDoes): string {
  const menu = "Its file ▾, Write the shapes, above the drawing";
  if (does === "select") return `Its shapes are not written yet: click its name to select it alone, then ${menu}`;
  if (does === "edit") return `Its shapes are not written yet: click its name to edit the drawing with it selected, then ${menu}`;
  return `Its shapes are not written yet: under Edit, with the part alone selected, ${menu}`;
}

/** The count on a part's row: the number of its shapes, or "…" while they are being written. */
export function partCount(count: number, writing: boolean): { text: string; words: string } {
  return writing ? { text: "…", words: "Writing shapes…" } : { text: `${count}`, words: `${count} shape${count === 1 ? "" : "s"}` };
}

/** The part selected alone while the drawing is edited, or null: its row opens. */
export function aloneSelected(arranging: boolean, selectedParts: readonly number[]): number | null {
  return arranging && selectedParts.length === 1 ? selectedParts[0] : null;
}

/**
 * The rows open once the part selected alone is `alone`, where it was `before`: a part that has just become the one selected has its
 * row opened, and nothing else changes. A row closed by hand stays closed while the same part stays selected.
 */
export function openOnSelect(open: ReadonlySet<number>, alone: number | null, before: number | null): ReadonlySet<number> {
  if (alone === null || alone === before || open.has(alone)) return open;
  return new Set([...open, alone]);
}

/** The rows open once a row's chevron is pressed. */
export function toggled(open: ReadonlySet<number>, id: number): ReadonlySet<number> {
  const next = new Set(open);
  if (!next.delete(id)) next.add(id);
  return next;
}

/** The rows open, but for parts that are gone. */
export function openKept(open: ReadonlySet<number>, models: readonly Pick<PlacedModel, "id">[]): ReadonlySet<number> {
  const ids = new Set(models.map((model) => model.id));
  return [...open].every((id) => ids.has(id)) ? open : new Set([...open].filter((id) => ids.has(id)));
}

/**
 * Where a list scrolled to `scrollTop` is to be scrolled for a row to be all in view, the row and the list's frame given as their tops
 * and bottoms on the screen; null where it is in view already. A row taller than the frame is shown from its top.
 */
export function scrollWithin(row: { top: number; bottom: number }, frame: { top: number; bottom: number }, scrollTop: number): number | null {
  if (row.top >= frame.top && row.bottom <= frame.bottom) return null;
  if (row.top < frame.top || row.bottom - row.top > frame.bottom - frame.top) return scrollTop - (frame.top - row.top);
  return scrollTop + (row.bottom - frame.bottom);
}

/** How long an ask waits for the list to take it, ms: the list is drawn as the drawing is shown, at once. */
export const ASK_LASTS = 2000;

/**
 * The part another view asks the layers to show, its row opened and in view: from a part's line in the stock view or Export. Taken
 * once by the list, as it is drawn on the drawing being shown; dropped when the part is gone by then, and when no list took it
 * within `ASK_LASTS`, so that it does not wait to open a row long after.
 */
export function createPartAsk() {
  let asked: { id: number; at: number } | null = null;
  let looks = 0;
  const hearers = new Set<() => void>();
  return {
    ask(id: number, at = Date.now()): void {
      asked = { id, at };
      looks++;
      // One taken away while others are told is not told.
      for (const hearer of [...hearers]) if (hearers.has(hearer)) hearer();
    },
    /** The part asked for, once, if it is still one of the drawing's (`present`) and was asked for just now; null otherwise. */
    take(present: (id: number) => boolean, now = Date.now()): number | null {
      const one = asked;
      asked = null;
      return one && now - one.at <= ASK_LASTS && present(one.id) ? one.id : null;
    },
    hear(hearer: () => void): () => void {
      hearers.add(hearer);
      return () => hearers.delete(hearer);
    },
    looks: (): number => looks,
  };
}

/** The one ask there is for the page. */
export const partAsk = createPartAsk();

/**
 * What a key pressed on the heading's "+" does while its menu is `open`: the down and up arrows go into the menu, to its first or
 * last entry, and the other arrows stay with the button. Neither reaches the drawing, where they would nudge the selection. Null for
 * any other key, and for every key while the menu is shut.
 */
export function menuButtonKey(key: string, open: boolean): "first" | "last" | "keep" | null {
  if (!open || !key.startsWith("Arrow")) return null;
  return key === "ArrowDown" ? "first" : key === "ArrowUp" ? "last" : "keep";
}
