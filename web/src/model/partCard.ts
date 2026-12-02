// What the list came to for one part, as its card says it: a few short facts, each only where there is something to say, and what
// a click on each leads to. The sentences are on hover. Free of the window; the card (components/ModelsPanel.tsx) draws it.
//
// The most a card says is eight lines: a cut by a tied step, a cut by a drawn step, a cut no step is known for, wood left, wood on
// sloped or curved faces, the outline, the other shapes together, and the parts it overlaps together.

import type { Found, PartChecked, PlacedModel, Project, ShapeJudged, StockTimeline } from "../core/types";
import { pickable } from "../state/layers";
import type { Action } from "../state/store";
import { hasAgainst } from "./againstSeen";
import { partWords, type Named } from "./partName";
import { smallestSaid } from "./smallest";

/** Where a click on a line leads: the stock at a point of the list, with the colours on where there are any, or shapes lit in the drawing. */
export type Go = { to: "stock"; at: number; colours: boolean } | { to: "shapes"; ids: number[] };

/** One thing the card says. A check is marked with the ▲ and is something to mend; plain is a fact; quiet is no news. */
export interface CardLine {
  key: string;
  text: string;
  tone: "check" | "plain" | "quiet";
  /** The longer sentence, for whoever points at it. */
  title?: string;
  go?: Go;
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
  /** The part could not be held against the stock. */
  | { state: "unchecked"; text: string; title: string }
  | { state: "checked"; lines: CardLine[] };

/** The longest a name is in a line, letters; more is cut with an ellipsis, and is whole on hover. */
const NAME = 24;

/** A name in quotes: a quote inside it is made a single one, so that the quoting is not doubled; shortened when `short`. */
export function quoted(name: string, short = true): string {
  const plain = name.replaceAll('"', "'");
  return `"${short && plain.length > NAME ? `${plain.slice(0, NAME - 1).trimEnd()}…` : plain}"`;
}

const usable = (n: unknown): n is number => typeof n === "number" && Number.isFinite(n);

/** Millimetres of wood or of a cut: one decimal, two under a tenth. */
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
  if (why === "notHere") return "Not checked: file not here";
  if (why === "noRoom") return "Not checked: no room";
  if (why === "tooHigh") return "Not checked: higher than the stock";
  if (why && typeof why === "object") return "Not checked: no map";
  return "Not checked";
}

/** Where a difference is deepest, for a hover: nothing where the core did not say. */
function where(found: Found): string {
  const [x, y] = found.at ?? [];
  const at = usable(x) && usable(y) ? `, deepest at X ${x.toFixed(1)} Y ${y.toFixed(1)} mm` : "";
  return `${at}${usable(found.area) ? `, over about ${area(found.area)}` : ""}`;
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
  if (typeof part.unchecked === "string") return { state: "unchecked", text: whyShort(part), title: part.unchecked };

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
  const lines: CardLine[] = [];

  // What was cut into the part, and by whom. Of a step the worst it ever took: the part may have been filled again since.
  const worst = (found: (Found & { stepId: string }) | null | undefined) => (found && usable(found.most) ? found : null);
  const tied = worst(part.tied);
  const drawn = worst(part.drawn);
  if (tied) {
    const name = names.get(tied.stepId);
    lines.push({
      key: "tied",
      tone: "check",
      text: `Cut into by ${name !== undefined ? quoted(name) : "a step tied to the model"}: up to ${depth(tied.most)} mm`,
      title: `${name !== undefined ? `${quoted(name, false)}, a step tied to the model, ` : "A step tied to the model "}took ${depth(tied.most)} mm out of the part${where(tied)}. The picture after that step shows it. The file is still given.`,
      go: toStep(tied.stepId),
    });
  }
  if (drawn) {
    const name = names.get(drawn.stepId);
    lines.push({
      key: "drawn",
      tone: "plain",
      text: `Cut into by ${name !== undefined ? `${quoted(name)}, a drawn step` : "a drawn step"}: up to ${depth(drawn.most)} mm`,
      title: `${name !== undefined ? `${quoted(name, false)}, a step on drawn shapes, ` : "A step on drawn shapes "}took ${depth(drawn.most)} mm out of the part${where(drawn)}: an inlay or an engraving over it, as meant. The picture after that step shows it.`,
      go: toStep(drawn.stepId),
    });
  }
  // A cut standing at the end that no step named accounts for: where none is named, or where it is deeper than the worst of them.
  const standing = unaccountedCut(part, smallest);
  if (standing) {
    lines.push({
      key: "cut",
      tone: "check",
      text: `Cut into, by no step known: up to ${depth(standing.most)} mm`,
      title: `The stock stands below the part${where(standing)}, deeper than any step named took it.`,
      go: toEnd,
    });
  }
  // Wood left on the level faces.
  if (usable(final.left?.most)) {
    const places = part.places?.count;
    lines.push({
      key: "left",
      tone: "plain",
      // The area of all the places says how little it may be: the corners a round bit leaves are many and small.
      text: `Wood left: up to ${depth(final.left.most)} mm${places ? ` in ${plural(places, "place", "places")}${usable(part.places?.area) ? `, ${area(part.places.area)} in all` : ""}` : ""}`,
      title: `Wood stands over the part's level faces by up to ${depth(final.left.most)} mm${where(final.left)}.`,
      go: toEnd,
    });
  }
  // Wood left on sloped or curved faces, which nothing cuts yet.
  if (usable(final.leftSloped?.most)) {
    lines.push({
      key: "sloped",
      tone: "plain",
      text: `On sloped or curved faces: up to ${depth(final.leftSloped.most)} mm`,
      title: `Wood stands on sloped or curved faces by up to ${depth(final.leftSloped.most)} mm${where(final.leftSloped)}. Nothing cuts those yet: they are cut to the model later.`,
      go: toEnd,
    });
  }
  lines.push(...shapeLines(part.shapes, project));
  // The parts that hold the same wood, in one line.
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
    lines.push({
      key: "overlap",
      tone: "check",
      text: overlaps.length === 1 ? `Overlaps ${named[0].short}: ${area(named[0].area)}` : `Overlaps ${overlaps.length} parts`,
      title: `Holds the same wood as ${named.map((n) => `${n.whole}, about ${area(n.area)}${usable(n.at?.[0]) && usable(n.at?.[1]) ? ` near X ${n.at[0].toFixed(1)} Y ${n.at[1].toFixed(1)} mm` : ""}`).join("; ")}. Each is held to the stock on its own.`,
    });
  }
  if (lines.length === 0) lines.push({ key: "none", tone: "quiet", text: "The stock is as the model has it", title: `Nothing differs by ${depth(smallest)} mm or more.` });
  return { state: "checked", lines };
}

/**
 * The cut standing below a part at the end of the list that no step named accounts for: where neither a step tied to the model nor
 * a drawn step is named for it, or where it is deeper than the worst of them by the smallest difference said or more. Null where
 * there is none. The card and an agent's answers both say it by this.
 */
export function unaccountedCut(part: PartChecked, smallest: number): Found | null {
  const standing = part.end?.cutInto;
  if (!standing || !usable(standing.most)) return null;
  const tied = part.tied && usable(part.tied.most) ? part.tied.most : null;
  const drawn = part.drawn && usable(part.drawn.most) ? part.drawn.most : null;
  if (tied === null && drawn === null) return standing;
  return standing.most >= Math.max(tied ?? 0, drawn ?? 0) + smallest ? standing : null;
}

/** What kind a shape is, for a hover. A wall other than the outline that is judged by the wood beside it is a way through. */
function kindName(shape: ShapeJudged, count: number): string {
  const one = shape.kind !== "outline" && shape.wall !== null ? "way through" : shape.kind === "area" ? "area" : shape.kind;
  return one === "way through" ? (count === 1 ? one : "ways through") : count === 1 ? one : `${one}s`;
}

/** What the shapes of a part come to: one line for the outline and one for all the others together, each only where something is to say. */
function shapeLines(shapes: ShapeJudged[] | undefined, project: Project): CardLine[] {
  if (!shapes) return [];
  const lines: CardLine[] = [];
  // Shapes on a hidden layer cannot be lit, and a click on them leads nowhere.
  const pick = project.design ? pickable(project.design, false) : () => true;
  const goTo = (list: ShapeJudged[]): { go?: Go; hidden: string } => {
    const ids = list.map((s) => s.shape).filter(pick);
    return ids.length > 0 ? { go: { to: "shapes", ids }, hidden: "" } : { hidden: " The part's layer is hidden, so they cannot be lit." };
  };

  const outline = shapes.filter((s) => s.kind === "outline");
  const loose = outline.filter((s) => s.verdict === "notCut");
  const held = outline.filter((s) => s.verdict === "inPart");
  // Not cut at all is the worse of the two.
  if (loose.length > 0) {
    const { go, hidden } = goTo(loose);
    lines.push({ key: "outline", tone: "plain", text: "Outline not cut", title: `The wood beside the outline is not cut down anywhere.${hidden}`, go });
  } else if (held.length > 0) {
    const places = held.reduce((sum, s) => sum + (usable(s.wall?.places) ? s.wall.places : 0), 0);
    const { go, hidden } = goTo(held);
    lines.push({ key: "outline", tone: "plain", text: places > 0 ? `Outline still held in ${plural(places, "place", "places")}` : "Outline still held", title: `The wood beside the outline is not cut down to the part's bottom all round: the part is still held to the stock there.${hidden}`, go });
  }

  const rest = shapes.filter((s) => s.kind !== "outline");
  const notCut = rest.filter((s) => s.verdict === "notCut");
  const partly = rest.filter((s) => s.verdict === "inPart");
  if (notCut.length + partly.length > 0) {
    const said = [notCut.length > 0 ? `${plural(notCut.length, "shape", "shapes")} not cut` : "", partly.length > 0 ? (notCut.length > 0 ? `${partly.length} partly cut` : `${plural(partly.length, "shape", "shapes")} partly cut`) : ""].filter(Boolean);
    const kinds = (list: ShapeJudged[]) => {
      const counts = new Map<string, { n: number; shape: ShapeJudged }>();
      for (const s of list) {
        const key = kindName(s, 1);
        counts.set(key, { n: (counts.get(key)?.n ?? 0) + 1, shape: s });
      }
      return [...counts.values()].map(({ n, shape }) => plural(n, kindName(shape, 1), kindName(shape, 2))).join(", ");
    };
    const { go, hidden } = goTo([...notCut, ...partly]);
    lines.push({
      key: "shapes",
      tone: "plain",
      text: said.join(", "),
      title: `${notCut.length > 0 ? `Not cut: ${kinds(notCut)}. Wood is left on three quarters of a shape or more, or beside a way through nowhere is it cut down.` : ""}${notCut.length > 0 && partly.length > 0 ? " " : ""}${partly.length > 0 ? `Partly cut: ${kinds(partly)}.` : ""}${hidden}`,
      go,
    });
  }
  return lines;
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
