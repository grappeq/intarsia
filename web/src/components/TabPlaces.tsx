import { useEffect, useState, type ReactNode } from "react";
import type { Setup, Step } from "../core/types";
import { sentenceCase } from "../state/model";
import { previewPartOf } from "../state/work";
import { useApp, useDispatch, type TabMode } from "../state/store";
import { escapeOnMode, evenShown, placesWords, startFromEven, tabsShown, withEvenStart, withUsedCleared, type EvenPress, type TabsWay } from "../state/tabPlaces";
import { PictureChoice, TABS_PICTURES } from "./PictureChoice";
import { TabFields } from "./SetupFields";
import { TabsHeldNote } from "./AfterNotes";

/**
 * A step's one Tabs section: the pictures None, Evenly and By hand, one of them chosen, and under them only what that one needs
 * (`tabsShown`). Evenly: the tabs' width, thickness and spacing, and "Keep an edge free". By hand: width and thickness, "Place a
 * tab" and "Start from the even ones". A contour, tied to a model or not, and loose inserts have all three; a plug's blank None and
 * Evenly. With `vbit`, a contour cut with a V-bit, None and Evenly only, and the warning while tabs are on. `off` greys the pictures
 * out and says why.
 */
export function TabsSection(props: {
  step: Step;
  setup: Setup;
  onSetup: (change: Partial<Setup>) => void;
  onWay: (way: TabsWay) => void;
  vbit?: boolean;
  /** What the bit is called in the warning, as a sentence starts with it: "V-bit", "Ball end mill". */
  bitName?: string;
  off?: string;
  hint?: ReactNode;
}) {
  const { step, setup, onSetup, off } = props;
  const shown = tabsShown(step.task, props.vbit);
  const label: Record<TabsWay, string> = { none: "None", evenly: "Evenly", hand: "By hand" };
  const options = shown.ways.map((value) => ({ value, label: label[value], picture: TABS_PICTURES[value], off }));
  const way = shown.chosen;
  return (
    <>
      <PictureChoice label="Tabs" help="tabs" value={way} options={options} onChange={props.onWay} />
      {shown.size && <TabFields setup={setup} onChange={onSetup} spacing={shown.spacing} />}
      {shown.places && way !== "none" && <TabPlaces step={step} way={way} />}
      {shown.size && <TabsHeldNote stepId={step.id} />}
      {shown.vbit && <p className="hint warn">{sentenceCase(props.bitName ?? "a V-bit")} leaves no tabs.</p>}
      {props.hint && <p className="hint">{props.hint}</p>}
    </>
  );
}

/**
 * Under the step's tabs, set evenly or by hand: the one mode of the drawing that sets what they use, "Keep an edge free" or "Place a
 * tab", which stays on until it is pressed again, or Escape; what is set, in short, with Clear beside it; and by hand "Start from
 * the even ones".
 */
function TabPlaces({ step, way }: { step: Step; way: "evenly" | "hand" }) {
  const { tabMode, project } = useApp();
  const dispatch = useDispatch();
  const words = placesWords(step.task);
  const mine: TabMode = way === "hand" ? "place" : "free";
  // The last press of "Start from the even ones": shown only on the step, set the way, it was pressed on.
  const [press, setPress] = useState<EvenPress | null>(null);
  const even = evenShown(press, step.id, way);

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

  // A change to the places on the drawing's outlines: one step to undo, as the drawing's are.
  const placing = (task: (j: Step) => Step["task"]) =>
    dispatch({ type: "editDrawing", update: (p) => ({ ...p, steps: p.steps.map((j) => (j.id === step.id ? { ...j, task: task(j) } : j)) }) });

  const startEven = async () => {
    const now: EvenPress = { stepId: step.id, way, busy: true };
    setPress(now);
    const got = await startFromEven(project, step, previewPartOf);
    // Only this press's answer, and only while it is the last.
    setPress((was) => (was === now ? { ...now, busy: false, ...("failed" in got ? { failed: got.failed } : {}) } : was));
    // Put while the step is there and still by hand.
    if ("tabsAt" in got) dispatch({ type: "editDrawing", update: (p) => withEvenStart(p, step.id, got.tabsAt) });
  };

  return (
    <div className="tab-places">
      <div className="tab-places-modes" role="group" aria-label="What a click on the drawing does">
        <button type="button" aria-pressed={tabMode === mine} onClick={() => dispatch({ type: "setTabMode", mode: tabMode === mine ? null : mine })}>
          {way === "hand" ? "Place a tab" : "Keep an edge free"}
        </button>
        {way === "hand" && (
          <button type="button" disabled={even.busy || step.regionIds.length === 0} onClick={startEven}>
            {even.busy ? "Working out…" : "Start from the even ones"}
          </button>
        )}
      </div>
      {even.failed && <p className="hint warn">{even.failed}</p>}
      {/* Under the buttons, so that they stay where they are when the first is set. */}
      {words && (
        <p className="tab-places-set">
          <span>{words}</span>
          <button type="button" className="small" onClick={() => placing((j) => withUsedCleared(j.task))}>
            Clear
          </button>
        </p>
      )}
    </div>
  );
}
