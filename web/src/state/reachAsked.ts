// What the bands of the reach ask of the core for a step, and the asking itself: the step's cuts (`stepCuts`), then the reach along
// the bar with a spot for each shape (`reachOnBar`). One answer for one question; free of the window, so that it can be tested.

import type { BarReach, Design, Project, ReachAsk, ShapeCut, Step, Tool } from "../core/types";
import { coreWords } from "../agent/axis";
import { barAngle } from "./axisTurn";
import { resolveTool, stepSetup, stepToolIds } from "./model";
import { flatOrOver, said, shapeSpots, shortLine, type Said, type ShapeSpot } from "./reachBands";

export interface ReachQuestion {
  project: Project;
  step: Step;
  tool: Tool;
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
  return { question: { project, step, tool, angle: barAngle(project.steps, at) }, tools: own };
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
}

const words = (e: unknown) => coreWords(e instanceof Error ? e.message : String(e));

export async function askReach(core: ReachCore, question: ReachQuestion): Promise<ReachAnswer> {
  const { project, step, tool, angle } = question;
  const none = (line: string, detail = line): ReachAnswer => ({ reach: null, spots: [], said: { marked: [], line, detail } });
  // Shapes the core cannot say the cuts of are not marked, and the line says so: the bands are still the bit's.
  let cuts: ShapeCut[] = [];
  let unchecked: string | null = null;
  try {
    const got = await core.cuts(project, step.id);
    if (got && "cuts" in got) cuts = got.cuts;
    else if (got) unchecked = got.refused.join(" ");
  } catch (e) {
    unchecked = words(e);
  }
  const design: Design | null = project.design;
  const thickness = project.base.thickness;
  const spots = design
    ? shapeSpots({
        design,
        task: step.task,
        tool,
        cuts,
        plan: [design.width * design.scale, design.height * design.scale],
        angle,
        throughDepth: thickness + stepSetup(step, project).throughCut,
      })
    : [];
  const pass = step.cutOverrides?.[tool.id]?.stepdown;
  const ask: ReachAsk = {
    tool,
    angle,
    ...(step.setup ? { safeHeight: step.setup.safeHeight } : {}),
    ...(pass !== undefined ? { pass } : {}),
    ...(spots.length > 0 ? { spots: spots.map((s) => s.spot) } : {}),
  };
  try {
    const reach = await core.reach(project, ask);
    if (!reach) return none("There is no drawing to say how long the bar is.");
    let told = said(reach, spots);
    if (told.line === null && unchecked !== null) told = { marked: [], line: `Shapes are not checked: ${shortLine(unchecked)}`, detail: unchecked };
    else if (told.line === null && !flatOrOver(angle)) told = { marked: [], line: "Shapes are checked with the bar at 0 or 180 only.", detail: null };
    return { reach, spots, said: told };
  } catch (e) {
    const line = words(e);
    return none(shortLine(line), line);
  }
}
