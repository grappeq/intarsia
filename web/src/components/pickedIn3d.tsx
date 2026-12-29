// A step whose faces or grooves are clicked on the part has the 3D view as long as its panel is open, with nothing to press first.
// The view's own 3D switch still turns it off, and then the panel offers it again.

import { useEffect } from "react";
import { pickAsk, usePickAsked } from "../state/pickAsk";
import { viewChoice } from "../state/solidView";
import { useApp } from "../state/store";

/** Asks for the 3D view for the open step until its panel is left. */
export function useAsked3d(stepId: string | null): void {
  useEffect(() => {
    if (stepId !== null) pickAsk.ask(stepId);
    return pickAsk.stop;
  }, [stepId]);
}

/** Brings 3D back where it was switched off: what is picked cannot be clicked in the flat drawing. */
export function ShowIn3d({ stepId }: { stepId: string | null }) {
  const { project } = useApp();
  const asking = usePickAsked(stepId);
  if (asking || stepId === null) return null;
  return (
    <button
      type="button"
      className="link"
      onClick={() => {
        pickAsk.ask(stepId);
        // As the view's own switch does: 3D stays when the step is left.
        viewChoice.set(project.id, { pick: true });
      }}
    >
      Show in 3D
    </button>
  );
}
