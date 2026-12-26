// The marks on a slant's own page: each place the check against the part found with the bar turned to that angle, in the frame of that
// page (X along the bar from its left end, Y from the front of the bar as seen there, mm). The words of a mark are the part's card's
// (`cardOf`), and a row the card does not say is not marked. A step's own cut into a part, which the card does not list by step, is
// said in the card's words too. Free of the window.

import type { Found, Project, SideChecked, StockTimeline } from "../core/types";
import { mmShort, sideLabel } from "./between";
import { isFacing } from "./facedCard";
import { cardOf, quoted, type CardLine } from "./partCard";
import { coreAngle } from "./slant";

export interface SlantMark {
  x: number;
  y: number;
  /** As the card's row: a fault or a fact. */
  tone: CardLine["tone"];
  /** One finding to a line. */
  text: string;
}

/** The card's rows of a side that have a place, by the end of their key, and the finding each is of. */
const ROWS: [string, (side: SideChecked) => Found | null | undefined][] = [
  ["tied", (side) => side.tied],
  ["faced", (side) => side.faced],
  ["cut", (side) => side.end?.cutInto],
  ["drawn", (side) => side.drawn],
  ["left", (side) => side.end?.left],
  ["sloped", (side) => side.end?.leftSloped],
];

const placeOf = (found: Found | null | undefined): [number, number] | null => {
  const [x, y] = found?.at ?? [];
  return typeof x === "number" && typeof y === "number" && Number.isFinite(x) && Number.isFinite(y) ? [x, y] : null;
};

/** The marks of the page of `angle`: none unless the bar is on the axis, the angle a slant and `timeline` that of `project` as it is. */
export function slantMarks(timeline: { project: Project; result: StockTimeline | null } | null, project: Project, angle: number): SlantMark[] {
  const turned = coreAngle(angle);
  if (project.base.held !== "axis" || turned % 90 === 0 || !timeline?.result || timeline.project !== project) return [];
  const result = timeline.result;
  const models = project.design?.models ?? [];
  const marks: SlantMark[] = [];
  const here = (at: [number, number]) => marks.find((mark) => mark.x === at[0] && mark.y === at[1]);
  for (const model of models) {
    const card = cardOf(timeline, project, model);
    const part = result.models?.find((m) => m.model === model.id);
    if (card.state !== "checked" || !part) continue;
    // Two parts' findings are told apart by the part's name.
    const whose = models.length > 1 ? `${part.name}: ` : "";
    const add = (at: [number, number], tone: CardLine["tone"], words: string) => {
      const mark = here(at);
      if (!mark) return void marks.push({ x: at[0], y: at[1], tone, text: `${whose}${words}` });
      mark.text += `\n${whose}${words}`;
      if (tone === "check") mark.tone = tone;
    };
    for (const side of part.sides ?? []) {
      if (side.face !== null || side.angle === undefined || coreAngle(side.angle) !== turned) continue;
      for (const [key, found] of ROWS) {
        const line = card.lines.find((row) => row.key === `side${side.side}-${key}`);
        const at = placeOf(found(side));
        if (line && at) add(at, line.tone, line.text);
      }
    }
    for (const step of result.steps) {
      if (step.side?.face !== null || step.side.angle === undefined || coreAngle(step.side.angle) !== turned) continue;
      const cut = step.against?.find((a) => a.model === model.id)?.cutInto;
      const at = placeOf(cut);
      // Where a row of the card already marks the place, the step's own is the same cut.
      if (!cut || !at || here(at)) continue;
      const name = project.steps.find((s) => s.id === step.stepId)?.name;
      const facing = isFacing(project, step.stepId);
      const fault = step.tied || facing;
      const by = name !== undefined ? quoted(name) : step.tied ? "an operation with depths from the part" : "a step";
      add(at, fault ? "check" : "plain", `${sideLabel(step.side.side, step.side.angle)} · ${fault ? "Cut into by" : "Cut as drawn by"} ${by}: up to ${mmShort(cut.most)} mm`);
    }
  }
  return marks;
}
