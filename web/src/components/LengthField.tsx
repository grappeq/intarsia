// The one length of a bar on the 4th axis, the material between the jaws: the same field, name and number beside the stock's settings
// and beside the drawing while it is edited. Both write it as a change of the drawing, so that it can be undone there.

import { useState, type ReactElement } from "react";
import type { Project } from "../core/types";
import { barLength, setBarLength } from "../state/axis";
import { barStale } from "../state/barStale";
import { inTwoChucks, lengthLabel } from "../state/barWords";
import { useApp, useDispatch } from "../state/store";
import { NumberField } from "./NumberField";
import { NOT_TAKEN } from "./numberEntry";

/** The field, and the line a length was refused with: said until the project changes. */
export function useLengthField(): { field: ReactElement; refused: string | null } {
  const { project } = useApp();
  const dispatch = useDispatch();
  const [said, setSaid] = useState<{ line: string; of: Project } | null>(null);
  const long = barLength(project);
  const take = (value: number | undefined) => {
    const made = setBarLength(project, value);
    setSaid("refused" in made ? { line: made.refused, of: project } : null);
    if ("refused" in made) return NOT_TAKEN;
    dispatch({
      type: "editDrawing",
      saysLength: true,
      update: (p) => {
        const again = setBarLength(p, value);
        return "project" in again ? again.project : p;
      },
    });
  };
  const field = (
    <NumberField
      key="length"
      deferred
      optional
      label={lengthLabel(project)}
      unit="mm"
      value={project.base.lengthNotSaid || long === null ? undefined : Math.round(long * 100) / 100}
      onChange={take}
      help={inTwoChucks(project) ? "barBetween" : undefined}
      retake={barStale(project) !== null}
    />
  );
  return { field, refused: said?.of === project ? said.line : null };
}
