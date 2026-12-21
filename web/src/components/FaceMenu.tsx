// The little menu over the 3D view, opened by a right-click or a long press on a face of a part: "Bring this face up". It asks the core
// which face of the material the face is and what turn brings it up; a face square to the material sets a turn, and a sloped one is
// refused in a line where the menu was. What is worked out is in `state/bringUp.ts`.

import { useEffect, useRef, useState } from "react";
import { core } from "../core/client";
import { usePickView } from "../state/pickingNow";
import { bringUp, placeFor, type Vec3 } from "../state/bringUp";
import { useApp, useDispatch } from "../state/store";
import { useStepSides } from "../state/useStepSides";

/** Where the menu opens, in the window, and the direction the face looks out to in the material as it first lay. */
export interface FaceMenuAt {
  x: number;
  y: number;
  direction: Vec3;
}

export function FaceMenu({ at, close }: { at: FaceMenuAt; close: () => void }) {
  const { project, activeStepId } = useApp();
  const dispatch = useDispatch();
  const sides = useStepSides();
  const view = usePickView(false);
  const [said, setSaid] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const box = useRef<HTMLDivElement>(null);

  // Any press outside it, Escape, or a scroll puts it away.
  useEffect(() => {
    const away = (e: Event) => {
      if (e instanceof KeyboardEvent ? e.key === "Escape" : !box.current?.contains(e.target as Node)) close();
    };
    window.addEventListener("pointerdown", away, true);
    window.addEventListener("keydown", away);
    window.addEventListener("wheel", close, { passive: true });
    return () => {
      window.removeEventListener("pointerdown", away, true);
      window.removeEventListener("keydown", away);
      window.removeEventListener("wheel", close);
    };
  }, [close]);
  useEffect(() => box.current?.querySelector("button")?.focus(), []);

  const go = async () => {
    if (busy) return;
    setBusy(true);
    const place = placeFor(project.steps, sides, activeStepId, view.side);
    try {
      const nearest = await core.call("nearestFace", place.before as number[][], at.direction);
      const made = bringUp(project.steps, place, nearest, project.base.material);
      if ("said" in made) {
        setSaid(made.said);
        return;
      }
      dispatch({ type: "updateProject", update: (p) => ({ ...p, steps: made.steps }) });
      dispatch({ type: "setActiveStep", id: made.open });
      close();
    } catch (e) {
      setSaid(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const left = Math.max(8, Math.min(at.x, window.innerWidth - 228));
  const top = Math.max(8, Math.min(at.y, window.innerHeight - 96));
  return (
    <div className="face-menu" role="menu" ref={box} style={{ left, top }}>
      {said ? (
        <p className="callout warn" role="status">
          {said}
        </p>
      ) : (
        <button className="link" role="menuitem" onClick={go} disabled={busy}>
          Bring this face up
        </button>
      )}
    </div>
  );
}
