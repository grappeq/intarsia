// What is worked out from the placed models, for the drawing and the 3D look.

import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import type { PlacedModel } from "../core/types";
import { meshes, outlines, partOf } from "./live";
import type { ReadPart } from "./reader";
import { partName, type PartName } from "./scaledPart";
import { keptShown, shownOf, type Shown } from "./shown";
import type { Known, createOutlines } from "./outlines";
import type { Outline } from "./outline";

/** What is known of each placed model, by the model's number. A model for which it is first being worked out is not in it. */
function useKnown<T>(kept: ReturnType<typeof createOutlines<T>>, models: PlacedModel[] | undefined): Map<number, Known<T>> {
  const [, drawAgain] = useState(0);
  const looked = useSyncExternalStore(kept.hear, kept.looks);
  useEffect(() => {
    let here = true;
    for (const model of models ?? []) void kept.ask(model)?.then(() => here && drawAgain((n) => n + 1));
    return () => {
      here = false;
    };
  }, [kept, models, looked]);
  const out = new Map<number, Known<T>>();
  for (const model of models ?? []) {
    const one = kept.get(model);
    if (one) out.set(model.id, one);
  }
  return out;
}

/** The outline from above of each placed model, for the part at the stock's corner. */
export const useOutlines = (models: PlacedModel[] | undefined): Map<number, Known<Outline[]>> => useKnown(outlines, models);

/** The triangles of each placed model as it stands, for the part at the stock's corner on its bottom. */
export const useMeshes = (models: PlacedModel[] | undefined): Map<number, Known<Float32Array>> => useKnown(meshes, models);

/** What the reader made of each placed model, of its size, by the part's name (`partName`). One that is not read yet, or cannot be, is not in it. */
export function useParts(models: PlacedModel[] | undefined): Map<PartName, ReadPart> {
  const [parts, setParts] = useState<Map<PartName, ReadPart>>(new Map());
  const wanted = [...new Set((models ?? []).map(partName))].sort().join(",");
  // A model whose file was missing and has been brought is asked for again, as its outline is.
  const looked = useSyncExternalStore(outlines.hear, outlines.looks);
  useEffect(() => {
    let here = true;
    const asked = new Map((models ?? []).map((model) => [partName(model), model] as const));
    for (const [name, model] of asked) {
      partOf(model).then(
        (part) => here && setParts((before) => (before.get(name) === part ? before : new Map(before).set(name, part))),
        // Why it cannot be had is said beside the part, from its outline.
        () => undefined,
      );
    }
    return () => {
      here = false;
    };
  }, [wanted, looked]);
  return parts;
}

/**
 * The parts of the placed models as a 3D view shows them. `parts` is the same list for as long as nothing of it changes, so that a
 * view is not made anew for nothing; and while a part that was turned or stood anew is being worked out, what was shown stays, so
 * that a part does not blink out and in. `shown` and `reading` are how many can be shown now and how many are being worked out.
 * With `wanted` false nothing is asked for and nothing shown: a part's triangles are megabytes, worked out for each side and turn,
 * and are for a 3D view alone.
 */
export function useShownParts(models: PlacedModel[] | undefined, wanted = true): { parts: Shown[]; key: string; shown: number; reading: number } {
  const asked = wanted ? models : undefined;
  const meshes = useMeshes(asked);
  const { parts: now, reading } = shownOf(asked ?? [], (id) => meshes.get(id));
  const kept = useRef<{ parts: Shown[]; key: string }>({ parts: [], key: "" });
  kept.current = keptShown(kept.current, now, reading);
  return { ...kept.current, shown: now.length, reading };
}
