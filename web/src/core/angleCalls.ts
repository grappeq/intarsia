// The worker's calls for a bar on the 4th axis seen at any angle: the stock at a point of the list, the angle that brings a face up,
// the page of an angle and a part's shapes seen from it. Apart from the worker so that they can be tried against the core.

import type * as Wasm from "../wasm/inlay_wasm";
import { FACES_SET_ASIDE, type Handed } from "../model/faces";
import type { PartName } from "../model/scaledPart";
import type { CoreApi, GivenPart } from "./protocol";
import type { FoundShape } from "./types";

type AngleWasm = Pick<typeof Wasm, "seenAtAngle" | "angleBringingUp" | "anglePage" | "modelFeaturesOfAngle">;

/**
 * `heldText`: the project text of the stock timeline last made, null with none. `asked`: the triangles and faces a question about a
 * part is about, those held or given.
 */
export function createAngleCalls(
  wasm: AngleWasm,
  heldText: () => string | null,
  asked: (name: PartName, range: [number, number] | null, part?: GivenPart) => Handed,
): Pick<CoreApi, "seenAtAngle" | "angleBringingUp" | "anglePage" | "modelFeaturesOfAngle"> {
  return {
    seenAtAngle: (project, at, angle) => {
      // As `seenFrom`: only of the timeline last made, for this very project, so that the list is not cut again for a look.
      const text = JSON.stringify(project);
      if (heldText() !== text) return null;
      const seen = wasm.seenAtAngle(text, at, angle);
      if (!seen) return null;
      try {
        return { seen: JSON.parse(seen.info), heights: seen.heights };
      } finally {
        seen.free();
      }
    },
    angleBringingUp: (angle, direction) => JSON.parse(wasm.angleBringingUp(angle, JSON.stringify(direction))),
    anglePage: (project, angle) => JSON.parse(wasm.anglePage(JSON.stringify(project), angle)),
    modelFeaturesOfAngle: (name, placed, range, project, angle, part) => {
      const handed = asked(name, range, part);
      const { triangles, faces } = handed.part;
      const found: { shapes: FoundShape[]; notes: string[]; unreached?: number } = JSON.parse(wasm.modelFeaturesOfAngle(triangles, JSON.stringify(placed), faces ? JSON.stringify(faces) : null, JSON.stringify(project), angle));
      return handed.setAside ? { ...found, notes: [FACES_SET_ASIDE, ...found.notes] } : found;
    },
  };
}
