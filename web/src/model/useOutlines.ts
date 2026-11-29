// What is worked out from the placed models, for the drawing and the 3D look.

import { useEffect, useState, useSyncExternalStore } from "react";
import type { PlacedModel } from "../core/types";
import { meshes, outlines } from "./live";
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
