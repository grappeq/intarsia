// The outlines of the placed models, for the drawing.

import { useEffect, useState, useSyncExternalStore } from "react";
import type { PlacedModel } from "../core/types";
import { outlines } from "./live";
import type { Known } from "./outlines";

/** What is known of each placed model's outline, by the model's number. A model whose outline is first being worked out is not in it. */
export function useOutlines(models: PlacedModel[] | undefined): Map<number, Known> {
  const [, drawAgain] = useState(0);
  const looked = useSyncExternalStore(outlines.hear, outlines.looks);
  useEffect(() => {
    let here = true;
    for (const model of models ?? []) void outlines.ask(model)?.then(() => here && drawAgain((n) => n + 1));
    return () => {
      here = false;
    };
  }, [models, looked]);
  const out = new Map<number, Known>();
  for (const model of models ?? []) {
    const one = outlines.get(model);
    if (one) out.set(model.id, one);
  }
  return out;
}
