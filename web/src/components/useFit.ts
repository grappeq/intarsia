// "Fit stock to shapes" as a button runs it, and the line it is refused or answered with: said until the project's stock changes again.

import { useState } from "react";
import type { Project } from "../core/types";
import { fitStock } from "../state/axisFit";
import { useApp, useDispatch } from "../state/store";

export interface FitSaid {
  line: string;
  refused: boolean;
}

export function useFit(): [FitSaid | null, (margin: number) => void] {
  const { project } = useApp();
  const dispatch = useDispatch();
  const [said, setSaid] = useState<(FitSaid & { of: string }) | null>(null);
  const stockOf = (p: Project) => JSON.stringify([p.design?.width, p.design?.height, p.base.bar, p.base.held, p.base.thickness, p.base.inChuck]);
  const run = (margin: number) => {
    const made = fitStock(project, margin);
    if ("refused" in made) {
      setSaid({ line: made.refused, refused: true, of: stockOf(project) });
      return;
    }
    setSaid(made.said === null ? null : { line: made.said, refused: false, of: stockOf(made.project) });
    dispatch({
      type: "editDrawing",
      update: (p) => {
        const again = fitStock(p, margin);
        return "project" in again ? again.project : p;
      },
    });
  };
  return [said !== null && said.of === stockOf(project) ? said : null, run];
}
