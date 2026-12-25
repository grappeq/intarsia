// What the bands of the reach ask of the core for a step, and the asking itself: the step's cuts (`stepCuts`), then the reach along
// the bar with a spot for each shape (`reachOnBar`). One answer for one question; free of the window, so that it can be tested.

import type { BarReach, Design, Project, ReachAsk, ReachSpot, ShapeCut, Step, Tool } from "../core/types";
import { coreWords } from "../agent/axis";
import { barAngle } from "./axisTurn";
import { resolveTool, stepSetup, stepToolIds } from "./model";
import { reachAsk } from "./reachBit";
import { facingMargin, leftOut, notMarked, said, shapeSpots, shortLine, shoulderUnjudged, throughAnswer, throughAsk, wholeSpot, type Said, type ShapeSpot } from "./reachBands";

export interface ReachQuestion {
  project: Project;
  step: Step;
  /** The bit the bands are of. */
  tool: Tool;
  /** All of the step's bits, each of which the shapes are checked for. */
  all: Tool[];
  /** What the bar is turned to as the step is cut, degrees. */
  angle: number;
}

/** What the overlay is of: a question for the core, or the few words that say why there is none. */
export type Asked = { question: ReachQuestion; tools: Tool[] } | { words: string };

/** The question of the step `stepId`, with the tool `chosen` of its own where it has several; else its first. */
export function questionOf(project: Project, stepId: string | null, tools: Tool[], chosen: string | null): Asked {
  const at = project.steps.findIndex((step) => step.id === stepId);
  const step = project.steps[at];
  if (!step) return { words: "Open a step to see how deep its bit reaches." };
  if (step.task.type === "turn" || step.task.type === "glue" || step.task.type === "saw") return { words: "This step cuts nothing: open one that does." };
  const own = stepToolIds(step).flatMap((id) => resolveTool(id, tools, project) ?? []);
  const tool = own.find((t) => t.id === chosen) ?? own[0];
  if (!tool) return { words: "Choose the step's tool to see how deep it reaches." };
  return { question: { project, step, tool, all: own, angle: barAngle(project.steps, at) }, tools: own };
}

/** The calls of the core the answer is made of. */
export interface ReachCore {
  cuts(project: Project, stepId: string): Promise<{ cuts: ShapeCut[] } | { refused: string[] } | null>;
  reach(project: Project, ask: ReachAsk): Promise<BarReach | null>;
}

export interface ReachAnswer {
  reach: BarReach | null;
  spots: ShapeSpot[];
  said: Said;
  /** What the step's other bits are refused, a line each. */
  also: string[];
  /** What is not marked and why, so that no mark is not read as "fits". */
  note: string | null;
}

const words = (e: unknown) => coreWords(e instanceof Error ? e.message : String(e));

export async function askReach(core: ReachCore, question: ReachQuestion): Promise<ReachAnswer> {
  const { project, step, tool, all, angle } = question;
  const none = (line: string, detail = line): ReachAnswer => ({ reach: null, spots: [], said: { marked: [], line, detail }, also: [], note: null });
  const whole = notMarked(step.task, angle);
  // Shapes the core cannot say the cuts of are not marked, and the line says so: the bands are still the bit's.
  let cuts: ShapeCut[] = [];
  let unchecked: string | null = null;
  if (whole === null) {
    try {
      const got = await core.cuts(project, step.id);
      if (got && "cuts" in got) cuts = got.cuts;
      else if (got) unchecked = got.refused.join(" ");
    } catch (e) {
      unchecked = words(e);
    }
  }
  const design: Design | null = project.design;
  const thickness = project.base.thickness;
  const setup = stepSetup(step, project);
  const spotsFor = (bit: Tool) =>
    design
      ? shapeSpots({
          design,
          task: step.task,
          tool: bit,
          cuts,
          plan: [design.width * design.scale, design.height * design.scale],
          angle,
          throughDepth: thickness + setup.throughCut,
          regionIds: step.regionIds,
          margin: facingMargin(project.steps, step),
          allowance: setup.finishAllowance,
        })
      : [];
  // The bar's picture asks the same, without the shapes' places.
  const at = project.steps.indexOf(step);
  const send = (bit: Tool, spots: ReachSpot[]) => core.reach(project, reachAsk(project, bit, at, spots.length > 0 ? { spots } : {}));
  // The answer has a spot for each of `spots`, a hole through the material's two asks made one.
  const askFor = async (bit: Tool, spots: ShapeSpot[]): Promise<BarReach | null> => {
    const extra = spots.filter((s) => s.through).map((s) => throughAsk(s.spot, thickness));
    const got = await send(bit, [...spots.map((s) => s.spot), ...extra]);
    if (!got || got.refused !== null || extra.length === 0) return got;
    let next = spots.length;
    return { ...got, spots: spots.map((s, i) => (s.through ? throughAnswer(got.spots[i], got.spots[next++], got.most, bit.name) : got.spots[i])) };
  };
  const wholeStock = step.task.type === "facing" && step.regionIds.length === 0 && whole === null && design !== null;
  let spots = spotsFor(tool);
  try {
    let reach = await askFor(tool, spots);
    if (!reach) return none("There is no drawing to say how long the bar is.");
    // A facing of the whole stock goes where the core says a tool does: asked once that is known.
    if (wholeStock && reach.refused === null) {
      spots = wholeSpot(step.task, tool, reach.stretches, [design.width * design.scale, design.height * design.scale]);
      reach = await askFor(tool, spots);
      if (!reach) return none("There is no drawing to say how long the bar is.");
    }
    let told = said(reach, spots, reach.spots, reach.refused !== null ? tool.name : undefined);
    if (reach.refused === null && unchecked !== null && told.line === null) told = { marked: [], line: `Shapes are not checked: ${shortLine(unchecked)}`, detail: unchecked };
    const also: string[] = [];
    let note = whole ?? (design ? leftOut(design, step.task, cuts) : null);
    const shoulder = all.find((bit) => shoulderUnjudged(bit, spotsFor(bit), thickness));
    if (shoulder) note = `Through holes are not checked for how far down the shank of ${shoulder.name} comes.`;
    if (reach.refused === null) {
      for (const bit of all.filter((t) => t.id !== tool.id)) {
        const its = spotsFor(bit);
        if (its.length === 0) continue;
        const got = await askFor(bit, its);
        const more = got && got.refused === null ? said(got, its, got.spots, bit.name) : null;
        if (!got || got.refused !== null) note = `Shapes are not checked for ${bit.name}.`;
        if (!more || more.line === null) continue;
        const marked = [...new Set([...told.marked, ...more.marked])].sort((a, b) => a - b);
        const detail = [told.detail, more.detail].filter(Boolean).join(" ");
        if (told.line === null) told = { marked, line: more.line, detail };
        else {
          told = { ...told, marked, detail };
          also.push(more.line);
        }
      }
    }
    return { reach, spots, said: told, also, note };
  } catch (e) {
    const line = words(e);
    return none(shortLine(line), line);
  }
}
