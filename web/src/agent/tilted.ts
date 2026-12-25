// A part turned by any angle, as an agent is told of it and asks for it: its angles where it is tilted, and model_place's
// `angles`, turned through the page's own `turnPartIn`, so that it is the same turn as the toolbar's, one step to undo.

import type { PlacedModel } from "../core/types";
import { turnPartIn } from "../model/live";
import { scaleOf } from "../model/scaledPart";
import { exactAnglesOfPlacing, type Angles } from "../model/turnAngles";
import type { About } from "../model/turnPart";
import { modelBox } from "../state/arrange";
import type { Host } from "./host";
import type { Schema } from "./schema";

const r3 = (n: number) => Math.round(n * 1000) / 1000 + 0;

const AXES = ["x", "y", "z"] as const;
const WHERE = { x: ["left", "middle", "right"], y: ["bottom", "middle", "top"], z: ["bottom", "middle", "top"] } as const;

/** What model_place's description says of turning by angles. */
export const ANGLES_SAID =
  " angles turns the part by any angle instead: { x, y, z }, degrees from the axes of its file to the stock's, about the stock's X, then Y, then Z, right-handed; one left out is kept. The answer says the turn the simplest way, with the angles nearest 0. It turns about the middle of the part, or the point about names, and a part on the stock's bottom stays on it. Given without sideUp, turn, x, y, lift and body. A tilted part is told with angles and no sideUp; its flat faces that are tilted are not found as floors or holes.";

const angle: Schema = { type: "number", minimum: -360, maximum: 360 };
const word = (words: readonly string[]): Schema => ({ type: "string", enum: [...words] });

export const ANGLES_SCHEMA: Record<string, Schema> = {
  angles: { type: "object", properties: { x: angle, y: angle, z: angle }, description: "Degrees about the stock's X, then Y, then Z; one left out is kept." },
  about: {
    type: "object",
    properties: { x: word(WHERE.x), y: word(WHERE.y), z: word(WHERE.z) },
    description: "With angles: the point of the part's box it turns about, each the middle unless named.",
  },
};

/** The angles of a part, the simplest way of saying how it stands: as the angle fields say it, not as the placing keeps it. */
function anglesSaid(model: PlacedModel) {
  const [x, y, z] = exactAnglesOfPlacing(model);
  return { x: r3(x), y: r3(y), z: r3(z) };
}

/** How a part stands: its angles where it is tilted, else the side up and the turn about the upright; and its scale where it is not 1. */
export function standingSaid(model: PlacedModel) {
  const scale = scaleOf(model) === 1 ? {} : { scale: scaleOf(model) };
  return model.tilt ? { angles: anglesSaid(model), ...scale } : { sideUp: model.up, turn: model.turn ?? 0, ...scale };
}

/** Why `angles` or `about` cannot be taken with the rest of model_place's input; null when they can. */
export function anglesRefused(input: Record<string, unknown>): string | null {
  if (input.angles === undefined) return input.about === undefined ? null : "about is the point that angles turns the part about: give angles with it.";
  const also = ["sideUp", "turn", "x", "y", "lift", "body"].filter((key) => input[key] !== undefined);
  return also.length === 0 ? null : `angles cannot be given with ${also.join(", ")}: give ${also.length === 1 ? "it" : "them"} in a call of its own.`;
}

/** The point `about` names of the box of the part as it lies, mm from the stock's lower left corner and above its bottom. */
export function aboutPoint(model: PlacedModel, about: Partial<Record<(typeof AXES)[number], string>> = {}): About {
  const fraction = (axis: (typeof AXES)[number]) => {
    const i = (WHERE[axis] as readonly string[]).indexOf(about[axis] ?? "middle");
    return i / 2;
  };
  const [x0, y0, x1, y1] = modelBox(model);
  return [x0 + fraction("x") * (x1 - x0), y0 + fraction("y") * (y1 - y0), (model.lift ?? 0) + fraction("z") * model.size[2]];
}

/**
 * Turns the part to the angles given, those left out kept as they are, not rounded. Answers with the shapes that steps use and the
 * part no longer has, and the angles it has now; or why nothing was changed.
 */
export async function turnByAngles(
  app: Host,
  model: PlacedModel,
  given: Partial<Record<(typeof AXES)[number], number>>,
  about: Partial<Record<(typeof AXES)[number], string>> | undefined,
): Promise<{ failed: string } | { lost: number[]; angles: { x: number; y: number; z: number } }> {
  let angles: Angles;
  try {
    // Worked out of the placing, so rid of what the sum leaves, far under what turns a part.
    const now = exactAnglesOfPlacing(model).map((v) => Math.round(v * 1e9) / 1e9);
    angles = [given.x ?? now[0], given.y ?? now[1], given.z ?? now[2]];
    const turned = await turnPartIn(app, model.id, angles, aboutPoint(model, about));
    if (turned.how === "failed") return { failed: `Nothing was changed: the part could not be turned. ${turned.why}` };
    if (turned.how === "dropped") return { failed: "Nothing was changed: the part was changed or taken away while it was turned." };
    return { lost: turned.lost, angles: anglesSaid(turned.model) };
  } catch (error) {
    return { failed: `Nothing was changed: ${error instanceof Error ? error.message : String(error)}` };
  }
}
