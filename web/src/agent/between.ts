// What an agent is told of how a list that turns the material leaves each part: what each side did to it, what stands between two
// sides' cuts, what still joins it, and for a step that stops short of another side's cut or has tabs, what became of them. Free of the
// window and of the core. A list with no turn gives the core none of it, and none of these names are in its answers.

import type { Face, Found, Joint, LastCut, LeftBetween, PartChecked, Project, StockTimeline, TimelineStep } from "../core/types";
import { BESIDE_BREAK, furthest, PERHAPS, thinnestBesideBreak } from "../model/between";
import { pageName } from "../model/edgeView";
import { isEdgeFace } from "../model/shapeFaces";
import { coreAngle } from "../model/slant";
import { isOnAxis } from "./axis";
import { facingSays } from "./facingInto";
import { NONE_NOT_MADE, type NotMade } from "../model/sidesNotMade";

const r3 = (n: number) => Math.round(n * 1000) / 1000;
const usable = (n: unknown): n is number => typeof n === "number" && Number.isFinite(n);

/** What the words of the sides, of what stands between them and of what joins mean, said once with the answer of a list with a turn. */
export const BETWEEN_MEANING =
  " The list turns the material over, so each part is also told side by side (sides: what each side's own steps took out of it, and on the last side of each face what stands over it seen from that face; a side's number is its place in the list, side 1 first). leftBetweenSides is material that stands between the cuts of two sides where both have cut over one another and the part has nothing between: it joins the part to the rest of the stock, and is a FAULT to report (places, the thickest in mm and where, its area; lastCutBy is the later step that cut there, shortBy how far it stops short of the other side's cut and meetsAtDepth the depth from its own face that would meet it). The file is still given. stillJoined is what holds the part to the stock after the last step, place by place: a tab (with the step that made it, asCut its thickness as cut, and where a later side cut into it cutIntoFrom the side and cutIntoBy the step; thickness is what is left) or other material beside the part; list holds at most 12 and more says how many it left out. A tab cut into is a plain fact, a FAULT only where nothing is left of it. Every `at` is in the drawing's frame, except those of a side on an edge: they are on that edge's page (the material seen from above with that edge up), and atIsOn beside one says so. In steps, shortOf says a step stops short of another side's cut and tabsHeld how many of a step's tabs stand whole after the last step. A thickness or shortBy with saidTo beside it is known only to that many mm of material, because an end of it was cut standing on an edge: it can be thinner. With perhapsCutThrough it may be cut through: report it to the user as not safe to rely on. A side named with no step is an edge's, and between can name one side twice (two cuts from one edge). In leftBetweenSides, thickest, thickestSaidTo (how far it is known, where given), at, between and lastCutBy are of the thickest place; thinnest, where given, is the least at the places with an end cut standing on an edge, at thinnestAt, and the saidTo there is its own: read both. In one of its largest that gives thinnest, that is the one to read; thickest there, at thickestAt and known to thickestSaidTo, stands beside a round hole's axis and does not say how near the cuts come. Against a cut made standing on an edge, shortBy (also in shortOf) is the least that stands and meetsAtDepth the depth that first meets that cut, not one that clears it everywhere. brokenIntoBeside: the cut has already broken into the edge's cut beside the place. What stands there is material all the same, often only the wall of a round hole, and its step is not warned that it stops short. In stillJoined a place's saidTo is of its thickness, and thinnest, where given, is the least that stands at it, to thinnestSaidTo.";

/** Said after `BETWEEN_MEANING` where a side of the list is at a slant. */
export const SLANT_MEANING =
  " A side at a slant has `angle` and no face, and its places are not in the drawing's frame either: they are on the page of the bar as it lies turned to that angle (X along the bar from its left end, Y to the back from the front of the bar as it is seen there, mm), and atIsOn beside one says so.";

/** The page a place of a side is on, where that is not the drawing's frame: an edge's (on the 4th axis a face of the bar, as the screen says it), or at a slant that of the bar turned to the side's angle. Null else. */
export function pageSaid(side: { face?: Face | null; angle?: number } | null | undefined, onAxis: boolean): string | null {
  if (!side) return null;
  if (side.face === null) return `the page of the bar ${side.angle === undefined ? "at a slant" : `turned to ${coreAngle(side.angle)}°`}`;
  return side.face && isEdgeFace(side.face) ? pageName(side.face, onAxis) : null;
}

/** Beside a thickness, how far it is said to and that it is perhaps cut through: nothing where it is exact. */
function knownTo(saidTo: number | undefined, perhapsCutThrough?: boolean) {
  return { ...(usable(saidTo) ? { saidTo: r3(saidTo) } : {}), ...(perhapsCutThrough ? { perhapsCutThrough: true } : {}) };
}

/** What stands between the sides in a part's line: the thickest, and where an edge's cut is at an end the least there, each with how far it is said to, and that the least stands beside a break. */
export function leftBetweenSays(web: LeftBetween): string {
  const places = `${web.places} place${web.places === 1 ? "" : "s"}`;
  const to = usable(web.saidTo) ? `, to ${r3(web.saidTo)} mm` : "";
  const thinnest = usable(web.thinnest) ? `, the thinnest ${r3(web.thinnest)} mm${to}${thinnestBesideBreak(web) ? BESIDE_BREAK : ""}` : "";
  const thickestTo = usable(web.thickestSaidTo) ? `, to ${r3(web.thickestSaidTo)} mm,` : "";
  return `up to ${r3(web.thickest)} mm${thickestTo} of material is left between the sides in ${places}${thinnest}${web.perhapsCutThrough ? PERHAPS : ""}`;
}

/** The name of a step, or its id where the project has none such. */
function stepName(project: Project, id: string): string {
  return project.steps.find((s) => s.id === id)?.name ?? id;
}

/** A difference with where it is; `side` the side it was found on, which says the page `at` is on where that is not the drawing's frame. */
function foundIn(found: Found | null | undefined, project: Project, side?: { face?: Face | null; angle?: number }) {
  if (!found || !usable(found.most)) return null;
  const at = Array.isArray(found.at) && usable(found.at[0]) && usable(found.at[1]) ? [r3(found.at[0]), r3(found.at[1])] : null;
  return {
    most: r3(found.most),
    ...(at ? { at } : {}),
    ...(at && pageSaid(side, isOnAxis(project)) ? { atIsOn: pageSaid(side, isOnAxis(project)) } : {}),
    ...(usable(found.area) ? { area: r3(found.area) } : {}),
  };
}

function worstIn(found: (Found & { stepId: string }) | null | undefined, project: Project, side: { face?: Face | null; angle?: number }) {
  const said = foundIn(found, project, side);
  return said && found ? { ...said, stepId: found.stepId, step: stepName(project, found.stepId) } : null;
}

/** A side's line: what it did, said as the part's own says it. */
function sideSays(side: NonNullable<PartChecked["sides"]>[number], notMade: NotMade): string {
  if (side.notChecked && notMade.has(side.side)) return "not checked: a step of this side could not be made; nothing was looked for against the part";
  if (side.notChecked && side.face === null) return "not checked: the part or the bar as seen from there was not at hand; what was cut at that slant is not held against it";
  if (side.notChecked) return "not checked: the part as the edge sees it was not at hand; what was cut on that edge is not held against it";
  const bits: string[] = [];
  if (side.tied && usable(side.tied.most)) bits.push(`FAULT: a step of this side tied to the model took up to ${r3(side.tied.most)} mm out of the part`);
  if (side.faced && usable(side.faced.most)) bits.push(facingSays("a Facing of this side", side.faced.most));
  if (side.drawn && usable(side.drawn.most)) bits.push(`a drawn step of this side took up to ${r3(side.drawn.most)} mm out of the part, as drawn`);
  if (side.end?.cutInto && usable(side.end.cutInto.most)) bits.push(`seen from this ${side.face === null ? "side" : "face"} the stock stands up to ${r3(side.end.cutInto.most)} mm below the part`);
  if (side.end?.left && usable(side.end.left.most)) bits.push(`material left up to ${r3(side.end.left.most)} mm${side.places ? ` in ${side.places.count} place${side.places.count === 1 ? "" : "s"}` : ""}`);
  if (side.end?.leftSloped && usable(side.end.leftSloped.most)) bits.push(`material left on sloped or curved faces up to ${r3(side.end.leftSloped.most)} mm`);
  if (bits.length > 0) return bits.join("; ");
  // A slant's end is read only on the last side at it: with none here, only what this side's own steps took was looked at.
  return side.face === null && !side.end ? "nothing cut into the part is found of this side" : "this side is as the part has it";
}

function lastCutIn(last: LastCut | null | undefined, project: Project) {
  if (!last) return null;
  return { stepId: last.stepId, step: stepName(project, last.stepId), side: last.side, shortBy: r3(last.shortBy), ...knownTo(last.saidTo), meetsAtDepth: r3(last.meets) };
}

function jointIn(joint: Joint, project: Project) {
  const tab = joint.kind === "tab";
  // What it holds by: of a tab cut into, what is left of it, said to a figure of its own.
  const left = tab && joint.cutIntoFrom !== undefined && usable(joint.left) ? joint.left : null;
  const thickness = left ?? joint.thickest;
  // A thinnest as thick as the thickest is the same figure, said to the further of the two.
  const same = Math.abs(joint.thickest - joint.thinnest) < 0.0005;
  const saidTo = left !== null ? joint.leftSaidTo : same ? furthest(joint.thickestSaidTo, joint.saidTo) : joint.thickestSaidTo;
  // The thinnest beside it only where either is read to a cell.
  const thinnest = left === null && !same && (usable(joint.thickestSaidTo) || usable(joint.saidTo));
  // The core marks the joint by its thickest; what is left of a tab is held to the same rule.
  const perhaps = joint.perhapsCutThrough || (left !== null && usable(saidTo) && left <= saidTo);
  return {
    kind: joint.kind,
    ...(tab && joint.stepId !== undefined ? { stepId: joint.stepId, step: stepName(project, joint.stepId) } : {}),
    at: [r3(joint.at[0]), r3(joint.at[1])],
    length: r3(joint.length),
    thickness: r3(thickness),
    ...knownTo(saidTo, perhaps),
    ...(thinnest ? { thinnest: r3(joint.thinnest), ...(usable(joint.saidTo) ? { thinnestSaidTo: r3(joint.saidTo) } : {}) } : {}),
    ...(tab ? { ...(usable(joint.asCut) ? { asCut: r3(joint.asCut) } : {}), ...(joint.cutIntoFrom !== undefined ? { cutIntoFrom: joint.cutIntoFrom } : {}), ...(joint.cutIntoBy !== undefined ? { cutIntoBy: stepName(project, joint.cutIntoBy), cutIntoByStepId: joint.cutIntoBy } : {}) } : {}),
  };
}

/** For a part, what a list with a turn adds: its sides, what stands between them and what still joins it. Nothing for a part of a list with no turn. */
export function betweenAs(part: PartChecked, project: Project, notMade: NotMade = NONE_NOT_MADE) {
  const { sides, leftBetween: web, stillJoined: joined } = part;
  return {
    ...(sides && sides.length > 0
      ? {
          sides: sides.map((side) => ({
            side: side.side,
            ...(side.face === null ? { angle: side.angle } : { face: side.face }),
            says: sideSays(side, notMade),
            ...(side.notChecked ? { notChecked: true } : {}),
            tookOutByStepTiedToTheModel: worstIn(side.tied, project, side),
            tookOutByFacing: worstIn(side.faced, project, side),
            tookOutByDrawnStep: worstIn(side.drawn, project, side),
            ...(side.end ? { left: foundIn(side.end.left, project, side), leftSloped: foundIn(side.end.leftSloped, project, side), cutInto: foundIn(side.end.cutInto, project, side) } : {}),
            ...(side.places ? { placesLeft: { count: side.places.count, area: r3(side.places.area) } } : {}),
          })),
        }
      : {}),
    ...(web
      ? {
          leftBetweenSides: {
            places: web.places,
            thickest: r3(web.thickest),
            ...(usable(web.thickestSaidTo) ? { thickestSaidTo: r3(web.thickestSaidTo) } : {}),
            ...(usable(web.thinnest) ? { thinnest: r3(web.thinnest) } : {}),
            ...(web.thinnestAt ? { thinnestAt: [r3(web.thinnestAt[0]), r3(web.thinnestAt[1])] } : {}),
            ...knownTo(web.saidTo, web.perhapsCutThrough),
            at: [r3(web.at[0]), r3(web.at[1])],
            area: r3(web.area),
            between: web.between,
            lastCutBy: lastCutIn(web.lastCut, project),
            largest: web.largest.map((p) => ({ thickest: r3(p.thickest), ...(p.thickestAt ? { thickestAt: [r3(p.thickestAt[0]), r3(p.thickestAt[1])] } : {}), ...(usable(p.thickestSaidTo) ? { thickestSaidTo: r3(p.thickestSaidTo) } : {}), ...(usable(p.thinnest) ? { thinnest: r3(p.thinnest) } : {}), ...knownTo(p.saidTo, p.perhapsCutThrough), ...(p.brokenIntoBeside ? { brokenIntoBeside: true } : {}), at: [r3(p.at[0]), r3(p.at[1])], area: r3(p.area), between: p.between, lastCutBy: lastCutIn(p.lastCut, project) })),
          },
        }
      : {}),
    ...(joined
      ? {
          stillJoined: {
            places: joined.places,
            tabs: joined.tabs,
            others: joined.others,
            thinnest: joined.thinnest === null || !usable(joined.thinnest) ? null : r3(joined.thinnest),
            ...knownTo(joined.saidTo),
            list: joined.list.map((j) => jointIn(j, project)),
            ...(joined.more > 0 ? { more: joined.more } : {}),
          },
        }
      : {}),
  };
}

/** For a step of the list, what a turn adds: that it stops short of another side's cut, and what became of its tabs. */
export function stepBetweenAs(step: TimelineStep, project: Project) {
  const short = step.shortOf;
  const held = step.tabsHeld;
  return {
    ...(short
      ? { shortOf: { fromSide: short.fromSide, places: short.places, shortBy: r3(short.shortBy), ...knownTo(short.saidTo), meetsAtDepth: r3(short.meets), at: [r3(short.at[0]), r3(short.at[1])] } }
      : {}),
    ...(held
      ? {
          tabsHeld: {
            tabs: held.tabs,
            whole: held.whole,
            gone: held.gone,
            cutInto: held.cutInto.map((t) => ({
              at: [r3(t.at[0]), r3(t.at[1])],
              asCut: r3(t.asCut),
              left: t.left === null || !usable(t.left) ? null : r3(t.left),
              ...knownTo(t.saidTo, t.perhapsCutThrough),
              ...(t.side !== undefined ? { cutIntoFromSide: t.side } : {}),
              ...(t.stepId !== undefined ? { cutIntoBy: stepName(project, t.stepId), cutIntoByStepId: t.stepId } : {}),
            })),
            ...(held.more > 0 ? { more: held.more } : {}),
          },
        }
      : {}),
  };
}

/** Whether the list the core worked out turns the material, as far as it says: some part has sides. */
export function listTurns(result: StockTimeline): boolean {
  return (result.models ?? []).some((m) => (m.sides?.length ?? 0) > 0);
}
