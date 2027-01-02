// A cuboid or a cylinder of typed size, added or made another size as an agent asks for it: through the page's own `loadMade` and
// `resizeMade`, so that it is the same part as one added on the page, one step to undo.

import type { PlacedModel } from "../core/types";
import { isCancelled } from "../core/calls";
import type { At } from "../model/addMade";
import { bringingTo, replacingTo } from "../model/live";
import { LEAST_MADE, MADE_SIZES, madeFault, madeShape, MOST_MADE, type MadeShape, type MadeSize } from "../model/madeShape";
import { MOST_AWAY } from "../model/place";
import { resizeMade, type Fractions } from "../model/resizeMade";
import { writing, writingKey } from "../model/writing";
import { loadMade } from "../state/loadMade";
import type { Command } from "./commands";
import { foundOf } from "./partSaid";
import { scaleCommand } from "./scaleModel";
import { object, type Schema } from "./schema";
import { ANGLES_SCHEMA } from "./tilted";

const r3 = (n: number) => Math.round(n * 1000) / 1000 + 0;

const size = (what: string): Schema => ({ type: "number", minimum: LEAST_MADE, maximum: MOST_MADE, description: `${what}, mm.` });
const SIZES: Record<MadeSize, Schema> = {
  width: size("A cuboid's size along X"),
  height: size("A cuboid's size along Y"),
  diameter: size("A cylinder's diameter"),
  tall: size("How high it stands, along Z"),
};

const WORDS = { x: ["left", "middle", "right"], y: ["bottom", "middle", "top"], z: ["bottom", "middle", "top"] } as const;

/** The sizes named in `input`. */
const sizesOf = (input: Record<string, unknown>): Partial<Record<MadeSize, number>> =>
  Object.fromEntries(Object.keys(SIZES).flatMap((name) => (input[name] === undefined ? [] : [[name, input[name] as number]])));

/** The commands of a part's size: model_scale, model_make and model_resize; `refuse` makes a command's error and `describe` says a placed part. */
export function sizeCommands(refuse: (code: "invalid_input" | "not_found" | "failed", text: string) => Error, describe: (model: PlacedModel) => object): Command[] {
  const words = (error: unknown) => (error instanceof Error ? error.message : String(error));
  return [
    scaleCommand(refuse, describe),
    {
      name: "model_make",
      title: "Add a cuboid or a cylinder",
      description:
        "Adds a 3D part of typed size, a cuboid or a cylinder, which is then a part like one from a STEP file: it has its shapes, every step works on them, and model_place moves it. kind cuboid takes width (along X), height (along Y) and tall; kind cylinder takes diameter and tall; all mm. It stands as typed, on the stock's bottom, and on the 4th axis a cylinder lies along the bar with its middle on the bar's axis, as a lathe step needs it; a y that has it beside the axis lays it on the bottom. x and y are the lower left corner of the box round it, mm from the stock's lower left corner; one left out is where there is free room, 6 mm from the other parts and drawn shapes and 5 mm inside the stock, else the middle of the stock; said tells where it lies over what is there. A project without a stock gets one from the part, with 5 mm round it. model_resize changes its sizes later. One undo step. Answers as model_import does.",
      inputSchema: object(
        {
          kind: { type: "string", enum: ["cuboid", "cylinder"] },
          ...SIZES,
          x: { type: "number", minimum: -MOST_AWAY, maximum: MOST_AWAY },
          y: { type: "number", minimum: -MOST_AWAY, maximum: MOST_AWAY },
        },
        ["kind"],
      ),
      run: async (input, host) => {
        const kind = input.kind as MadeShape["kind"];
        const given = sizesOf(input);
        const own: readonly string[] = MADE_SIZES[kind];
        const other = Object.keys(given).filter((name) => !own.includes(name));
        if (other.length > 0) throw refuse("invalid_input", `A ${kind} has no ${other.join(" or ")}: its sizes are ${own.join(", ")}.`);
        const shape = madeShape(kind, given);
        const fault = madeFault(shape);
        if (fault) throw refuse("invalid_input", fault);
        const at: At = { x: input.x as number | undefined, y: input.y as number | undefined };
        let brought;
        try {
          brought = await loadMade(shape, bringingTo(host), "agent", at);
        } catch (e) {
          if (isCancelled(e)) throw refuse("failed", "The user cancelled this on the page before it was done. Nothing was made. Ask them before trying again.");
          throw refuse("failed", words(e));
        }
        return {
          how: brought.how,
          ...(brought.how === "placed" ? { model: describe(brought.placed) } : {}),
          said: brought.text,
          ...(brought.how === "placed" ? foundOf(brought.placed, host.state().project, host.state().timeline) : {}),
        };
      },
    },
    {
      name: "model_resize",
      title: "Resize a cuboid or a cylinder",
      description:
        "Changes the sizes of a part made by model_make (or Add on the page), any of them, mm, the others kept: width, height and tall of a cuboid, diameter and tall of a cylinder. They are the shape's own, also where the part is turned or lies on another side, and the part's scale is 1 again. The point about names of the part's box stays where it is, and a part on the stock's bottom stays on it; one that is not is refused a size that would reach the bottom. A part whose middle is on the axis of a bar on the 4th axis stays on that axis: about then counts along the bar alone. A cuboid as high as the bar counts as on the bottom, not on the axis. Name, side up, turn and tilt are kept. A step keeps the part's shapes and cuts them as they now are, and numbers typed in a step, such as a depth, stay as they are, so a step whose tool no longer fits says so when it is built. One undo step; the sizes it has already change nothing. Only for such a part: another is refused. Answers as model_replace does.",
      inputSchema: object(
        {
          id: { type: "integer", description: "The part's model id, from project_get." },
          ...SIZES,
          about: { ...ANGLES_SCHEMA.about, description: "The point of the part's box that stays where it is, each the middle unless named." },
        },
        ["id"],
      ),
      run: async (input, host) => {
        const id = input.id as number;
        if (!host.state().project.design?.models?.some((model) => model.id === id)) throw refuse("not_found", `There is no model ${id}. project_get lists the models.`);
        const given = sizesOf(input);
        if (Object.keys(given).length === 0) throw refuse("invalid_input", "Give a size to change: width, height, tall or diameter.");
        const about = (input.about ?? {}) as Partial<Record<keyof typeof WORDS, string>>;
        const at = (["x", "y", "z"] as const).map((axis) => (WORDS[axis] as readonly string[]).indexOf(about[axis] ?? "middle") / 2) as Fractions;
        let got;
        try {
          got = await writing.during(writingKey(host.state().project.id, id), () => resizeMade(replacingTo(host), id, given, at));
        } catch (e) {
          throw refuse("failed", `Nothing was changed: ${words(e)}`);
        }
        if (got.how !== "replaced") return { how: got.how, said: got.text };
        return {
          how: got.how,
          model: describe(got.placed),
          shapes: got.what,
          said: got.text,
          ...(got.notes.length > 0 ? { found: got.notes } : {}),
          ...(got.unreached !== undefined ? { unreached: r3(got.unreached) } : {}),
        };
      },
    },
  ];
}
