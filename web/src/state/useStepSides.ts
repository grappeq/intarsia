// Which side of the material each step of the open project is cut from, as the core says it, kept up with the steps.

import { useEffect, useState } from "react";
import { core } from "../core/client";
import type { Project, StepSide } from "../core/types";
import { useApp } from "./store";
import { sidesKey } from "./turn";

const NONE: StepSide[] = [];

/**
 * The sides of the open project's steps, in the order of the list. Empty for a list with no turn, where every step is on side 1
 * and the core is not asked. Asked anew only when the steps' order, a turn or a suppression changes, and the answer before it stays
 * until the new one comes, so that headings do not blink as a step is dragged. The same array while nothing changes.
 */
export function useStepSides(): StepSide[] {
  const { project } = useApp();
  const key = sidesKey(project.steps);
  const [said, setSaid] = useState<{ key: string; sides: StepSide[] }>({ key: "", sides: NONE });
  useEffect(() => {
    if (key === "") return;
    let here = true;
    // Without the drawing, which the sides do not read and a large project has much of.
    const asked: Project = { ...project, design: null };
    core.call("stepSides", asked).then(
      (sides) => here && setSaid({ key, sides }),
      () => here && setSaid({ key: "", sides: NONE }),
    );
    return () => {
      here = false;
    };
    // The project as a whole changes with every edit; only what the sides read is watched.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  return key === "" ? NONE : said.sides;
}
