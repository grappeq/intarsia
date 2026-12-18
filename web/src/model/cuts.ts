// What a step tied to the model cuts, shape by shape, in a few words for a
// row of the panel: from the core's cuts (`stepCuts`), with what the shape
// is. Free of the window and the core, so that it can be tested.

import type { Design, Feature, ShapeCut, Step, Task } from "../core/types";
import { fmt } from "../state/model";
import { shapeKinds } from "./tie";
import { bitAngle, isPlainEdge } from "./features";
import { stretchLength } from "./stretch";
import { wasWords } from "./built";
import { sameDepth, takesDepth, toThousandths } from "./depths";
import { widthMost, type WidthMost } from "./widths";
import type { Target } from "./levels";

const mm = (value: number) => fmt(Math.round(value * 100) / 100);

/** One row: the shape, what is cut of it in a few words, and the sentence behind them where there is one. */
export interface CutRow {
  shape: number;
  text: string;
  title?: string;
  /** Nothing is cut of it, and the step leaves it out. */
  nothing?: boolean;
  /** Not in the part as it stands now: cut by nothing. */
  lost?: boolean;
  /** Cut otherwise than when the step was last generated: the row says what it was. */
  changed?: boolean;
  /** Of an edge: no bit of the tool list cuts it, or the step's bit does not and another would. */
  unfit?: boolean;
  /** Of a shape that takes a depth typed: its end in a field, in place of `text`. */
  end?: RowEnd;
  /** Of a chamfer's edge: its bevel's width in a field, in place of `text`. */
  width?: RowWidth;
  /** What follows the field, where there is one: what it was when last generated, as `text` adds it. */
  after?: string;
}

/** The end of a row's cut, for a field: "6 to [11] mm", then a chip, and of a depth typed, a mark and the part's own beside it. */
export interface RowEnd {
  /** What comes before the field, where anything does: where the cut starts, "6 to", and of a hole its size, "Ø 3, tip". */
  from?: string;
  /** What the field's number is, in a sentence, where the row's words do not say it: of a hole, which of its depths it is. */
  title?: string;
  /** The number in the field, mm below the top: the depth typed, else where the part ends the cut. */
  value: number;
  /** After "mm": "through", "not through" where the part goes through and the depth typed does not, or "nothing to cut". */
  chip?: { text: string; warn?: boolean };
  /** A depth is typed for the shape. */
  typed: boolean;
  /** Where the part alone ends the cut, mm: what the button gives back, and what typed again is no depth typed. Null where it has nothing to cut. */
  own: number | null;
}

/**
 * The width of a chamfer's edge, for a field: "[1.5] mm", a chip and the part's own where a width is typed, then the rest of the row.
 * Of a plain edge: "plain edge" before it, and the step's width in place of the part's.
 */
export interface RowWidth {
  /** What comes before the field, where anything does: "plain edge". */
  before?: string;
  /** The number in the field, mm seen from above: the width typed, else the part's, or of a plain edge the step's. */
  value: number;
  /** A width is typed for the edge. */
  typed: boolean;
  /** The part's own width, or of a plain edge the step's: what the button gives back, and what typed again is no width typed. */
  own: number;
  /** Whose `own` is: "Part's", or "Step's" for a plain edge. */
  ownIs: "Part's" | "Step's";
  /** A rounding, as wide as its bit's radius: the field refuses a width. */
  rounded: boolean;
  /** What follows "mm": the bit that cuts it, and how far down it starts. */
  rest: string;
  /** Of a bevel: the most it may be typed, its foot at the stock's bottom or as wide as the stock, as the core refuses it past that. */
  most?: WidthMost;
}

/** What a row of an edge adds of the bits that cut it: see `edgeFit`. */
export interface FitWords {
  text: string;
  title: string;
}

/** From where to where a cut goes, mm below the surface: "2 to 5 mm", "through", "2 mm to through". */
export function heightsWords(cut: Pick<ShapeCut, "start" | "depth" | "through">): string {
  if (cut.through) return cut.start > 0 ? `${mm(cut.start)} mm to through` : "through";
  return cut.depth === null ? `from ${mm(cut.start)} mm` : `${mm(cut.start)} to ${mm(cut.depth)} mm`;
}

/** The titles of a row, joined. */
const titled = (...titles: (string | undefined)[]) => {
  const said = titles.filter((t): t is string => t !== undefined);
  return said.length > 0 ? { title: said.join(" ") } : {};
};

/**
 * The row of a shape a step cuts, by the kind of step, in stock `thickness` mm thick. A cut that starts above the part's material, as
 * it does where a step leaves material on the floor round the shape, says so in its title, and by how much. A cut that is not as when
 * the step was last generated says what it was ("was 5"); `fit`, of an edge, what of the bits of the tool list cuts it.
 */
export function cutRow(cut: ShapeCut, feature: Feature | undefined, type: Task["type"], thickness: number, fit?: FitWords | null, longest = Infinity, stepWidth?: number, alongLength?: number): CutRow {
  const row = rowOf(cut, feature, type, thickness, longest, stepWidth, alongLength);
  const was = wasWords(cut, type);
  const added = [was, fit ?? null].filter((one): one is FitWords => one !== null);
  if (added.length === 0) return row;
  return {
    ...row,
    text: [row.text, ...added.map((one) => one.text)].join(", "),
    ...(row.end || row.width ? { after: added.map((one) => one.text).join(", ") } : {}),
    title: [row.title, ...added.map((one) => one.title)].filter((t) => t).join(" "),
    ...(was ? { changed: true } : {}),
    ...(fit ? { unfit: true } : {}),
  };
}

/** The end of a row of a Pocket, a Contour or a drilling, for its field: see `RowEnd`. Undefined where the core did not say where the cut ends. */
export function rowEnd(cut: ShapeCut): RowEnd | undefined {
  const typed = cut.part !== undefined;
  const value = typed ? cut.depth : cut.nothingToCut ? null : cut.end;
  if (value === null || value === undefined) return undefined;
  const own = typed ? (cut.part!.nothing ? null : (cut.partEnd ?? null)) : value;
  const chip = cut.nothingToCut
    ? { text: "nothing to cut", warn: true }
    : cut.through
      ? { text: "through" }
      : cut.part?.through
        ? { text: "not through", warn: true }
        : undefined;
  return { ...(cut.start > 0.005 ? { from: `${mm(cut.start)} to` } : {}), value, ...(chip ? { chip } : {}), typed, own };
}

/** What the button of a row with a depth or a width typed says: the part's own, which it gives back; of a plain edge's width, the step's. */
export const ownWords = (own: number | null, whose: "Part's" | "Step's" = "Part's"): string => (own === null ? `${whose}: none` : `${whose}: ${mm(own)}`);

/**
 * The most a bevel may be typed as the core says it (`ShapeCut.widest`), with what holds it there: the stock's longer side, `longest`,
 * where the most is that, else the stock's bottom.
 */
export function widestMost(widest: number, longest: number): WidthMost {
  return { most: widest, by: Number.isFinite(longest) && widest >= Math.floor(longest * 1000 + 1e-6) / 1000 - 1e-9 ? "stock" : "bottom" };
}

/** True where the row of `shape`, or of its level `key`, is the one pointed at, in the drawing or in the table. */
export function isHot(hovered: Target | null, shape: number, key?: string): boolean {
  return hovered !== null && hovered.shape === shape && hovered.key === key && hovered.also === undefined;
}

/** Which row of the cut table the target pointed at is: its shape's own row, or that of its level. */
export function hotRowSelector(hovered: Target): string {
  return `tr[data-shape="${hovered.shape}"]${hovered.key === undefined ? ":not([data-key])" : `[data-key=${JSON.stringify(hovered.key)}]`}`;
}

/**
 * Where a scrolling box is to be scrolled to so that a row in it is seen whole, with `margin` round it, moving it as little as it
 * takes: its `scrollTop` then, or null where the row is seen already. Tops and bottoms as on the screen, the box's inside its edges.
 * A row higher than the box is brought to its top.
 */
export function scrollToSee(row: { top: number; bottom: number }, box: { top: number; bottom: number }, scrollTop: number, margin = 0): number | null {
  const above = box.top - (row.top - margin);
  const below = row.bottom + margin - box.bottom;
  const higher = row.bottom - row.top + 2 * margin > box.bottom - box.top;
  if (above > 0.5 || (higher && above < -0.5)) return Math.max(0, scrollTop - above);
  if (below > 0.5 && !higher) return scrollTop + below;
  return null;
}

function rowOf(cut: ShapeCut, feature: Feature | undefined, type: Task["type"], thickness: number, longest: number, stepWidth?: number, alongLength?: number): CutRow {
  const shape = cut.shape;
  const end = takesDepth(type, feature) ? rowEnd(cut) : undefined;
  if (cut.nothingToCut) return { shape, text: "nothing to cut", title: cut.nothingToCut, nothing: true, ...(end ? { end } : {}) };
  const top = feature ? Math.max(0, thickness - (feature.top ?? thickness)) : cut.start;
  const raised = top - cut.start > 0.005 ? `Starts ${mm(top - cut.start)} mm above the part's material: what may be left on the floor round it.` : undefined;
  if (type === "chamfer" && isPlainEdge(feature)) return plainRow(cut, longest, raised, stepWidth);
  if (type === "chamfer") {
    const edge = feature?.edge;
    // As wide as it is cut: the width typed, else the part's.
    const width = cut.width ?? edge?.width;
    const bit = edge ? bitAngle(edge) : undefined;
    const how = edge && bit !== undefined ? `V-bit ${mm(bit)}°` : edge?.radius !== undefined ? `r ${mm(edge.radius)}` : undefined;
    const down = cut.start > 0 ? `${mm(cut.start)} mm down` : undefined;
    // A bevel along part of its rim says how far it runs.
    const runs = alongLength !== undefined ? `along ${mm(alongLength)} mm` : undefined;
    const whole = edge && bit !== undefined && width !== undefined ? `${mm(width)} mm, ${how}` : how ?? (width !== undefined ? `${mm(width)} wide` : "edge");
    const what = runs ? `${whole}, ${runs}` : whole;
    const slope = edge?.angle !== undefined ? `A bevel ${mm(edge.angle)}° off upright, as a V-bit of ${mm(bit!)}° cuts it.` : undefined;
    const typed = edge && width !== undefined && !sameDepth(width, edge.width);
    // Wider to the thousandth, as the core judges it.
    const wider = typed && toThousandths(width) > toThousandths(edge.width) ? `Cut ${mm(width)} mm wide, the width typed, wider than the part's ${mm(edge.width)}: asked for, and no cut into the part.` : typed ? `Cut ${mm(width)} mm wide, the width typed.` : undefined;
    const field: RowWidth | undefined = edge && (edge.angle !== undefined || edge.radius !== undefined)
      ? {
          value: width ?? edge.width,
          typed: Boolean(typed),
          own: edge.width,
          rounded: edge.angle === undefined,
          rest: [edge.angle === undefined ? how : bit !== undefined ? how : undefined, runs, down].filter(Boolean).join(", "),
          ownIs: "Part's",
          ...(edge.angle !== undefined ? { most: cut.widest !== undefined ? widestMost(cut.widest, longest) : widthMost(thickness, cut.start, edge.angle, longest) } : {}),
        }
      : undefined;
    return {
      shape,
      text: down ? `${what}, ${down}` : what,
      ...titled(cut.side ? `The material is cut away ${cut.side} it.` : undefined, runs ? `Along ${mm(alongLength!)} mm of the rim only: the rest of it is left as it is.` : undefined, slope, raised, wider),
      ...(field ? { width: field } : {}),
    };
  }
  if (type === "drill" || type === "thread") {
    const threaded = type === "thread";
    const hole = feature?.hole;
    const size = hole ? `Ø ${mm(hole.diameter)}` : "hole";
    const point = !threaded && hole?.end === "point" && !cut.through;
    const end = rowEnd(cut);
    // Of a hole, what its number is: where the drill's point ends, its flat floor, or where its full width ends.
    const field = end && {
      ...end,
      from: `${size}, ${cut.start > 0.005 ? `${mm(cut.start)} to` : "to"}${point ? " tip" : ""}`,
      title: threaded
        ? "Where the thread ends, mm below the top: the thread mill stops there, and 0.2 mm short of the hole's floor where it has one."
        : point
        ? "Where the drill's point ends, mm below the top: the whole hole moves with it."
        : hole?.end === "flat" && !cut.through
          ? "Where the hole's floor is, mm below the top: the drill's point goes past it."
          : "Where the hole's full width ends, mm below the top: the drill's point goes past it.",
    };
    const typedWords = end?.typed ? (threaded ? `Threaded ${cut.through ? "right through " : ""}to ${mm(end.value)} mm, the depth typed.` : cut.through ? `Drilled right through to ${mm(end.value)} mm, the depth typed.` : `Drilled to ${mm(end.value)} mm, the depth typed.`) : undefined;
    if (cut.through) return { shape, text: cut.start > 0 ? `${size}, ${mm(cut.start)} mm to through` : `${size}, through`, ...titled(raised, typedWords), ...(field ? { end: field } : {}) };
    if (point && cut.depth !== null) {
      // The number is where the point ends; the full width ends higher, at the bottom of the hole's cylinder.
      const full = feature && !end?.typed ? ` Full width to ${mm(thickness - feature.floor)} mm.` : "";
      return {
        shape,
        text: `${size}${hole?.angle !== undefined ? `, point ${mm(hole.angle)}°` : ""}, tip ${mm(cut.depth)} mm`,
        title: [`From ${mm(cut.start)} mm down to the point, ${mm(cut.depth)} mm deep.${full}`, raised, typedWords].filter(Boolean).join(" "),
        ...(field ? { end: field } : {}),
      };
    }
    return { shape, text: `${size}, ${heightsWords(cut)}`, ...titled(raised, typedWords), ...(field ? { end: field } : {}) };
  }
  const typed = end?.typed ? (cut.through ? `Cut right through to ${mm(end.value)} mm, the depth typed.` : `Cut to ${mm(end.value)} mm, the depth typed.`) : undefined;
  const short = end?.chip?.text === "not through" ? "The part goes right through here: cut short of the stock's bottom, it is not cut free, and has no tabs." : undefined;
  return {
    shape,
    text: heightsWords(cut),
    ...titled(type === "contour" && cut.side ? `The tool runs ${cut.side} its outline.` : undefined, raised, typed, short),
    ...(end ? { end } : {}),
  };
}

/**
 * The row of a chamfer's plain edge: "plain edge", the width it is bevelled to in a field, the step's (`stepWidth`) until one is typed
 * for it, then how far down it lies. Rounded by a corner-rounding bit, the bit's radius and no field: "plain edge, r 3".
 */
function plainRow(cut: ShapeCut, longest: number, raised: string | undefined, stepWidth?: number): CutRow {
  const shape = cut.shape;
  const down = cut.start > 0.005 ? `${mm(cut.start)} mm down` : undefined;
  const side = cut.side ? `A plain edge: the material is cut away ${cut.side} it.` : "A plain edge.";
  if (cut.widthFrom === "bit") {
    const radius = cut.width ?? 0;
    return {
      shape,
      text: ["plain edge", `r ${mm(radius)}`, down].filter(Boolean).join(", "),
      ...titled(side, `Rounded to the bit's radius, ${mm(radius)} mm: a width typed for it is not used.`, raised),
    };
  }
  const value = cut.width ?? stepWidth ?? 0;
  const typed = cut.widthFrom === "row";
  const own = stepWidth ?? value;
  const field: RowWidth = {
    before: "plain edge",
    value,
    typed,
    own,
    ownIs: "Step's",
    rounded: false,
    rest: down ?? "",
    ...(cut.widest !== undefined ? { most: widestMost(cut.widest, longest) } : {}),
  };
  const how = typed ? `Bevelled ${mm(value)} mm wide, the width typed for it: asked for, and no cut into the part.` : `Bevelled ${mm(value)} mm wide, the step's width for plain edges: asked for, and no cut into the part.`;
  return { shape, text: ["plain edge", `${mm(value)} mm`, down].filter(Boolean).join(", "), ...titled(side, how, raised), width: field };
}

/**
 * The row of a shape while the core's cuts are not known, or the core refuses the step as a whole: what the shape is, and nothing
 * that could be read as what is cut of it.
 */
export function shapeRow(shape: number, design: Design | null, thickness: number): CutRow {
  const region = design?.regions.find((r) => r.id === shape);
  if (!region || !design) return { shape, text: "not in the drawing" };
  const is = shapeKinds(design)(region);
  if (is === "drawn") return { shape, text: "drawn shape" };
  if (is === "orphan") return { shape, text: "part gone", title: "Its part is no longer in the drawing: cut by nothing." };
  const feature = region.feature!;
  if (feature.lost) return { shape, text: "lost", title: "Not in the part as it stands now: cut by nothing.", lost: true };
  if (isPlainEdge(feature)) return { shape, text: "plain edge", title: `A plain edge, ${feature.edge!.side}, ${mm(Math.max(0, thickness - feature.floor))} mm down.` };
  return { shape, text: "—", title: `The part's floor here: ${feature.floor <= 1e-6 ? "through the stock" : `${mm(thickness - feature.floor)} mm below the surface`}.` };
}

/** What the core answered of a step's cuts: its cuts, why it refuses the step, or what it said when it failed. */
export type CutsAnswer = { cuts: ShapeCut[] } | { refused: string[] } | { failed: string };

/** The table of a tied step's panel: the heading of its second column, or none for rows that say no cut, its rows, and whether they are dimmed. */
export interface CutTable {
  heading: string | null;
  rows: CutRow[];
  /** The answer is for the project as it was before the last change, and the present one is awaited. */
  dim: boolean;
  /** Why the step cannot be cut as it is, as the core says it. */
  said: string[];
}

/**
 * The table of a tied step: the core's cuts when they are known, dimmed while those of the project as it is now are awaited; else
 * a row to a shape that says what the shape is, with the core's refusal, or what it said when it failed. `fresh`: the answer is for
 * the project as it is now.
 */
export function cutTable(step: Pick<Step, "regionIds" | "task">, design: Design | null, answer: CutsAnswer | null, fresh: boolean, thickness: number, fitOf?: (feature: Feature | undefined, cut: ShapeCut) => FitWords | null): CutTable {
  const dim = answer !== null && !fresh;
  if (answer && "cuts" in answer) {
    const regions = new Map((design?.regions ?? []).map((r) => [r.id, r]));
    const type = step.task.type;
    const longest = design ? Math.max(design.width, design.height) * design.scale : Infinity;
    return {
      heading: type === "chamfer" ? "Edge" : type === "drill" || type === "thread" ? "Hole" : "mm below the top",
      rows: answer.cuts.map((cut) => {
        const feature = regions.get(cut.shape)?.feature;
        const region = regions.get(cut.shape);
        return cutRow(cut, feature, type, thickness, cut.nothingToCut ? null : fitOf?.(feature, cut), longest, step.task.type === "chamfer" ? step.task.width : undefined, region && stretchLength(region));
      }),
      dim,
      said: [],
    };
  }
  return {
    heading: null,
    rows: step.regionIds.map((id) => shapeRow(id, design, thickness)),
    dim,
    said: answer === null ? [] : "refused" in answer ? answer.refused : [answer.failed],
  };
}

/** How deep the deepest of the cuts goes, mm below the surface, a cut right through past the bottom by `throughCut`, or to the depth typed: what a tool has to reach. Null for none. */
export function deepestCut(cuts: readonly ShapeCut[], thickness: number, throughCut: number): number | null {
  const depths = cuts.filter((cut) => !cut.nothingToCut).map((cut) => cut.depth ?? (cut.through ? thickness + throughCut : null)).filter((depth): depth is number => depth !== null);
  return depths.length > 0 ? Math.max(...depths) : null;
}

/**
 * The shapes a sentence of the core names: "shape 12", "shapes 10, 11 and 12". After "shape" comes one number; a list only after
 * "shapes". The tools' names, `toolNames`, are the user's words, which a sentence gives in quotes and which may hold "shape 3" or
 * an inch mark of their own: they are taken out by name first, the longest first, and nothing else is.
 */
export function shapesNamed(sentence: string, toolNames: readonly string[] = []): number[] {
  const out: number[] = [];
  const add = (id: string) => {
    if (!out.includes(Number(id))) out.push(Number(id));
  };
  let said = sentence;
  for (const name of [...new Set(toolNames)].filter((n) => n.length > 0).sort((a, b) => b.length - a.length)) said = said.split(`"${name}"`).join('""');
  for (const found of said.matchAll(/\b[Ss]hapes (\d+(?:, \d+)* and \d+)/g)) for (const id of found[1].split(/, | and /)) add(id);
  for (const found of said.matchAll(/\b[Ss]hape (\d+)\b/g)) add(found[1]);
  return out;
}

/** The sentences that name each shape, by shape: for a mark beside its row. `toolNames`: see `shapesNamed`. */
export function sayingsByShape(texts: readonly string[], toolNames: readonly string[] = []): Map<number, string[]> {
  const out = new Map<number, string[]>();
  for (const text of texts) for (const id of shapesNamed(text, toolNames)) out.set(id, [...(out.get(id) ?? []), text]);
  return out;
}

/** The ids (`shape/key`) of the levels a sentence names: "level G", or "13G" where the step has more than one outline. */
export function levelsNamed(sentence: string, levels: readonly { shape: number; key?: string; letter?: string }[]): string[] {
  const outlines = new Set(levels.filter((l) => l.key !== undefined).map((l) => l.shape)).size;
  const out: string[] = [];
  for (const l of levels) {
    if (l.key === undefined || !l.letter) continue;
    const letter = l.letter.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    // "Level Top" is not named by "Level Top-1", as "Level C" is not by "Level C1".
    const named = new RegExp(`\\b[Ll]evel ${letter}(?![\\w-])`).test(sentence) || (outlines > 1 && new RegExp(`\\b${l.shape}${letter}(?![\\w-])`).test(sentence));
    if (named) out.push(`${l.shape}/${l.key}`);
  }
  return out;
}

/**
 * The sentences that go to each member's row, by its id (`shape` or `shape/key`): a shape's are those that name it; a level's are those
 * that name it by its letter, and those that name its outline and none of the outline's levels.
 */
export function sayingsByMember(texts: readonly string[], members: readonly { shape: number; key?: string; letter?: string }[], toolNames: readonly string[] = []): Map<string, string[]> {
  const out = new Map<string, string[]>();
  const add = (id: string, text: string) => out.set(id, [...(out.get(id) ?? []), text]);
  for (const text of texts) {
    const shapes = shapesNamed(text, toolNames);
    const levels = levelsNamed(text, members);
    for (const m of members) {
      const id = m.key === undefined ? String(m.shape) : `${m.shape}/${m.key}`;
      if (m.key === undefined ? shapes.includes(m.shape) : levels.includes(id) || (shapes.includes(m.shape) && !levels.some((l) => l.startsWith(`${m.shape}/`)))) add(id, text);
    }
  }
  return out;
}

/** The heading over a step's rows: depths from the part, but a chamfer's rows are edges, which are no depths. */
export function cutsHeading(type: string, parts: readonly string[]): string {
  return `${type === "chamfer" ? "Edges" : "Depths"} from ${parts.length > 0 ? parts.map((name) => `"${name}"`).join(" and ") : "the part"}.`;
}
