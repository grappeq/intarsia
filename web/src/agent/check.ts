// What an agent is told of how the stock differs from the parts of the 3D models: the numbers the core found as the stock was worked
// out, in words an agent cannot misread, and what the picture's colours mean. Free of the window and of the core.

import type { Compared, CutRound, Found, PartChecked, Project, ShapeJudged, StepSide, StockTimeline } from "../core/types";
import { againstColour, againstColours, legendScale, type AgainstKind } from "../components/against";
import { turnedStep } from "../model/turnedCard";
import { isPlainEdge } from "../model/features";
import { isOtherFace } from "../model/shapeFaces";
import { partWords, type Named } from "../model/partName";
import { unaccountedCut } from "../model/partCard";
import { smallestSaid } from "../model/smallest";
import type { Timeline } from "../state/store";
import { isOnAxis } from "./axis";
import { LEFT_ROUND_MEANING, leftRoundLines, roundFields, UNCHECKED_ROUND_MEANING, uncheckedRoundBy, uncheckedRoundLine, TURNED_SHAPES_SAY } from "./checkRound";
import { leftSaidRound, saidRound, shapesToSay } from "../model/turnedParts";
import { BETWEEN_MEANING, betweenAs, leftBetweenSays, listTurns, pageSaid, SLANT_MEANING } from "./between";
import { NOT_CHECKED_MEANING, notCheckedAs, notCheckedLine } from "./notChecked";
import { sidesNotMade, type NotMade } from "../model/sidesNotMade";
import { FACING_MEANING, facingSays } from "./facingInto";
import { isFacing } from "../model/facedCard";

const r3 = (n: number) => Math.round(n * 1000) / 1000;
const usable = (n: unknown): n is number => typeof n === "number" && Number.isFinite(n);

/** The most shapes told one by one for a part, the most places told of a wall, and the most overlaps. The counts say what was left out. */
export const SHAPES_MOST = 20;
export const WALL_PLACES_MOST = 3;
export const OVERLAPS_MOST = 10;

/** What the check's words mean, said once with the answer. */
export const AGAINST_MEANING =
  "How the stock differs from each placed 3D part (againstModels, of the end of the list). Lengths are mm. A difference is a height of material left above the part, or a depth cut below it. A step tied to the model that took material out of a part (tookOutByStepTiedToTheModel) made a FAULT: report it to the user. A bevel a chamfer has typed wider than the part has it, or for a plain edge of the part, is asked for: the band it bevels on its own part, down to its slope and no lower than the chamfer cut, is not counted here at all; the chamfer's file says it once in its notes. A cut into another part or a wall of the part in that band still counts. A part cut loose (cutLooseByStep: a step cut it free of the stock and nothing holds it) is a FAULT too: report it to the user. Any other step on drawn shapes that did (tookOutByDrawnStep: an inlay, an engraving, a V-carve over the part) did what the user drew: say it, it is no fault. What a step took is the most it ever took, and a later step may have filled it again: cutIntoAtTheEnd is what stands below the part now, and a cut there that no step named accounts for (cutIntoWithNoStepKnown) is a FAULT too. Material left is no error by itself: it is material no step has cut yet. Material left on sloped or curved faces: a pocket down to the part on the slope's shape (a surface) clears down to it as stairs one level high, and a finish step goes over those with a ball end mill. What stands after them is left here: corners the ball does not get into stay. Held means the part is still joined to the stock by material there: an outline or a way through that is stillHeld is not yet free, and notCut is held all along; materialStandsMmAboveBottom is measured up from the part's bottom, where depths elsewhere are below the stock's surface. Differences under smallestDifference are not told. Material cut free of the stock is not counted as left; a piece cut free is a check of its own on the step that frees it. Lists are cut to the worst, and the counts say what was left out.";

/**
 * What a part is called in an answer: its name, and where it lies where another part of the project has the same name (two copies of
 * one file on a board). One way for every answer.
 */
function modelName(result: StockTimeline | null, project: Project, id: number): string {
  return partWords((project.design?.models ?? []) as Named[], id, result?.models?.find((m) => m.model === id)?.name ?? `model ${id}`);
}

/** A difference with where it is: mm, the centre of its deepest cell in the drawing's millimetres, and the area it covers, mm². Null where there is none. */
function foundAs(found: Found | null | undefined) {
  if (!found || !usable(found.most)) return null;
  return {
    most: r3(found.most),
    ...(Array.isArray(found.at) && usable(found.at[0]) && usable(found.at[1]) ? { at: [r3(found.at[0]), r3(found.at[1])] } : {}),
    ...(usable(found.area) ? { area: r3(found.area) } : {}),
  };
}

/**
 * What a step took, with the step: its id and its name. In a list with a turn (`result` given) also the side the step is cut from, and
 * where that side has an edge up, that its place is on that edge's page and not in the drawing's frame.
 */
function byStep(found: (Found & { stepId: string }) | null | undefined, project: Project, result?: StockTimeline) {
  const said = foundAs(found);
  if (!said || !found) return null;
  const side = result?.steps.find((s) => s.stepId === found.stepId)?.side;
  return {
    ...said,
    stepId: found.stepId,
    step: project.steps.find((s) => s.id === found.stepId)?.name ?? found.stepId,
    ...(side ? { side: side.side } : {}),
    ...(said.at && pageSaid(side, isOnAxis(project)) ? { atIsOn: pageSaid(side, isOnAxis(project)) } : {}),
  };
}

/** What the answer's own names of a cut made while the bar turned mean, said once with an answer that has one. */
const ROUND_MEANING =
  " A cut with whileTheBarTurned was made as the 4th axis turned: its place is alongTheBar, mm from the bar's low end, and degreesRound the bar as its angle counts, not a point of the drawing. It counts as any other: tied to the model a FAULT, drawn no fault; one by a lathe profile or a parting off is a FAULT whichever name it is under. A cut that stands at the end in a part cut so (cutIntoPerhapsWhileTheBarTurned) is seen from above, and may be that cut.";

const roundUsable = (cut: CutRound | null | undefined): cut is CutRound => !!cut && usable(cut.most);

/** What was cut into a part while the bar turned, with where. Null where there is none. */
function roundAs(cut: CutRound | null | undefined) {
  if (!roundUsable(cut)) return null;
  return { most: r3(cut.most), whileTheBarTurned: true, alongTheBar: r3(cut.along), degreesRound: r3(cut.round), area: r3(cut.area) };
}

/** The same with the step that cut it, as `byStep` names one. */
function roundByStep(cut: (CutRound & { stepId: string }) | null | undefined, project: Project, result?: StockTimeline) {
  const said = roundAs(cut);
  if (!said || !cut) return null;
  const side = result?.steps.find((s) => s.stepId === cut.stepId)?.side;
  return { ...said, stepId: cut.stepId, step: project.steps.find((s) => s.id === cut.stepId)?.name ?? cut.stepId, ...(side ? { side: side.side } : {}) };
}

/** How deep a cut made while the bar turned went and where, for a line. */
const roundSays = (cut: CutRound) => `up to ${r3(cut.most)} mm of material out of the part while the bar turned, deepest ${r3(cut.along)} mm along the bar and ${r3(cut.round)} degrees round it`;

/** What the steps of one kind took: under the one name, and where some took it as the bar turned and some not, the first under a name of its own. */
function tookAs(name: string, still: ReturnType<typeof byStep>, turned: ReturnType<typeof roundByStep>) {
  return { [name]: still ?? turned, ...(still && turned ? { [`${name}WhileTheBarTurned`]: turned } : {}) };
}

/** The lines `betweenAs` gives a side of which nothing was found. */
const SIDE_HAS_NOTHING = ["this side is as the part has it", "nothing cut into the part is found of this side"];

/** What `betweenAs` says of a part's sides, with what the steps of each side cut into it while the bar turned, which the core's own sides do not have. */
function sidesWithRound(between: ReturnType<typeof betweenAs>, result: StockTimeline, project: Project, model: number) {
  if (!between.sides) return between;
  const worstOf = (side: number, tied: boolean) => {
    let worst: (CutRound & { stepId: string }) | null = null;
    for (const step of result.steps) {
      const cut = step.side?.side === side && !!step.tied === tied ? step.against?.find((a) => a.model === model)?.cutRound : undefined;
      if (roundUsable(cut) && (!worst || cut.most > worst.most)) worst = { ...cut, stepId: step.stepId };
    }
    return worst;
  };
  return {
    ...between,
    sides: between.sides.map((side) => {
      const [tied, drawn] = [worstOf(side.side, true), worstOf(side.side, false)];
      const unchecked = uncheckedRoundBy(result, project, model, result.steps.length, side.side);
      if (!tied && !drawn && !unchecked) return side;
      const nothing = SIDE_HAS_NOTHING.includes(side.says);
      const bits = [
        ...(tied ? [`FAULT: a step of this side tied to the model took ${roundSays(tied)}`] : []),
        ...(drawn ? [turnedStep(project.steps, drawn.stepId) ? `FAULT: a turning step of this side took ${roundSays(drawn)}` : `a drawn step of this side took ${roundSays(drawn)}, as drawn`] : []),
        ...(nothing ? [] : [side.says]),
        ...(unchecked ? [...(nothing && !tied && !drawn ? ["nothing found in what was checked"] : []), unchecked] : []),
      ];
      return {
        ...side,
        says: bits.join("; "),
        ...tookAs("tookOutByStepTiedToTheModel", side.tookOutByStepTiedToTheModel, roundByStep(tied, project)),
        ...tookAs("tookOutByDrawnStep", side.tookOutByDrawnStep, roundByStep(drawn, project)),
      };
    }),
  };
}

/** A part cut loose: the step, where and how much. Null where it is not. */
function looseAs(loose: PartChecked["cutLoose"], project: Project, result: StockTimeline) {
  if (!loose || typeof loose.stepId !== "string") return null;
  const side = result.steps.find((s) => s.stepId === loose.stepId)?.side;
  return {
    stepId: loose.stepId,
    step: project.steps.find((s) => s.id === loose.stepId)?.name ?? loose.stepId,
    ...(Array.isArray(loose.at) && usable(loose.at[0]) && usable(loose.at[1]) ? { at: [r3(loose.at[0]), r3(loose.at[1])], ...(side?.face === null ? { atIsOn: pageSaid(side, isOnAxis(project)) } : {}) } : {}),
    ...(usable(loose.area) ? { area: r3(loose.area) } : {}),
  };
}

/** Why a part is not checked, as a word. */
function whyKind(why: PartChecked["why"]): string | undefined {
  if (why === "notHere" || why === "noRoom" || why === "tooHigh") return why;
  if (why && typeof why === "object") return "noMap";
  return undefined;
}

/** What a shape's state is, in words an agent reads by themselves: of a wall, "stillHeld" and "notCut" (held all along); of the rest, "partlyCut" and "notCut". */
function shapeState(s: ShapeJudged): "notCut" | "partlyCut" | "stillHeld" {
  if (s.verdict === "notCut") return "notCut";
  return s.wall ? "stillHeld" : "partlyCut";
}

/** How much of a shape is not cut, to put the worst first. */
function badness(s: ShapeJudged): number {
  const part = s.wall ? (s.wall.length > 0 ? s.wall.held / s.wall.length : 0) : s.share;
  return (s.verdict === "notCut" ? 10 : 0) + (usable(part) ? part : 0);
}

/** A shape that is not cut or not cut all through, with what backs it. */
function shapeAs(s: ShapeJudged) {
  const wall = s.wall;
  return {
    shape: s.shape,
    kind: s.kind,
    judgedBy: wall ? "the material beside its wall" : "its own cells",
    state: shapeState(s),
    ...(wall
      ? {
          heldInPlaces: wall.places,
          heldLengthMm: r3(wall.held),
          wallLengthMm: r3(wall.length),
          ...(usable(wall.standing) ? { materialStandsMmAboveBottom: r3(wall.standing) } : {}),
          ...(wall.at ? { heldAt: wall.at.slice(0, WALL_PLACES_MOST).map(([x, y]) => [r3(x), r3(y)]) } : {}),
        }
      : {
          share: r3(s.share),
          ...(usable(s.shareWhole) ? { shareWhole: r3(s.shareWhole) } : {}),
          ...(usable(s.most) ? { mostMaterialLeftMm: r3(s.most) } : {}),
        }),
  };
}

/**
 * The shapes of a part: those cut counted, those not cut through listed worst first up to a bound, the rest counted, and by kind. Not
 * its plain edges, which the check gives no cells of their own: a line on the part's top, no shape to cut or leave.
 */
export function shapesAs(all: ShapeJudged[], project: Pick<Project, "design">) {
  const plain = new Set((project.design?.regions ?? []).filter((r) => isPlainEdge(r.feature) || isOtherFace(r.feature)).map((r) => r.id));
  const shapes = all.filter((s) => !plain.has(s.shape));
  const unfinished = shapes.filter((s) => s.verdict === "notCut" || s.verdict === "inPart");
  const byKind: Record<string, number> = {};
  for (const s of unfinished) byKind[s.kind] = (byKind[s.kind] ?? 0) + 1;
  const worst = [...unfinished].sort((a, b) => badness(b) - badness(a)).slice(0, SHAPES_MOST);
  return {
    cut: shapes.filter((s) => s.verdict === "cut").length,
    withNoCells: shapes.filter((s) => s.verdict === "noCells").length,
    notCutOrPartlyCut: unfinished.length,
    byKind,
    worst: worst.map(shapeAs),
    ...(unfinished.length > worst.length ? { omitted: unfinished.length - worst.length, omittedNote: `Only the ${SHAPES_MOST} worst are told, the not cut first.` } : {}),
  };
}

/** What the stock holds over a part at some point of the list; `side` the side of the step it is told after. */
function heldAs(held: Compared | undefined, side: StepSide | null | undefined, onAxis: boolean) {
  if (!held) return {};
  return { left: placeAs(held.left, side, onAxis), leftSloped: placeAs(held.leftSloped, side, onAxis), cutInto: placeAs(held.cutInto, side, onAxis) };
}

/** A found place as `foundAs` says it, with `atIsOn` where its step is cut with an edge up or at a slant: the place is then on that page. */
function placeAs(found: Found | null | undefined, side: StepSide | null | undefined, onAxis: boolean) {
  const said = foundAs(found);
  return said && said.at && pageSaid(side, onAxis) ? { ...said, atIsOn: pageSaid(side, onAxis) } : said;
}

/** What a step at a slant is told where the core names the part as not checked on its side. */
const NOT_AT_STEP = "not checked against the part: the part or the bar as seen from there was not at hand";
const NOT_MADE_AT_STEP = "not checked against the part: a step of this side could not be made";

/** The sides of a part not checked because a step there could not be made, each step named as an answer names it. */
function notMadeOf(result: StockTimeline, project: Project, part: PartChecked) {
  return sidesNotMade(result, part, (id) => `"${project.steps.find((s) => s.id === id)?.name ?? id}"`);
}

/** What a step cut at a slant is told where the core names part `model` as not checked on its side; null where it does not. */
function uncheckedAtSlant(result: StockTimeline, project: Project, model: number, side: StepSide | null | undefined): string | null {
  if (side?.face !== null) return null;
  const part = result.models?.find((m) => m.model === model);
  if (!part || !((part.notCheckedOn ?? []).includes(side.side) || (part.sides ?? []).some((s) => s.side === side.side && !!s.notChecked))) return null;
  return notMadeOf(result, project, part).has(side.side) ? NOT_MADE_AT_STEP : NOT_AT_STEP;
}

/** A line of what the stock holds over a part at a point of the list. */
function heldSays(held: Compared | undefined, cutByStep: Found | null | undefined, cutRound: CutRound | undefined, unchecked: string | null = null, round: string | null = null, facing = false): string {
  const bits: string[] = [];
  if (held?.cutInto && usable(held.cutInto.most)) bits.push(`the stock stands up to ${r3(held.cutInto.most)} mm below the part`);
  if (cutByStep && usable(cutByStep.most)) bits.push(facing ? facingSays("this Facing", cutByStep.most) : `this step took up to ${r3(cutByStep.most)} mm out of the part`);
  if (roundUsable(cutRound)) bits.push(`this step took ${roundSays(cutRound)}`);
  if (held?.left && usable(held.left.most)) bits.push(`material left up to ${r3(held.left.most)} mm`);
  if (held?.leftSloped && usable(held.leftSloped.most)) bits.push(`material left on sloped or curved faces up to ${r3(held.leftSloped.most)} mm, which a finish step goes over (a pocket down to the part leaves stairs), but for corners its ball does not get into`);
  const said = bits.length > 0 ? bits.join("; ") : (unchecked ?? (round ? "nothing found in what was checked" : "the stock is as the part has it"));
  return round ? `${said}; ${round}` : said;
}

/** Whether some step cut into the part while the bar turned. Its depth is towards the axis, and cannot be held against one seen from above. */
const cutWhileTurned = (part: PartChecked) => roundUsable(part.tiedRound) || roundUsable(part.drawnRound);

/**
 * What stands over the part as seen from above, of its level faces and its slopes: null for one the check round the bar has already
 * said (`leftSaidRound`, `saidRound`), as the part's card leaves that row out. A list with sides says each side's own, and these stay.
 */
function leftFromAbove(part: PartChecked, project: Project, smallest: number) {
  const [left, leftSloped] = [part.end?.left, part.end?.leftSloped];
  return { left: left && !part.sides?.length && leftSaidRound(left, part, project, smallest) ? null : left, leftSloped: leftSloped && !part.sides?.length && saidRound(leftSloped, part, project, smallest) ? null : leftSloped };
}

/** What the end of the list came to for a part, as a line. A cut that was made is told in the past: a later step may have filled it. */
function said(part: PartChecked, project: Project, smallest: number, notMade: NotMade, result: StockTimeline): string {
  if (part.cells === 0 && !cutWhileTurned(part) && !part.leftRound && !part.notCheckedRoundSteps?.length) return "the part has no cells on the stock to compare";
  const bits: string[] = [];
  const stepName = (id: string) => project.steps.find((s) => s.id === id)?.name ?? id;
  const tied = part.tied && usable(part.tied.most) ? part.tied : null;
  const faced = part.faced && usable(part.faced.most) ? part.faced : null;
  const drawn = part.drawn && usable(part.drawn.most) ? part.drawn : null;
  const cutLoose = part.cutLoose;
  if (cutLoose && typeof cutLoose.stepId === "string") bits.push(`FAULT: cut loose by "${stepName(cutLoose.stepId)}": nothing holds it`);
  if (tied) bits.push(`FAULT: a step tied to the model took up to ${r3(tied.most)} mm out of the part (${stepName(tied.stepId)})`);
  if (faced) bits.push(`${facingSays("a Facing", faced.most)} (${stepName(faced.stepId)})`);
  if (drawn) bits.push(`a drawn step took up to ${r3(drawn.most)} mm out of the part, as drawn (${stepName(drawn.stepId)})`);
  const { tiedRound, drawnRound } = part;
  if (roundUsable(tiedRound)) bits.push(`FAULT: a step tied to the model took ${roundSays(tiedRound)} (${stepName(tiedRound.stepId)})`);
  if (roundUsable(drawnRound))
    bits.push(turnedStep(project.steps, drawnRound.stepId) ? `FAULT: a turning step took ${roundSays(drawnRound)} (${stepName(drawnRound.stepId)})` : `a drawn step took ${roundSays(drawnRound)}, as drawn (${stepName(drawnRound.stepId)})`);
  const standing = unaccountedCut(part, smallest);
  const round = uncheckedRoundLine(part, project);
  if (standing && (cutWhileTurned(part) || round)) bits.push(`seen from above the stock stands up to ${r3(standing.most)} mm below the part, which may be what was cut while the bar turned`);
  else if (standing) bits.push(`FAULT: the stock stands up to ${r3(standing.most)} mm below the part, deeper than any step named took it`);
  if (part.leftBetween && usable(part.leftBetween.thickest)) bits.push(`FAULT: ${leftBetweenSays(part.leftBetween)}, joining the part to the stock (the file is still given)`);
  const { left, leftSloped } = leftFromAbove(part, project, smallest);
  if (left && usable(left.most)) bits.push(`material left up to ${r3(left.most)} mm${part.places ? ` in ${part.places.count} place${part.places.count === 1 ? "" : "s"}${usable(part.places.area) ? `, ${r3(part.places.area)} mm² in all` : ""}` : ""}`);
  if (leftSloped && usable(leftSloped.most)) bits.push(`material left on sloped or curved faces up to ${r3(leftSloped.most)} mm, which a finish step goes over (a pocket down to the part leaves stairs), but for corners its ball does not get into`);
  const loose = (shapesToSay(result, part, project) ?? []).filter((s) => s.verdict === "notCut" || s.verdict === "inPart").length;
  if (loose > 0) bits.push(`${loose} shape${loose === 1 ? "" : "s"} not cut or not cut through`);
  bits.push(...leftRoundLines(part));
  const unchecked = [notCheckedLine(part, notMade), round].filter(Boolean).join("; ");
  if (bits.length === 0 && unchecked) return `nothing found in what was checked; ${unchecked}`;
  const found = bits.length > 0 ? bits.join("; ") : "the stock is as the part has it";
  return unchecked ? `${found}; ${unchecked}` : found;
}

/**
 * Each placed part as the whole list leaves it, for an answer about the stock worked out (`againstModels`, said to be of the end of
 * the list). Nothing for an older core that does not say, and nothing for a project without parts.
 */
export function describeAgainst(result: StockTimeline, project: Project) {
  const models = result.models;
  if (!models || models.length === 0) return {};
  const smallest = usable(result.smallest) ? result.smallest : smallestSaid(project);
  const turning = listTurns(result) ? result : undefined;
  return {
    againstMeaning: (listTurns(result) ? AGAINST_MEANING + FACING_MEANING + BETWEEN_MEANING + (models.some((m) => m.sides?.some((s) => s.face === null)) ? SLANT_MEANING : "") + (models.some((m) => notCheckedAs(m).notChecked) ? NOT_CHECKED_MEANING : "") : AGAINST_MEANING + FACING_MEANING) + (models.some(cutWhileTurned) ? ROUND_MEANING : "") + (models.some((m) => m.leftRound) ? LEFT_ROUND_MEANING : "") + (models.some((m) => m.notCheckedRoundSteps?.length) ? UNCHECKED_ROUND_MEANING : ""),
    smallestDifference: smallest,
    againstModels: models.map((part) => {
      if (typeof part.unchecked === "string") {
        return { model: part.model, name: modelName(result, project, part.model), checked: false, why: whyKind(part.why) ?? "unchecked", says: part.unchecked };
      }
      const overlaps = (result.overlaps ?? []).filter((o) => o.models.includes(part.model));
      const standing = unaccountedCut(part, smallest);
      const notMade = notMadeOf(result, project, part);
      const unseen = cutWhileTurned(part) || uncheckedRoundLine(part, project) !== null;
      const { left, leftSloped } = leftFromAbove(part, project, smallest);
      const shapes = shapesToSay(result, part, project);
      return {
        model: part.model,
        name: modelName(result, project, part.model),
        checked: true,
        says: said(part, project, smallest, notMade, result),
        leftOnLevelFaces: foundAs(left),
        leftOnSlopedFaces: foundAs(leftSloped),
        ...(part.places && (left || !part.end?.left)
          ? {
              places: {
                count: part.places.count,
                area: r3(part.places.area),
                largest: part.places.largest.slice(0, 5).map((p) => ({ most: r3(p.most), at: [r3(p.at[0]), r3(p.at[1])], area: r3(p.area), ...(p.shape !== undefined ? { shape: p.shape } : {}) })),
              },
            }
          : {}),
        ...sidesWithRound(betweenAs(part, project, notMade), result, project, part.model),
        ...notCheckedAs(part, notMade),
        cutLooseByStep: looseAs(part.cutLoose, project, result),
        ...tookAs("tookOutByStepTiedToTheModel", byStep(part.tied, project, turning), roundByStep(part.tiedRound, project, turning)),
        tookOutByFacing: byStep(part.faced, project, turning),
        ...tookAs("tookOutByDrawnStep", byStep(part.drawn, project, turning), roundByStep(part.drawnRound, project, turning)),
        cutIntoAtTheEnd: foundAs(part.end?.cutInto),
        cutIntoWithNoStepKnown: unseen ? null : foundAs(standing),
        ...(standing && unseen ? { cutIntoPerhapsWhileTheBarTurned: foundAs(standing) } : {}),
        ...roundFields(part, project),
        ...(shapes ? { shapes: shapesAs(shapes, project) } : {}),
        ...(shapes && shapes.length < part.shapes!.length ? { shapesSaidByTheTurning: { count: part.shapes!.length - shapes.length, says: TURNED_SHAPES_SAY } } : {}),
        overlaps: overlaps.slice(0, OVERLAPS_MOST).map((o) => {
          const other = o.models[0] === part.model ? o.models[1] : o.models[0];
          return { withModel: other, name: modelName(result, project, other), area: r3(o.area), at: [r3(o.at[0]), r3(o.at[1])] };
        }),
        ...(overlaps.length > OVERLAPS_MOST ? { overlapsInAll: overlaps.length } : {}),
      };
    }),
  };
}

/**
 * What the stock holds over each part after `at` entries of the list, from that entry's own check, with a line for each. Nothing for
 * the fresh stock or an older core.
 */
export function describeHeldAt(result: StockTimeline, project: Project, at: number) {
  const step = at > 0 ? result.steps[at - 1] : undefined;
  if (!step?.against) return {};
  const side = listTurns(result) ? step.side : undefined;
  return {
    heldAtThisPoint: step.against.map((a) => ({
      model: a.model,
      name: modelName(result, project, a.model),
      says: heldSays(a.held, a.cutInto, a.cutRound, uncheckedAtSlant(result, project, a.model, step.side), uncheckedRoundBy(result, project, a.model, at), isFacing(project, step.stepId)),
      ...(side ? { side: side.side } : {}),
      ...heldAs(a.held, side, isOnAxis(project)),
      // Null would read as nothing taken, which is not known of a cut not checked.
      ...(a.notCheckedRound ? { notCheckedRound: true, cutIntoByThisStep: undefined } : { cutIntoByThisStep: placeAs(a.cutInto, side, isOnAxis(project)) ?? roundAs(a.cutRound) }),
      ...(step.tied !== undefined ? { thisStepIsTiedToTheModel: step.tied } : {}),
    })),
  };
}

/**
 * What the last step of the list itself took out of each part, and whether that step is tied to the model: what `heldAtThisPoint` has
 * besides what the end of the list has, said under a name that says so. Nothing for the fresh stock or an older core.
 */
export function describeLastStep(result: StockTimeline, project: Project, at: number) {
  const step = at > 0 ? result.steps[at - 1] : undefined;
  if (!step?.against) return {};
  const side = listTurns(result) ? step.side : undefined;
  return {
    lastStepTook: step.against.map((a) => ({
      model: a.model,
      name: modelName(result, project, a.model),
      step: project.steps.find((s) => s.id === step.stepId)?.name ?? step.stepId,
      ...(side ? { side: side.side } : {}),
      // Null would read as nothing taken, which is not known of a side not checked.
      ...(a.notCheckedRound
        ? { notCheckedRound: true, says: "What this step cut while the bar turned is not checked against the part: nothing was looked for." }
        : !a.cutInto && !a.cutRound && uncheckedAtSlant(result, project, a.model, step.side)
          ? { says: uncheckedAtSlant(result, project, a.model, step.side) }
          : { tookOutOfThePart: placeAs(a.cutInto, side, isOnAxis(project)) ?? roundAs(a.cutRound) }),
      ...(a.cutInto && isFacing(project, step.stepId) ? { says: facingSays("this Facing", a.cutInto.most) } : {}),
      ...(step.tied !== undefined ? { thisStepIsTiedToTheModel: step.tied } : {}),
    })),
  };
}

/** What the colours of a picture of the difference mean, on a stock of the colour `stock`: the colours are chosen to stand out from it. */
export function againstLegend(smallest: number, stock: string) {
  const colours = againstColours(stock);
  const means: Record<AgainstKind, string> = {
    left: "material left on level faces of a part: stronger with more",
    sloped: "material left on sloped or curved faces: a pocket down to the part leaves stairs, which a finish step goes over, but for corners its ball does not get into",
    fault: "a cut into a part by a step tied to the model, by a Facing, or by none known: a FAULT",
    drawn: "a cut into a part by any other drawn step: what the user drew, no fault",
  };
  return {
    colours: (Object.keys(colours) as AgainstKind[]).map((kind) => ({ colour: colours[kind], means: means[kind] })),
    scale: `${legendScale(smallest)}: the colour is weakest at the first number, the smallest difference said, and full at the second`,
    elsewhere: "the stock as in a picture without `against`",
  };
}

/** Whether some cell of a snapshot's difference has a colour: an array of nothing said draws nothing. */
export function hasDifferenceAt(result: StockTimeline, at: number, smallest = 0.05): boolean {
  const snapshot = result.snapshots[at];
  const diff = snapshot?.against;
  if (!diff || diff.length === 0) return false;
  for (let k = 0; k < diff.length; k++) if (againstColour(diff[k], snapshot.againstKinds?.[k], smallest)) return true;
  return false;
}

/**
 * Why a picture asked to show the difference shows none, in a true sentence: the project has no part, the core does not say, no
 * part is checked, or the parts are checked and nothing differs at this point. Null where it is drawn.
 */
export function whyNoColours(result: StockTimeline, project: Project, at: number, smallest: number): string | null {
  if ((project.design?.models?.length ?? 0) === 0) return "The project has no 3D part to hold the stock against, so the picture is drawn without the difference.";
  if (result.models === undefined) return "This core does not say how the stock differs from the parts, so the picture is drawn without the difference.";
  if (!result.models.some((m) => typeof m.unchecked !== "string")) return "No part of a 3D model is checked (timeline_build says why), so the picture is drawn without the difference.";
  if (!hasDifferenceAt(result, at, smallest)) {
    const round = result.models.map((m) => uncheckedRoundBy(result, project, m.model, at)).find((line) => line !== null);
    return round
      ? `Nothing found differs from the parts by ${smallest} mm or more at this point in what was checked, so there is nothing to colour; ${round}.`
      : `The parts are checked and nothing differs from them by ${smallest} mm or more at this point, so there is nothing to colour.`;
  }
  return null;
}

/** What the last worked-out stock found of each part, for project_get: whether it is worked out, failed, up to date or out of date, and a line for each part. */
export function describeLastCheck(timeline: Timeline | null, project: Project) {
  const models = project.design?.models ?? [];
  if (models.length === 0) return {};
  const smallestDifference = smallestSaid(project);
  const none = new Map<number, string | null>();
  if (timeline && !timeline.result && timeline.errors.length > 0) {
    return { stockCheck: { state: "failed", smallestDifference, firstError: timeline.errors[0], note: "The stock could not be worked out: timeline_build tries again and reports every error." }, lastCheck: none };
  }
  const result = timeline?.result;
  if (!timeline || !result) {
    return { stockCheck: { state: "notWorkedOut", smallestDifference, note: "The stock is not worked out: timeline_build does it, and then tells how it differs from each part." }, lastCheck: none };
  }
  const upToDate = timeline.project === project;
  const state = upToDate ? "upToDate" : "outOfDate";
  if (result.models === undefined) {
    return { stockCheck: { state, smallestDifference, note: "This core does not give the check against the model." }, lastCheck: none };
  }
  const smallest = usable(result.smallest) ? result.smallest : smallestDifference;
  const lastCheck = new Map<number, string | null>(
    models.map((m) => {
      const part = result.models?.find((p) => p.model === m.id);
      if (!part) return [m.id, null];
      const line = typeof part.unchecked === "string" ? `not checked: ${part.unchecked}` : said(part, timeline.project, smallest, notMadeOf(result, timeline.project, part), result);
      return [m.id, upToDate ? line : `out of date: ${line}`];
    }),
  );
  return {
    stockCheck: {
      state,
      smallestDifference,
      ...(upToDate ? {} : { note: "The project has changed since the stock was last worked out: timeline_build makes this current." }),
    },
    lastCheck,
  };
}
