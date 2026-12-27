// "Fit stock to shapes" as a button runs it, and the line it is refused or answered with: said until the project's stock changes again.

import { useState } from "react";
import type { Project } from "../core/types";
import { fitStock } from "../state/axisFit";
import { useApp, useDispatch } from "../state/store";

export interface FitSaid {
  line: string;
  refused: boolean;
}

/** What a fit's line was said of: the line stands while this is the same. The far end's three can refuse a fit too. */
export const fitStockOf = (p: Project): string =>
  JSON.stringify([p.design?.width, p.design?.height, p.base.bar, p.base.held, p.base.thickness, p.base.lengthNotSaid, p.base.farEnd, p.machine.axis?.farEnd, p.machine.axis?.clearance, p.machine.holderDiameter, p.tools.map((t) => t.diameter)]);

export function useFit(): [FitSaid | null, (margin: number) => void] {
  const { project } = useApp();
  const dispatch = useDispatch();
  const [said, setSaid] = useState<(FitSaid & { of: string }) | null>(null);
  const run = (margin: number) => {
    const made = fitStock(project, margin);
    if ("refused" in made) {
      setSaid({ line: made.refused, refused: true, of: fitStockOf(project) });
      return;
    }
    setSaid(made.said === null ? null : { line: made.said, refused: false, of: fitStockOf(made.project) });
    dispatch({
      type: "editDrawing",
      saysLength: true,
      update: (p) => {
        const again = fitStock(p, margin);
        return "project" in again ? again.project : p;
      },
    });
  };
  return [said !== null && said.of === fitStockOf(project) ? said : null, run];
}
