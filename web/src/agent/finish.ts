// An agent's commands as far as "Finish to the model" goes: what step_add and step_update take and refuse of it, a stepover
// given in place of the ridge, what step_settings says of it, and what project_get and a build add to their answers. It goes
// round the commands as a whole (`withFinishing`), so that commands.ts keeps what every step shares. No window here.

import { core } from "../core/client";
import type { Project, Step, Tool } from "../core/types";
import { ballOf, ridgeKept, ridgeMost, RIDGE_LEAST, stepoverLeast } from "../model/finish";
import { FINISH_PARTS_ONLY } from "../model/tie";
import { stepCutsShape } from "../model/tiedLook";
import { timeIsEstimate } from "../components/fileStatus";
import { defaultInlay, fmt, resolveTool, STEP_LABELS, TOOL_KIND_LABELS } from "../state/model";
import type { AppState } from "../state/store";
import type { Command, CommandError } from "./commands";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Json = Record<string, any>;
type Refusal = (code: "invalid_input" | "not_found", text: string) => CommandError;

/** The core's words for a start, a depth or material to leave (`build/finish.rs`). */
export const OF_ITS_OWN = "Finishing goes down to the part itself: it takes no start, no greatest depth and no material left on the part. Take them out.";

/** The core's words for a tool that is no ball end mill (`build/finish.rs` `not_a_ball`). */
const NOT_A_BALL: Record<Exclude<Tool["kind"], "ball_end">, string> = {
  flat_end: "a flat end mill, which leaves steps on a slope",
  v_bit: "a V-bit, which leaves grooves on a slope",
  corner_round: "a corner-rounding bit, which shapes only edges",
  drill: "a drill, which cuts only straight down",
  thread_mill: "a thread mill, which cuts only threads",
};

/** The fields a step of another kind says a start, a depth or a leave in. */
const DEPTH_KEYS = ["depth", "startDepth", "start", "deepest", "allowance", "leave", "pocketDepth"];

const SETTINGS = {
  along: 'Which way the passes side by side run where the part is gentle, as the material lies on the machine: "x" (default), left and right, or "y", to and from the front. Where it is steep they go round the part at even heights.',
  ridge: `How high a ridge may stand between two passes, mm, from ${RIDGE_LEAST} to the ball's radius. Default 0.01. The stepover follows from it and the ball, and is not written in the step.`,
  stepover: "Not a setting of the step: step_add and step_update take it in place of ridge, mm between two passes, at most the ball's width. The ridge it leaves is worked out and written. Giving both is refused. It needs the ball end mill chosen.",
  everything: "true: goes over everything inside its shapes. false (default): slopes and curves only, flat floors and upright walls left to an end mill.",
  toolId: "The ball end mill that cuts: a tool id. No other kind of tool finishes.",
  fromModel: "Always tied to the model and down to the part: { toModel: {} }. Leave it out. It takes no start, depth or material to leave.",
};

/** What step_add and step_update add to their descriptions. */
const SAID = {
  add: ' A finish step ("Finish to the model") goes over a part\'s slopes and curves with a ball end mill, down to the part: its shapes are the part\'s outline or its sloped and curved faces (kind surface). Clear the part first, with a pocket down to the part. Its settings are along, ridge, everything and toolId; task.stepover may be given in place of task.ridge. The answer gives ridge, stepover and timeIsEstimate; where it cannot be cut, `refused` says why (with the material on the 4th axis it waits).',
  update: " A finish step takes task.stepover in place of task.ridge; it takes no depth, start or material to leave, only a ball end mill, and only a part's outline or sloped and curved faces.",
  estimate: " Where a step finishes to the model, timeIsEstimate is true: say that the time is an estimate.",
};

/** The one ball end mill of the list, where there is no choice. */
const onlyBall = (tools: readonly Tool[]): string | null => {
  const balls = tools.filter((t) => t.kind === "ball_end");
  return balls.length === 1 ? balls[0].id : null;
};

/**
 * The input of a step_add (`was` undefined) or a step_update of a finishing step, checked and with a stepover made into the
 * ridge: what the command itself then makes of it as of any step.
 */
async function prepared(input: Json, now: () => AppState, was: Step | undefined, refuse: Refusal): Promise<Json> {
  const state = now();
  const bad = (text: string) => refuse("invalid_input", text);
  const task: Json = { ...(input.task ?? {}) };
  for (const key of DEPTH_KEYS) if (task[key] !== undefined) throw bad(`task.${key}: ${OF_ITS_OWN}`);
  if (task.fromModel !== undefined) {
    checkTie(task.fromModel, bad);
    delete task.fromModel;
  }
  if (task.along !== undefined && task.along !== "x" && task.along !== "y") throw bad('task.along must be "x" or "y".');
  if (task.everything !== undefined && typeof task.everything !== "boolean") throw bad("task.everything must be true or false.");

  // A new step takes the one ball of the list, as the page does.
  if (!was && task.toolId === undefined && onlyBall(state.tools) !== null) task.toolId = onlyBall(state.tools);
  const id: unknown = task.toolId !== undefined ? task.toolId : was?.task.type === "finish" ? was.task.toolId : null;
  let tool: Tool | undefined;
  if (task.toolId !== undefined && task.toolId !== null) {
    if (typeof task.toolId !== "string") throw bad("task.toolId must be a tool's id, or null.");
    tool = resolveTool(task.toolId, state.tools, state.project);
    if (!tool) throw refuse("not_found", `There is no tool "${task.toolId}". tools_list gives the tools and their ids.`);
    if (tool.kind !== "ball_end") throw bad(`task.toolId: "${tool.name}" is ${NOT_A_BALL[tool.kind] ?? TOOL_KIND_LABELS[tool.kind].toLowerCase()}: finishing to the model takes a ball end mill.`);
  } else if (typeof id === "string") tool = resolveTool(id, state.tools, state.project);
  const ball = ballOf(tool);

  if (task.stepover !== undefined) {
    if (task.ridge !== undefined) throw bad("task.stepover and task.ridge both say how finely it finishes: give one of them.");
    if (!ball) throw bad("task.stepover needs the step's ball end mill to work out the ridge: name it as task.toolId, or give task.ridge.");
    const least = stepoverLeast(ball);
    const typed = task.stepover;
    if (typeof typed !== "number" || !(typed >= least && typed <= ball.diameter)) throw bad(`task.stepover must be a number from ${fmt(least)} to ${fmt(ball.diameter)} mm for "${ball.name}".`);
    const ridge = ridgeKept(await core.call("scallopHeight", ball, typed));
    if (ridge === null) throw bad(`task.stepover: no ridge follows from ${fmt(typed)} mm with "${ball.name}".`);
    // The core answered a moment later: the ridge of another ball, or one written over a newer ridge, is not to be kept.
    if (!stillAsked(now(), was, typeof id === "string" ? id : null, ball)) throw bad("task.stepover: the step's ball end mill or ridge was changed while the ridge was being worked out. Nothing was written: call again.");
    delete task.stepover;
    task.ridge = ridge;
  } else if (task.ridge !== undefined) {
    const most = ball ? ridgeMost(ball) : Infinity;
    if (typeof task.ridge !== "number" || !(task.ridge >= RIDGE_LEAST && task.ridge <= most))
      throw bad(ball ? `task.ridge must be a number from ${RIDGE_LEAST} to ${fmt(most)} mm for "${ball.name}".` : `task.ridge must be a number, ${RIDGE_LEAST} mm or more.`);
  }

  // A stepover typed into the cutting row would say another than the ridge does: the core refuses it when the step is built.
  if (tool && input.cutOverrides?.[tool.id]?.stepover !== undefined && input.cutOverrides[tool.id].stepover !== null)
    throw bad(`cutOverrides.${tool.id}.stepover: A stepover is typed for "${tool.name}" in this step, and finishing works its own out from the ridge: take it out, and set the ridge.`);

  checkShapes(input.shapeIds, state.project, bad);
  return { ...input, task };
}

/** Whether the ball a stepover was worked out for, and the ridge of the step it is for, are still what they were. */
function stillAsked(state: AppState, was: Step | undefined, toolId: string | null, ball: Tool): boolean {
  if (JSON.stringify(ballOf(resolveTool(toolId, state.tools, state.project))) !== JSON.stringify(ball)) return false;
  const step = was && stepWithId(state, was.id);
  if (!step || was?.task.type !== "finish" || step.task.type !== "finish") return true;
  // A ball the call names is the one asked about whatever the step holds; else the step's own has to be the same still.
  return step.task.ridge === was.task.ridge && (toolId !== was.task.toolId || step.task.toolId === toolId);
}

/** `task.fromModel` may only say what a finishing step is already: tied, and down to the part with nothing of its own. */
function checkTie(tie: unknown, bad: (text: string) => CommandError): void {
  const always = "a finishing step is always tied to the model and goes down to the part.";
  if (typeof tie !== "object" || tie === null || Array.isArray(tie)) throw bad(`task.fromModel: ${always} Leave it out.`);
  for (const [key, value] of Object.entries(tie as Json)) {
    if (key !== "toModel") {
      const why = ["starts", "depths", "levelCuts", "leave"].includes(key) ? OF_ITS_OWN : `${always} It takes none of this: leave it out.`;
      throw bad(`task.fromModel.${key}: ${why}`);
    }
    if (typeof value !== "object" || value === null) throw bad(`task.fromModel.toModel: ${always} Leave it out.`);
    const own = Object.entries(value as Json).find(([name, n]) => !((name === "allowance" || name === "start") && n === 0) && n !== null);
    if (own) throw bad(`task.fromModel.toModel.${own[0]}: ${OF_ITS_OWN}`);
  }
}

/** A drawn shape, or a part's shape that is neither its outline nor a sloped face, in the core's words. Lost and missing ones are the command's to say. */
function checkShapes(ids: unknown, project: Project, bad: (text: string) => CommandError): void {
  if (!Array.isArray(ids)) return;
  for (const id of ids) {
    const region = project.design?.regions.find((r) => r.id === id);
    if (!region) continue;
    if (!region.feature) throw bad(`shapeIds: ${FINISH_PARTS_ONLY}`);
    if (!region.feature.lost && !stepCutsShape("finish", region.feature))
      throw bad(`shapeIds: Shape ${id} is neither a part's outline nor a sloped or curved face of a part: finishing to the model goes over those alone.`);
  }
}

/** What is said of a finishing step beside its settings: its ridge, the stepover the core says follows from it, and that its time is an estimate. */
async function factsOf(step: Step, state: AppState): Promise<Json> {
  if (step.task.type !== "finish") return {};
  const { toolId, ridge } = step.task;
  const ball = ballOf(resolveTool(toolId, state.tools, state.project));
  const stepover = ball ? await core.call("stepoverForScallop", ball, ridge).catch(() => null) : null;
  return { ridge, ...(typeof stepover === "number" ? { stepover: Math.round(stepover * 1000) / 1000 } : {}), timeIsEstimate: true };
}

const stepWithId = (state: AppState, id: unknown): Step | undefined => state.project.steps.find((s) => s.id === id);

/** A step of an answer with what is said of it, where it is a finishing step. `id` is its id there. */
const told = async (said: Json, id: unknown, state: AppState): Promise<Json> => {
  const step = stepWithId(state, id);
  return step ? { ...said, ...(await factsOf(step, state)) } : said;
};

/** Whether the time of a file that holds these steps is to be said to be an estimate. */
const estimated = (state: AppState, has: (step: Step) => boolean): { timeIsEstimate?: true } =>
  timeIsEstimate(state.project.steps.filter(has).map((s) => s.task.type)) ? { timeIsEstimate: true } : {};

/** step_settings' entry for a finishing step: its own notes, the stepover among them. */
const settingsSaid = () => ({
  type: "finish",
  what: STEP_LABELS.finish,
  defaults: defaultInlay("finish"),
  optional: [],
  settings: SETTINGS,
  setupUsed: "safeHeight and plungeClearance.",
});

/** The commands, each that says something of a finishing step made to say it. `refuse` makes the command's refusal. */
export function withFinishing(commands: Command[], refuse: Refusal): Command[] {
  const around: Record<string, (command: Command) => Partial<Command>> = {
    step_settings: (command) => ({
      run: async (input, host) => {
        const out = (await command.run(input, host)) as Json;
        return { ...out, types: out.types.map((t: Json) => (t.type === "finish" ? settingsSaid() : t)) };
      },
    }),
    step_add: (command) => ({
      description: command.description + SAID.add,
      run: async (input, host) => {
        const given = input.type === "finish" && input.forInlay === undefined ? await prepared(input, () => host.state(), undefined, refuse) : input;
        const out = (await command.run(given, host)) as Json;
        return { ...out, step: await told(out.step, out.step.id, host.state()) };
      },
    }),
    step_update: (command) => ({
      description: command.description + SAID.update,
      run: async (input, host) => {
        const was = stepWithId(host.state(), input.id);
        const given = was?.task.type === "finish" ? await prepared(input, () => host.state(), was, refuse) : input;
        const out = (await command.run(given, host)) as Json;
        return { ...out, step: await told(out.step, out.step.id, host.state()) };
      },
    }),
    project_get: (command) => ({
      run: async (input, host) => {
        const out = (await command.run(input, host)) as Json;
        return { ...out, steps: await Promise.all(out.steps.map((s: Json) => told(s, s.id, host.state()))) };
      },
    }),
    step_build: (command) => ({
      description: command.description + SAID.estimate,
      run: async (input, host) => {
        const out = (await command.run(input, host)) as Json;
        const step = stepWithId(host.state(), out.step.id);
        if (step?.task.type !== "finish") return out;
        const parts = Object.fromEntries(Object.entries(out.parts as Json).map(([name, part]) => [name, { ...part, timeIsEstimate: true }]));
        return { ...out, step: await told(out.step, step.id, host.state()), parts };
      },
    }),
    timeline_build: (command) => ({
      description: command.description + SAID.estimate,
      run: async (input, host) => {
        const out = (await command.run(input, host)) as Json;
        const state = host.state();
        const files = state.timeline?.result?.files;
        return {
          ...out,
          steps: await Promise.all(out.steps.map((s: Json) => told(s, s.stepId, state))),
          files: out.files.map((file: Json, at: number) => ({ ...file, ...estimated(state, (s) => files?.[at]?.stepIds.includes(s.id) ?? false) })),
        };
      },
    }),
    gcode_export: (command) => ({
      description: command.description + SAID.estimate,
      run: async (input, host) => {
        const out = (await command.run(input, host)) as Json;
        const state = host.state();
        const each = (list: Json[] | undefined) => list?.map((file) => ({ ...file, ...estimated(state, (s) => file.steps?.includes(s.name) ?? false) }));
        return { ...out, ...(out.made ? { made: each(out.made) } : {}) };
      },
    }),
  };
  return commands.map((command) => (around[command.name] ? { ...command, ...around[command.name](command) } : command));
}
