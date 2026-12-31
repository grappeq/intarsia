// A part's opened row in the layers, in groups: what needs a look first, then what is left, what holds the part, what was cut as
// drawn, and the facts of the part folded away. Every row carries the words it shows, the sentence behind its "?" and what sort of
// fact it is (`HelpKind`). Free of the window; components/PartRow.tsx draws it.

import type { ModelCheck } from "../core/types";
import type { GrooveLine } from "./grooves";
import { CHECK_MARKS } from "./marks";
import { NOT_CHECKED_KEY } from "./notChecked";
import type { NoteMark } from "./notes";
import type { Card, CardLine, WhereRow } from "./partCard";

/** The sort of fact a row says, one for each thing that may get a picture of its own beside its sentence. */
export type HelpKind =
  | "writing"
  | "file-unread"
  | "part-not-checked"
  | "higher-than-stock"
  | "past-edge"
  | "underside-not-cut"
  | "cannot-lay-over"
  | "lost-shapes"
  | "holes-not-told-apart"
  | "no-plain-edges"
  | "no-slopes"
  | "slopes"
  | "curves-simplified"
  | "face-not-reached"
  | "hole-not-reached"
  | "hole-bottom-unknown"
  | "uneven-bevel"
  | "faces-set-aside"
  | "faces-doubted"
  | "core-notes"
  | "unreached-faces"
  | "every-face-reached"
  | "cut-loose"
  | "cut-into"
  | "overlap"
  | "to-cut"
  | "from-side"
  | "more-sides"
  | "grooves"
  | "bar-thread"
  | "between-sides"
  | "not-checked"
  | "left-level"
  | "left-sloped"
  | "left-drill"
  | "left-edge"
  | "other-steps"
  | "over-outline"
  | "held"
  | "still-joined"
  | "held-neck"
  | "cut-free"
  | "cut-as-drawn"
  | "nothing-differs"
  | "way-up"
  | "position"
  | "height"
  | "other";

/** The numbers and names a fact carries beside its words, for its tip and the picture in it (`cardTips.ts`). */
export interface Figures {
  /** A depth, a thickness or an area, with its unit: "1.4 mm". */
  amount?: string;
  /** The step it is about, its whole name in quotes. */
  step?: string;
  /** Who took the material: a step, a facing, none known, or perhaps a step as the bar turned. */
  by?: "step" | "facing" | "unknown" | "perhaps";
  /** The step is one that leaves tabs: a contour or an inlay. */
  tabs?: boolean;
  count?: number;
  all?: number;
  from?: string;
  to?: string;
  /** Which side, and where it is seen from, on a side after a turn. */
  seen?: string;
  perhaps?: boolean;
  /** Shapes that cannot be lit, their layer being hidden. */
  hidden?: boolean;
  /** How high the part is, how far off the bottom, and how thick the material. */
  high?: string;
  lift?: string;
  stock?: string;
  /** The part is too high only for being lifted: on the bottom it would fit. */
  fitsLowered?: boolean;
  x?: string;
  y?: string;
}

export type RowTone = "danger" | "warn" | "plain" | "quiet";

/** Where a row comes from, which says what a click on it does. */
export type RowSource =
  | { of: "line"; line: CardLine }
  | { of: "mark"; mark: NoteMark }
  | { of: "unchecked"; bring: boolean }
  | { of: "state" }
  /** The faces no side reaches: a table, or one line once they all are (components/UnreachedRows.tsx). */
  | { of: "unreached" };

export interface CardRowData {
  id: string;
  help: HelpKind;
  tone: RowTone;
  /** What stands at the left, and at the right where there is a value. */
  label: string;
  value?: string;
  /** The whole fact in one line: what a button is named by and what the "?" is headed. */
  text: string;
  /** The sentence behind the "?": a row with none has no "?". */
  title?: string;
  /** Where on the part it is, in words, where the line says. */
  place?: string;
  figures?: Figures;
  source: RowSource;
}

export interface CardGroups {
  /** Under the size: that there is nothing to say. */
  quiet: CardRowData[];
  look: CardRowData[];
  left: CardRowData[];
  holding: CardRowData[];
  drawn: CardRowData[];
  /** Lines no rule knows: shown before the details, so that none is lost. */
  other: CardRowData[];
  /** Folded away. */
  details: CardRowData[];
}

export interface GroupsOf {
  card: Card;
  marks: readonly NoteMark[];
  sits: readonly ModelCheck[];
  unread: string;
  writing: boolean;
  grooves: readonly GrooveLine[];
  /** What the faces no side reaches come to: some are missed, all are reached, or nothing is said. */
  unreached: "missed" | "reached" | null;
  where: readonly WhereRow[];
  /** How the part stands in the material, for the pictures of what is said of how it sits. */
  heights?: Pick<Figures, "high" | "lift" | "stock" | "fitsLowered">;
}

const SIT_KINDS: Record<ModelCheck["kind"], HelpKind> = { tooHigh: "higher-than-stock", pastEdge: "past-edge", lifted: "underside-not-cut" };

const QUIET_KEYS = /^(none|sides-clean|side\d+-clean)$/;
const LOOK_KEYS = new RegExp(`^(tocut|tocut-side\\d+|from-side|sides-more|${NOT_CHECKED_KEY}(-.*)?|between-unsaid|joined-unsaid)$`);
const NOT_CHECKED_KEYS = new RegExp(`^(${NOT_CHECKED_KEY}(-.*)?|between-unsaid|joined-unsaid)$`);
const LEFT_KEYS = /^(left|sloped|side\d+-(left|drill-left|sloped)|otherSteps|overOutline)$/;
const HOLDING_KEYS = /^(held|joined|parted|parted-far|farStem)$/;
const DRAWN_KEYS = /^(drawn|drawnRound|side\d+-drawn)$/;

/** What sort of fact a line of the card says, by its key; a line may say its own (`CardLine.help`). */
export function helpOf(line: Pick<CardLine, "key" | "tone" | "help">): HelpKind {
  const { key, tone } = line;
  if (line.help) return line.help;
  if (key === "loose") return "cut-loose";
  if (/^(tied|faced|cut|tiedRound|side\d+-(tied|faced|cut))$/.test(key) || (key === "drawnRound" && tone === "check")) return "cut-into";
  if (key === "overlap") return "overlap";
  if (/^tocut/.test(key)) return "to-cut";
  if (key === "from-side") return "from-side";
  if (key === "sides-more") return "more-sides";
  if (key === "between") return "between-sides";
  if (NOT_CHECKED_KEYS.test(key)) return "not-checked";
  if (/^side\d+-drill-left$/.test(key)) return "left-drill";
  if (key === "left" || /^side\d+-left$/.test(key)) return tone === "quiet" ? "left-edge" : "left-level";
  if (key === "sloped" || /^side\d+-sloped$/.test(key)) return "left-sloped";
  if (key === "otherSteps") return "other-steps";
  if (key === "overOutline") return "over-outline";
  if (key === "held") return "held";
  if (key === "joined") return "still-joined";
  if (key === "parted" || key === "parted-far") return "cut-free";
  if (DRAWN_KEYS.test(key)) return "cut-as-drawn";
  if (QUIET_KEYS.test(key)) return "nothing-differs";
  return "other";
}

function lineRow(line: CardLine): CardRowData {
  return {
    id: `line-${line.key}`,
    help: helpOf(line),
    tone: line.key === "loose" ? "danger" : line.tone === "check" ? "warn" : line.tone,
    label: line.row?.label ?? line.text,
    value: line.row?.value,
    text: line.text,
    title: line.title,
    place: line.place,
    figures: line.figures,
    source: { of: "line", line },
  };
}

function markRow(mark: NoteMark): CardRowData {
  return {
    id: `mark-${mark.text}`,
    help: mark.help ?? "other",
    tone: mark.quiet ? "quiet" : "warn",
    label: mark.row?.label ?? mark.text,
    value: mark.row?.value,
    text: mark.text,
    title: mark.title,
    figures: mark.figures,
    source: { of: "mark", mark },
  };
}

const stateRow = (id: string, help: HelpKind, tone: RowTone, text: string, title?: string): CardRowData => ({ id, help, tone, label: text, text, title, source: { of: "state" } });

/** The order within what needs a look: cut loose, then the other warnings, then the rest, each as they were given. */
const rank = (row: CardRowData): number => (row.help === "cut-loose" ? 0 : row.tone === "danger" || row.tone === "warn" ? 1 : 2);

/** The rows of a part's opened row, in their groups. A group with no rows is not drawn. */
export function cardGroups(of: GroupsOf): CardGroups {
  const groups: CardGroups = { quiet: [], look: [], left: [], holding: [], drawn: [], other: [], details: [] };
  const lines = of.card.state === "checked" ? of.card.lines : [];

  if (of.writing) groups.look.push(stateRow("writing", "writing", "quiet", "Writing shapes…"));
  if (of.unread) groups.look.push(stateRow("unread", "file-unread", "warn", of.unread));
  if (of.card.state === "unchecked") {
    groups.look.push({ ...stateRow("unchecked", "part-not-checked", "warn", of.card.text, of.card.title), source: { of: "unchecked", bring: of.card.bring } });
  }
  for (const check of of.sits) groups.look.push({ ...stateRow(`sits-${check.kind}`, SIT_KINDS[check.kind], check.refused ? "danger" : "warn", CHECK_MARKS[check.kind], check.text), figures: of.heights });
  for (const mark of of.marks) {
    const row = markRow(mark);
    (mark.quiet ? groups.details : groups.look).push(row.help === "cannot-lay-over" ? { ...row, figures: { ...of.heights, ...row.figures } } : row);
  }

  const later: CardRowData[] = [];
  const unchecked: CardRowData[] = [];
  for (const line of lines) {
    const row = lineRow(line);
    // A warning, and what was not looked at, is never anywhere but in what needs a look.
    if (NOT_CHECKED_KEYS.test(line.key)) (line.tone === "check" ? groups.look : unchecked).push(row);
    else if (line.tone === "check") groups.look.push(row);
    else if (LOOK_KEYS.test(line.key)) later.push(row);
    else if (QUIET_KEYS.test(line.key)) groups.quiet.push(row);
    else if (LEFT_KEYS.test(line.key)) groups.left.push(row);
    else if (HOLDING_KEYS.test(line.key)) groups.holding.push(row);
    else if (DRAWN_KEYS.test(line.key)) groups.drawn.push(row);
    else groups.other.push(row);
  }

  const unreached = (tone: RowTone, help: HelpKind): CardRowData => ({ id: "unreached", help, tone, label: "", text: "", source: { of: "unreached" } });
  if (of.unreached === "missed") groups.look.push(unreached("warn", "unreached-faces"));
  if (of.unreached === "reached") groups.quiet.push(unreached("quiet", "every-face-reached"));

  groups.look.push(...later);
  for (const line of of.grooves) {
    groups.look.push({ id: line.key, help: line.help ?? "grooves", tone: "plain", label: line.row?.label ?? line.text, value: line.row?.value, text: line.text, figures: line.figures, source: { of: "state" } });
  }
  groups.look.push(...unchecked);
  groups.look.sort((a, b) => rank(a) - rank(b));

  // The facts of where the part lies come first of the details.
  groups.details.unshift(...of.where.map((w): CardRowData => ({ id: w.help, help: w.help, tone: "plain", label: w.label, value: w.value, text: w.value ? `${w.label} ${w.value}` : w.label, title: w.title, figures: w.figures, source: { of: "state" } })));
  return groups;
}
