// What the bands of the reach ask of the core for a step, and the asking itself: the step's cuts (`stepCuts`), then the reach along
// the bar with a spot for each shape (`reachOnBar`); a drilling is asked for its holes, which the core gives (`holesOf`). One answer
// for one question; free of the window, so that it can be tested.

import type { AtReachSpot, BarReach, Design, Project, ReachAsk, ReachHole, ShapeCut, Step, Tool } from "../core/types";
import { coreWords } from "../agent/axis";
import { barAngle } from "./axisTurn";
import { resolveTool, stepSetup, stepToolIds } from "./model";
import { reachAsk } from "./reachBit";
import { facingMargin, leftOut, notMarked, said, shapeSpots, shortLine, wholeSpot, type Said, type ShapeSpot } from "./reachBands";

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

const holeSpot = ({ shape, from, across, depth, through }: ReachHole): ShapeSpot => ({ shape, spot: { from, to: from, across: [across, across], depth, through } });

/** The core's answer for a bit with the places asked of it and what it says of each. */
interface Answered {
  reach: BarReach;
  spots: ShapeSpot[];
  answers: readonly AtReachSpot[];
}

export async function askReach(core: ReachCore, question: ReachQuestion): Promise<ReachAnswer> {
  const { project, step, tool, all, angle } = question;
  const none = (line: string, detail = line): ReachAnswer => ({ reach: null, spots: [], said: { marked: [], line, detail }, also: [], note: null });
  const whole = notMarked(step.task, angle);
  // Shapes the core cannot say the cuts of are not marked, and the line says so: the bands are still the bit's.
  let cuts: ShapeCut[] = [];
  let unchecked: string | null = null;
  const drilling = step.task.type === "drill";
  if (whole === null && !drilling) {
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
  // A drilling's places are its holes, which the core gives with what each asks; else they are `spots`.
  const askFor = async (bit: Tool, spots: ShapeSpot[]): Promise<Answered | null> => {
    if (drilling && whole === null) {
      const got = await core.reach(project, reachAsk(project, bit, at, { holesOf: step.id }));
      if (!got) return null;
      if (got.holesRefused?.length) unchecked = got.holesRefused.join(" ");
      const holes = got.holes ?? [];
      return { reach: got, spots: holes.map(holeSpot), answers: holes };
    }
    const got = await core.reach(project, reachAsk(project, bit, at, spots.length > 0 ? { spots: spots.map((s) => s.spot) } : {}));
    return got && { reach: got, spots, answers: got.spots };
  };
  const wholeStock = step.task.type === "facing" && step.regionIds.length === 0 && whole === null && design !== null;
  let spots = spotsFor(tool);
  try {
    let answered = await askFor(tool, spots);
    if (!answered) return none("There is no drawing to say how long the bar is.");
    // A facing of the whole stock goes where the core says a tool does: asked once that is known.
    if (wholeStock && answered.reach.refused === null) {
      answered = await askFor(tool, wholeSpot(step.task, tool, answered.reach.stretches, [design.width * design.scale, design.height * design.scale]));
      if (!answered) return none("There is no drawing to say how long the bar is.");
    }
    const { reach } = answered;
    spots = answered.spots;
    let told = said(reach, spots, answered.answers, reach.refused !== null ? tool.name : undefined);
    if (reach.refused === null && unchecked !== null && told.line === null) told = { marked: [], line: `Shapes are not checked: ${shortLine(unchecked)}`, detail: unchecked };
    const also: string[] = [];
    let note = whole ?? (design ? leftOut(design, step.task, cuts) : null);
    if (reach.refused === null) {
      for (const bit of all.filter((t) => t.id !== tool.id)) {
        const its = spotsFor(bit);
        if (its.length === 0 && !(drilling && whole === null)) continue;
        const got = await askFor(bit, its);
        const more = got && got.reach.refused === null ? said(got.reach, got.spots, got.answers, bit.name) : null;
        if (!got || got.reach.refused !== null) note = `Shapes are not checked for ${bit.name}.`;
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
