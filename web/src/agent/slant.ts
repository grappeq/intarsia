// What the agent's commands do of a bar on the 4th axis at a slant, apart from commands.ts: a turn given by the face to bring up, the
// part's shapes of an angle kept up before and after a command (no React hook runs for one), a board's size said only as the core has it,
// and the stock looked at from an angle that was cut. Nothing here works a size or a place out. No window.

import { core } from "../core/client";
import type { Built, Project, StepSide, StockTimeline } from "../core/types";
import { cardStock } from "../components/fileStatus";
import { anglesAsked } from "../model/angleShapes";
import { askLook, cutAngles, fullerWords } from "../model/lookViews";
import { angleKeeper } from "../model/live";
import { angleOfKey } from "../model/shapeFaces";
import { coreAngle, hasSlantTurn, isSlantAngle, saidOfStep, sizeSaid } from "../model/slant";
import { barAngle } from "../state/axisTurn";
import { stepWhereBy } from "../state/stepWhere";
import { bringToAngle, type Vec3 } from "../state/bringAsk";
import { stockColor } from "../state/model";
import { coreWords, isOnAxis } from "./axis";
import type { Host } from "./host";
import { reliefPng } from "./render";

const r3 = (n: number) => Math.round(n * 1000) / 1000;

/**
 * The input of step_add or step_update with `task.face`, the direction a face looks out to, made into the turn `to` the angle that brings
 * it up: the core's to say, as the page asks it for a face clicked. `at` is the place of the turn in the list. Refused, in the core's
 * words with the nearest angle, where no turn brings the face up; the caller then changes nothing. The input as it is without a face.
 */
export async function withFaceAngle<I extends Record<string, any>>(input: I, project: Project, at: number, refused: (why: string) => Error): Promise<I> {
  const face = input.task?.face;
  if (face === undefined) return input;
  if (!isOnAxis(project)) throw refused("task.face turns a bar on the 4th axis: the stock is held on the bed. Give a turn by hand there (about and angle, moves, or up and front).");
  const answer = await bringToAngle(project.steps.slice(0, at), "", face as Vec3, (angle, way) => core.call("angleBringingUp", angle, way));
  if ("warn" in answer) throw refused(coreWords(answer.warn));
  const { face: _face, ...task } = input.task;
  return { ...input, task: { ...task, to: answer.angle } };
}

/**
 * Writes the part's shapes of each slant the list wants, by the keeper the page's hook calls, and waits for them: a command answers
 * without waiting for the page to draw. Nothing on the bed, nor where no angle is wanted and no shape of one is in the drawing.
 */
export async function shapesKept(host: Host): Promise<void> {
  const wanted = () => {
    const { project } = host.state();
    return anglesAsked(project).length > 0 || (project.base.held === "axis" && !!project.design?.regions.some((r) => r.feature && angleOfKey(r.feature.key) !== null));
  };
  if (!wanted()) return;
  const applied: Promise<unknown>[] = [];
  const look = () => angleKeeper(host.state().project, (update) => void applied.push(host.apply({ type: "updateProject", update })));
  await Promise.all(look());
  // Once more: what another had asked for is written here, where the caller can wait for it.
  await Promise.all(look());
  await Promise.all(applied);
}

/** What project_get says of a shape of a direction: the angle the bar is turned to for it. Nothing for any other shape. */
export function shapeAngleSaid(key: string): { angle?: number } {
  const angle = angleOfKey(key);
  return angle === null ? {} : { angle };
}

/**
 * The board of a step's file as it is said: at a slant the core's size for the step, and nothing where the core has not said it, since
 * the file's own box is that of the bar turned and no board. Elsewhere the file's own.
 */
export function boardSaid(project: Project, stepId: string, built: Built["stock"], sides: readonly StepSide[]): { board?: Built["stock"] } {
  const at = project.steps.findIndex((step) => step.id === stepId);
  const side = sides.find((s) => s.stepId === stepId);
  if (!isOnAxis(project) || at < 0 || !isSlantAngle(barAngle(project.steps, at + 1))) return { board: round(built) };
  const said = saidOfStep(side);
  return said.size && said.angle === barAngle(project.steps, at + 1) ? { board: round(cardStock(project, stepId, built, side)) } : {};
}

/**
 * The board of a file of several steps: with a slant in the list it is said only where every step that cuts in it is at one angle, as
 * `boardSaid` says it for that step.
 */
export function fileBoardSaid(project: Project, stepIds: readonly string[], built: Built["stock"], sides: readonly StepSide[]): { board?: Built["stock"] } {
  if (!isOnAxis(project) || !hasSlantTurn(project)) return { board: round(built) };
  const cutting = project.steps.flatMap((step, i) => (stepIds.includes(step.id) && step.task.type !== "turn" ? [{ id: step.id, angle: barAngle(project.steps, i) }] : []));
  if (cutting.length === 0 || cutting.some((c) => c.angle !== cutting[0].angle)) return {};
  return boardSaid(project, cutting[0].id, built, sides);
}

/**
 * The stock's thickness as it lies at a step, for what a step still lacks: at a slant the core's size, and none while it has not said it,
 * so that no line is worked out from the bar as it first lay.
 */
export function thicknessSaid(sides: readonly StepSide[], stepId: string, project: Project): number | undefined {
  const where = stepWhereBy(sides, stepId, project);
  return where.sized === false ? undefined : where.thickness;
}

const round = (stock: Built["stock"]): Built["stock"] => Object.fromEntries(Object.entries(stock).map(([k, v]) => [k, typeof v === "number" ? r3(v) : v])) as Built["stock"];

/**
 * stock_render's picture with the bar turned to `angle` after `at` steps, the core's view and page of that angle: the answer, or in `why`
 * why there is none. Only an angle that has been cut at by then has a view, as on the page; no other view is given under its name.
 */
export async function seenAtAngleSaid(
  result: StockTimeline,
  project: Project,
  lists: Parameters<typeof stockColor>[1],
  at: number,
  width: number,
  angle: number,
): Promise<{ why: string } | { said: Record<string, unknown> }> {
  if (!isOnAxis(project) || !hasSlantTurn(project)) return { why: "seenAtAngle looks at a bar on the 4th axis whose list turns to a slant: this one has none. Use seenFrom for a face, or from above or below." };
  const wanted = coreAngle(angle);
  const cut = cutAngles(result.steps, at);
  const none = `There is no view with the bar turned to ${wanted}° after ${at === 0 ? "none of the steps" : `${at} step${at === 1 ? "" : "s"}`}: `;
  if (!cut.includes(wanted)) return { why: `${none}${cut.length > 0 ? `only the angles cut at by then have one: ${cut.map((a) => `${a}°`).join(", ")}.` : "no step has cut by then."}` };
  const seen = await askLook((name, ...args) => core.call(name, ...args) as never, project, at, wanted);
  if (!seen?.page) return { why: `${none}the core keeps none. Call timeline_build and ask again.` };
  const { nx, ny, cell, thickness } = seen.seen;
  const picture = reliefPng({ nx, ny, cell, heights: seen.heights, colors: [stockColor(project, lists)], thickness }, width);
  const last = at === 0 ? undefined : project.steps.find((j) => j.id === result.steps[at - 1].stepId);
  const size = sizeSaid([seen.page.width, seen.page.depth, seen.page.thickness]);
  const fuller = fullerWords(project, cell);
  return {
    said: {
      what: `the stock seen with the bar turned to ${wanted}° after ${at === 0 ? "none of the steps" : `"${last?.name ?? at}"`}`,
      seenAtAngle: wanted,
      from: seen.seen.from,
      at,
      of: result.steps.length,
      ...(size ? { page: { width: r3(size[0]), depth: r3(size[1]), thickness: r3(size[2]) } } : {}),
      note: `Seen from above with the bar turned so, as the stock stands after \`at\`.${fuller ? ` ${fuller}` : ""}`,
      deepest: r3(-picture.lowest),
      ...(picture.through ? { cutThrough: true } : {}),
      images: [{ mimeType: "image/png", data: picture.data, label: `With the bar turned to ${wanted}°, as simulated; darker where it is cut further.` }],
    },
  };
}
