// How deep a tool reaches along a bar on the 4th axis, as an agent asks for it: the core's answer (`reachOnBar`), which asks the check a
// step's file is refused by. No window here.

import { core } from "../core/client";
import { reachAsk } from "../state/reachBit";
import { resolveTool, stepToolIds } from "../state/model";
import { coreWords, isOnAxis } from "./axis";
import type { Command } from "./commands";
import { object } from "./schema";

/** bar_reach; `refuse` makes a command's error. */
export function barReachCommand(refuse: (code: "not_found" | "failed", text: string) => Error): Command {
  return {
    name: "bar_reach",
    title: "How deep a tool reaches along the bar",
    description:
      "For a bar on the 4th axis (stock_set held: \"axis\"): how deep a tool reaches at each place along it, before a step is made. It asks the check a step's file is refused by. X is along the bar from the first chuck's jaws' tips, of the tool's middle; depths are below the top of the bar as it lies; all mm. `angle` is what the bar is turned to, degrees from how it first lay, or `stepId` takes the angle, the safe height and, where toolId is not given, the first tool of a step. `stickOut` is how far the bit sticks out of the collet; not given, as far as a file on this bar lets it at the most (its length less the grip), which is what a step is refused by. Answers refused (the core's lines where no step is cut on the bar at all, and where the bit cannot stick out so far, in which case stickOut and the stretches are those of the nearest it can; null otherwise), axisDepth (how deep the axis lies: no reach goes past it), stickOut, least and most (what a file lets the bit stick out; null where unbounded), toTheAxis (how far it must stick out to reach the axis everywhere a tool may go; more than most where it cannot), cuttingLength (how deep the tool's cutting edges let it cut from the top of the bar; null where it is not typed, and then not known) and stretches from the first chuck's jaws' tips to what holds the far end, or to the bar's free end: from, to, deepest (how far the collet and the housing let the tip go: 0 where the bit reaches none of the bar, null where no tool goes), cuts (how deep the tool cuts there: deepest, or cuttingLength where that is less), boundBy (what cuts ends at: axis, collet, housing, cuttingLength or shank), toTheAxis there, and why, the line where no tool goes. The collet and the housing are counted over the bar as no step has cut it yet, and over the jaws step by step. Tell the user cuts, not deepest, as how deep a tool cuts, and where cuttingLength is null that how long its edges are is not known: a step that cuts deeper than they are long is refused. With `spots`, each a cut from X `from` to `to` (of the tool's middle, not the shape's edge) and `depth` deep, and `across` the bar from where to where the tool's middle goes, mm from the front of the page it is cut on, answers for each stickOut, how far the bit must stick out for it (null where no tool goes), and refused, the lines a step that cuts there is refused in for how deep it goes and for what it comes too near, with the bit as long as it is, whatever stickOut was given; empty where it is not. With `through` the cut goes right through the bar there, `depth` still that of the tool's tip past the far side: a drill is then not refused for going deeper than the bar, and a ball end mill and a V-bit, which do not cut through, are. With `stepId` of a drilling, answers holes, one for each of its shapes: shape, from, across (one number, as in spots), depth of the tool's tip with a drill's point, through, and stickOut, refused and uncutBar as of a spot, at the step's own angle whatever `angle` was given; and holesRefused, the lines where the holes cannot be said, holes being then empty. A hole's refused holds the drilling's own lines too (its depth, its tool). A hole and a spot are asked as if cut from the top of the bar, so a hole that starts below it may be refused for its cutting edges where its step is cut. Not whether the tool fits a shape, nor its rows. Without `across` the cut is over the bar's middle and the material beside it is taken as high as the bar is anywhere, which asks the most: off the middle of a round bar, and at a slant, a step may be built that is refused so, so give it there. So may one with a tool wider than the collet, where the step goes down a ramp. uncutBar true: the lines are of the collet, the housing or the shank against the bar's own material, and are so where no step before has cut it there. Tell the user how far to stick a bit out from these numbers, never from your own.",
    inputSchema: object({
      toolId: { type: "string", description: "The tool's id, from tools_list." },
      stepId: { type: "string", description: "A step that cuts: its angle, its safe height and its first tool. A drilling is answered its holes too." },
      stickOut: { type: "number", exclusiveMinimum: 0, description: "How far the bit sticks out of the collet, mm." },
      angle: { type: "number", description: "What the bar is turned to, degrees. Not given: the step's, or 0." },
      spots: {
        type: "array",
        maxItems: 200,
        items: object({ from: { type: "number" }, to: { type: "number" }, across: { type: "array", items: { type: "number" }, minItems: 2, maxItems: 2, description: "From where to where the tool's middle goes across the bar, mm from the front of the page it is cut on. Not given: the middle, as if beside the bar's highest line." }, depth: { type: "number", minimum: 0 }, through: { type: "boolean", description: "The cut goes right through the bar there." } }, ["from", "depth"]),
      },
    }),
    readOnly: true,
    run: async (input, host) => {
      const project = host.state().project;
      if (!isOnAxis(project)) throw refuse("failed", "The stock is held on the bed: there is no bar on the 4th axis to ask of.");
      const at = input.stepId === undefined ? -1 : project.steps.findIndex((step) => step.id === input.stepId);
      if (input.stepId !== undefined && at < 0) throw refuse("not_found", `There is no step "${input.stepId}". project_get lists the steps.`);
      const step = project.steps[at];
      const toolId = input.toolId ?? (step && stepToolIds(step)[0]);
      if (!toolId) throw refuse("failed", "Say which tool: toolId, or stepId of a step that has its tools.");
      const tool = resolveTool(toolId, host.state().tools, project);
      if (!tool) throw refuse("not_found", `There is no tool "${toolId}". tools_list lists them.`);
      const holesOf = step?.task.type === "drill" ? step.id : undefined;
      const ask = reachAsk(project, tool, at, { angle: input.angle, stickOut: input.stickOut, spots: input.spots, holesOf });
      try {
        const got = await core.call("reachOnBar", project, ask);
        if (!got) throw new Error("There is no drawing to say how long the bar is.");
        const { spots, ...reach } = got;
        return { toolId, angle: ask.angle, ...reach, ...(input.spots ? { spots } : {}) };
      } catch (e) {
        throw refuse("failed", coreWords(e instanceof Error ? e.message : String(e)));
      }
    },
  };
}
