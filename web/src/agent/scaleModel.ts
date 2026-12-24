// A part of a 3D model made another size, as an agent asks for it: through the page's own `scalePartIn`, so that it is the same
// scaling as the Scale mode's, one step to undo.

import type { PlacedModel } from "../core/types";
import { scalePartIn } from "../model/live";
import { LEAST_SCALE, MOST_SCALE } from "../model/scaledPart";
import type { Command } from "./commands";
import { object } from "./schema";
import { aboutPoint, ANGLES_SCHEMA } from "./tilted";

const r3 = (n: number) => Math.round(n * 1000) / 1000 + 0;

/** model_scale; `refuse` makes a command's error and `describe` says a placed part. */
export function scaleCommand(refuse: (code: "not_found" | "failed", text: string) => Error, describe: (model: PlacedModel) => object): Command {
  return {
    name: "model_scale",
    title: "Scale a model's part",
    description:
      "Makes the part of a 3D model another size, the same in every direction. scale is how many times the size in its file, whatever it is now: 1 is the file's size, 1.2 is 120 %, from 0.1 to 10. The point about names of the part's box stays where it is, and a part on the stock's bottom stays on it; one that is not is refused a size that would reach the bottom. The side up, turn, tilt and body are kept. Its shapes are worked out anew, which takes a moment, and the call waits for them: a step keeps the part's shapes and cuts them as they now are, and numbers typed in a step, such as a depth, stay as they are, so a step whose tool no longer fits, as a drill in a hole that is wider now, says so when it is built. One undo step; the size it has already changes nothing. Answers how it went (scaled; same), the part as it lies, with scale where it is not 1, the ids of its shapes changed (inSteps: those of them a step holds whose cut is not as it was), the same, new, lost in steps and gone, what the app says of it (said), found: what the core found of it that is no shape, and unreached: the area of its faces that nothing reaches from above, mm².",
    inputSchema: object(
      {
        id: { type: "integer", description: "The part's model id, from project_get." },
        scale: { type: "number", minimum: LEAST_SCALE, maximum: MOST_SCALE, description: "Times the size in its file: 1 is that size." },
        about: { ...ANGLES_SCHEMA.about, description: "The point of the part's box that stays where it is, each the middle unless named." },
      },
      ["id", "scale"],
    ),
    run: async (input, host) => {
      const model = host.state().project.design?.models?.find((one) => one.id === input.id);
      if (!model) throw refuse("not_found", `There is no model ${input.id}. project_get lists the models.`);
      const got = await scalePartIn(host, model.id, input.scale, aboutPoint(model, input.about));
      if (got.how === "failed") throw refuse("failed", `Nothing was changed: ${got.why}`);
      if (got.how === "dropped") throw refuse("failed", "Nothing was changed: the part was changed or taken away while it was scaled.");
      if (got.how === "same") return { how: got.how, model: describe(got.placed), said: `${got.placed.name} is that size already: nothing changed.` };
      return {
        how: got.how,
        model: describe(got.placed),
        shapes: got.what,
        said: got.text,
        ...(got.notes.length > 0 ? { found: got.notes } : {}),
        ...(got.unreached !== undefined ? { unreached: r3(got.unreached) } : {}),
      };
    },
  };
}
