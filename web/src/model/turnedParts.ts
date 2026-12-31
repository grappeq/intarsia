// What a turned part's card, and an agent's answers, leave to the check round the bar and to the parting off: the rows that look at
// the part from above only are wrong of what was turned, or say it a second time. Each rule here drops a thing only where something
// else says it; where that is in doubt it stays. Free of the window and of the core.

import type { Found, LeftRound, PartChecked, PlacedModel, Project, ShapeJudged, StockTimeline } from "../core/types";

/** A lathe profile's end within this of the part's takes it, mm. */
const AT_END = 0.05;
/** How far a slope's outline, made of the drawing's cells, may reach past the stretch turned and still be of it, mm. */
const SHAPE_SLACK = 0.5;
/** How far along the bar the place found from above may lie from the one found round the bar and be the same material, mm. */
const SAME_PLACE = 1;

type Placed = Pick<PlacedModel, "id" | "at" | "size" | "turn">;

/** How long the part is along the bar, mm: its box as it is turned about the upright. */
export function lengthAlong(model: Placed): number {
  const turn = ((model.turn ?? 0) * Math.PI) / 180;
  return Math.abs(Math.cos(turn)) * model.size[0] + Math.abs(Math.sin(turn)) * model.size[1];
}

/** The stretches of the part, from its low end, that the lathe profiles not suppressed take, those of `ids` alone where given; joined where they meet. One on picked faces turns no
 * stretch of it all round. */
function turnedStretches(project: Project, model: Placed, ids?: ReadonlySet<string>): [number, number][] {
  if (project.base?.held !== "axis") return [];
  const length = lengthAlong(model);
  const spans = project.steps
    .flatMap((step): [number, number][] => {
      const task = step.task;
      if (step.suppressed || task?.type !== "lathe" || task.faces || task.model !== model.id || (ids && !ids.has(step.id))) return [];
      return [[task.from ?? 0, task.to ?? length]];
    })
    .sort((a, b) => a[0] - b[0]);
  const joined: [number, number][] = [];
  for (const [from, to] of spans) {
    const last = joined[joined.length - 1];
    if (last && from <= last[1] + AT_END) last[1] = Math.max(last[1], to);
    else joined.push([from, to]);
  }
  return joined;
}

/** Whether a lathe profile that counts as cut goes to the part's far end, where it leaves a stem while something holds that end. */
export function stemAtTheFarEnd(result: Pick<StockTimeline, "steps">, project: Project, model: Placed): boolean {
  // A part whose size is not known has no far end to say anything of.
  const last = model.size && turnedStretches(project, model, countedSteps(result)).pop();
  return !!last && last[1] >= lengthAlong(model) - AT_END;
}

/** The stock as it was last worked out, with the project it was worked out for. */
type Listed = { project: Project; result: Pick<StockTimeline, "steps"> | null } | null;

/** The steps of a worked-out list that count as having cut, as the core judges it. */
const countedSteps = (result: Pick<StockTimeline, "steps">): Set<string> =>
  new Set((result.steps ?? []).filter((step) => step.countsAsCut === true).map((step) => step.stepId));

/**
 * Whether lathe profiles that count as cut take all of the part's length: it is then cut from all round, its underside too. Told only by a
 * stock worked out for the project as it is: a step with no mill, waiting, refused or with a problem does not count, and where the list is not
 * worked out or out of date that is not known, so the part is not said to be turned.
 */
export function wholeTurned(timeline: Listed, project: Project, model: Placed): boolean {
  if (timeline?.project !== project || !timeline.result) return false;
  const length = lengthAlong(model);
  return turnedStretches(project, model, countedSteps(timeline.result)).some(([from, to]) => from <= AT_END && to >= length - AT_END);
}

/**
 * The project as it is asked what no side reaches of a part: with only those lathe profiles in it that count as cut, by the stock
 * worked out for it as it is, as `wholeTurned` goes. The others are as if left out, so a face that only they would turn is said.
 */
export function asTurned(timeline: Listed, project: Project): Project {
  if (project.base?.held !== "axis" || !project.steps.some((step) => step.task?.type === "lathe" && !step.suppressed)) return project;
  const counted = timeline?.project === project && timeline.result ? countedSteps(timeline.result) : new Set<string>();
  return { ...project, steps: project.steps.map((step) => (step.task?.type === "lathe" && !counted.has(step.id) ? { ...step, suppressed: true } : step)) };
}

const xy = (ring: readonly (readonly [number, number])[]) => ({
  x0: Math.min(...ring.map((p) => p[0])),
  x1: Math.max(...ring.map((p) => p[0])),
  y0: Math.min(...ring.map((p) => p[1])),
  y1: Math.max(...ring.map((p) => p[1])),
});

/**
 * The slopes of the part that are partly cut as seen from above and lie in a stretch turned: the sides of what was turned, which
 * the check round the bar is of. Not one inside a hole's box, which that check does not see into; not one not cut at all.
 */
function turnedSlopes(result: Pick<StockTimeline, "steps">, part: PartChecked, project: Project, model: Placed): number[] {
  if ((part.notCheckedRoundSteps?.length ?? 0) > 0) return [];
  const stretches = turnedStretches(project, model, countedSteps(result));
  if (stretches.length === 0) return [];
  const regions = project.design?.regions ?? [];
  const holes = regions.filter((r) => r.feature?.model === model.id && r.feature.kind === "hole").map((r) => xy(r.outer));
  return (part.shapes ?? [])
    .filter((shape) => shape.kind === "surface" && shape.verdict === "inPart")
    .filter((shape) => {
      const region = regions.find((r) => r.id === shape.shape);
      if (!region?.outer?.length) return false;
      const box = xy(region.outer);
      if (holes.some((h) => box.x0 >= h.x0 - SHAPE_SLACK && box.x1 <= h.x1 + SHAPE_SLACK && box.y0 >= h.y0 - SHAPE_SLACK && box.y1 <= h.y1 + SHAPE_SLACK)) return false;
      return stretches.some(([from, to]) => box.x0 - model.at[0] >= from - SHAPE_SLACK && box.x1 - model.at[0] <= to + SHAPE_SLACK);
    })
    .map((shape) => shape.shape);
}

/**
 * The outlines held where the part hangs after a parting off, which its own row says ("... held by a neck of ..."). A far end cut
 * through says nothing of what holds the part there, so it drops none by itself. Not one a step that
 * does not turn the bar cuts, on the bed or from a side, and not of a list with sides, which says what joins the part its own way.
 */
function partedOutlines(result: Pick<StockTimeline, "files">, part: PartChecked, project: Project, model: Placed): number[] {
  if ((part.sides?.length ?? 0) > 0) return [];
  const parted = (result.files ?? []).flatMap((file) => file.built?.parted ?? []).filter((one) => one.model === model.id);
  // A part cut right through by the chuck and loose has no row of that parting.
  if (!parted.some((one) => one.neck > 0 || (one.end !== "far" && !part.cutLoose))) return [];
  const outlines = (part.shapes ?? []).filter((shape) => shape.kind === "outline" && shape.verdict === "inPart").map((shape) => shape.shape);
  const cutOtherwise = project.steps.some((step) => !step.suppressed && step.task?.type !== "lathe" && step.task?.type !== "part_off" && (step.regionIds ?? []).some((id) => outlines.includes(id)));
  return cutOtherwise ? [] : outlines;
}

/** The part's shapes that are to be counted and said: all but the turned slopes and the outline its parting off's row speaks for. */
export function shapesToSay(result: Pick<StockTimeline, "steps" | "files">, part: PartChecked, project: Project): ShapeJudged[] | undefined {
  const model = project.design?.models?.find((m) => m.id === part.model);
  if (!part.shapes || !model) return part.shapes;
  const left = new Set([...turnedSlopes(result, part, project, model), ...partedOutlines(result, part, project, model)]);
  return left.size === 0 ? part.shapes : part.shapes.filter((shape) => !left.has(shape.shape));
}

/**
 * Whether all the material seen from above over the part's level faces is what the check round the bar has said: its deepest spot
 * (`left`) and every one of its places (`saidRound`). Where there are more places than the core gives, the rest are not known to be.
 * Material on slopes has no places of its own: `saidRound` of its deepest spot tells of it.
 */
export function leftSaidRound(left: Found, part: Pick<PartChecked, "model" | "leftRound" | "places">, project: Project, smallest: number): boolean {
  const places = part.places;
  if (!saidRound(left, part, project, smallest)) return false;
  return !places || (places.count <= places.largest.length && places.largest.every((place) => saidRound(place, part, project, smallest)));
}

/**
 * Whether what stands over the part as seen from above (`found`, of its level faces or its slopes) is what the check round the bar
 * has already said: at the same place along the bar, and no deeper straight down than what it found towards the axis can be there.
 * A layer `d` thick round the axis is at most sqrt(d (d + 2y)) deep straight down, `y` to the side of the axis. Material that check
 * does not see (deeper than that, or elsewhere along the part) is not said by it.
 */
export function saidRound(found: Found, part: Pick<PartChecked, "model" | "leftRound">, project: Project, smallest: number): boolean {
  const [x, y] = found.at ?? [];
  const height = project.design?.height;
  if (!Number.isFinite(x) || !Number.isFinite(y) || !Number.isFinite(height)) return false;
  const aside = Math.abs(y - height! / 2);
  const said = (left: LeftRound | undefined) =>
    !!left && left.most > 0 && Math.abs(left.along - x) <= SAME_PLACE && found.most <= Math.sqrt(left.most * (left.most + 2 * aside)) + smallest;
  return said(part.leftRound?.overOutline) || said(part.leftRound?.forOtherSteps);
}
