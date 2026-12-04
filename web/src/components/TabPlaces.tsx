import { useEffect } from "react";
import type { Step } from "../core/types";
import { useApp, useDispatch, type TabMode } from "../state/store";
import { escapeOnMode, placesWords, withPlaces } from "../state/tabPlaces";

/**
 * Under a step's tabs, while they are on: what is set, in short, with Clear beside it, and the two modes of the drawing that set
 * it, "Place a tab" and "Keep an edge free". A mode stays on until it is pressed again, or Escape.
 */
export function TabPlaces({ step }: { step: Step }) {
  const { tabMode } = useApp();
  const dispatch = useDispatch();
  const words = placesWords(step.task);
  const mode = (to: TabMode) => dispatch({ type: "setTabMode", mode: tabMode === to ? null : to });

  // Escape ends the mode. Typed in a field, it is the field's too.
  useEffect(() => {
    if (!tabMode) return;
    const onKey = (e: KeyboardEvent) => {
      const what = escapeOnMode(e.key, e.target instanceof Element ? e.target : null);
      if (what === "pass") return;
      if (what === "end") e.stopImmediatePropagation();
      dispatch({ type: "setTabMode", mode: null });
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [tabMode, dispatch]);

  return (
    <div className="tab-places">
      <div className="tab-places-modes" role="group" aria-label="What a click on the drawing does">
        <button type="button" aria-pressed={tabMode === "place"} onClick={() => mode("place")}>
          Place a tab
        </button>
        <button type="button" aria-pressed={tabMode === "free"} onClick={() => mode("free")}>
          Keep an edge free
        </button>
      </div>
      {/* Under the buttons, so that they stay where they are when the first is set. */}
      {words && (
        <p className="tab-places-set">
          <span>{words}</span>
          <button
            type="button"
            className="small"
            // A change to the places on the drawing's outlines: one step to undo, as the drawing's are.
            onClick={() => dispatch({ type: "editDrawing", update: (p) => ({ ...p, steps: p.steps.map((j) => (j.id === step.id ? { ...j, task: withPlaces(j.task, [], []) } : j)) }) })}
          >
            Clear
          </button>
        </p>
      )}
    </div>
  );
}
