// The chucks' jaws in the machine's settings: their pictures, a row for each step from the long end, how thick a jaw is and, folded,
// how far the jaws travel; or, with the jaws removed, what each chuck sweeps. A jaw not typed shows the default's numbers.

import { useEffect, useRef, useState, type ReactNode } from "react";
import { travelRefusal, typedJaws, withJaws } from "../state/axisJaws";
import { screenShows } from "../state/axisScreen";
import { addStep, applyDraft, applySteps, canAddStep, canRemoveStep, draftOf, jawOfDraft, removeStep, setStep, type JawDraft } from "../state/jawDraft";
import { putBackJaws, removeJaws, type JawsMemory } from "../state/jawsMemory";
import { shownJaws, withAxisSize, type AxisSize } from "../state/machineAxis";
import { useApp, useDispatch } from "../state/store";
import { useMissingLine } from "./axisLines";
import { JawPictures, SweepPicture } from "./AxisPictures";
import { MEASURED_MARK } from "./axisSettingsRows";
import { Num } from "./Cells";
import { Tip } from "./HelpTip";
import { NOT_TAKEN } from "./numberEntry";

/** The longer reason behind a sweep's "?" while the core has no line to give, the bar being on the bed. */
const SWEEP_WHY = "The jaws turn with the bar, and how far they reach keeps the tool off them. No step is cut on the 4th axis without it.";

/** By an empty sweep's field: that it is to be measured, and the core's reason behind the "?". */
function SweepMissing({ missing }: { missing: "sweep" | "farSweep" }) {
  const { project } = useApp();
  const line = useMissingLine(project, missing);
  const title = missing === "sweep" ? "The first chuck's sweep" : "The second chuck's sweep";
  return (
    <>
      <span className="axis-measure">measure it</span> <Tip entry={{ title, text: line ?? SWEEP_WHY }} />
    </>
  );
}

function Row(props: { label: string; children: ReactNode; what?: ReactNode }) {
  return (
    <tr>
      <th scope="row">{props.label}</th>
      <td className="set-val">{props.children}</td>
      <td className="set-what">{props.what}</td>
    </tr>
  );
}

export function JawRows() {
  const { machine } = useApp();
  const dispatch = useDispatch();
  const stored = typedJaws(machine.axis);
  const shown = shownJaws(machine.axis);
  const key = JSON.stringify(machine.axis?.jaws ?? null);
  // The draft of the jaw as it is typed: the default's to start with, and null where the jaws are removed.
  const [draft, setDraft] = useState<JawDraft | null>(shown ? draftOf(shown) : null);
  const [refused, setRefused] = useState<string | null>(null);
  const memory = useRef<JawsMemory>({});
  // A jaw changed elsewhere, by an agent or by undo, is shown as it is.
  useEffect(() => {
    setDraft((had) => {
      const made = had && jawOfDraft(had);
      if (shown && made && "jaws" in made && JSON.stringify(made.jaws) === JSON.stringify(shown)) return had;
      return shown ? draftOf(shown) : null;
    });
    setRefused(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);

  const putDefault = () => {
    const made = withJaws(machine, undefined);
    if (!("refused" in made)) dispatch({ type: "setMachine", machine: made.machine });
  };
  const swap = (to: typeof removeJaws) => {
    const made = to(machine, memory.current);
    memory.current = made.memory;
    dispatch({ type: "setMachine", machine: made.machine });
  };
  const change = (next: JawDraft, apply = applyDraft) => {
    setDraft(next);
    const made = apply(machine, next);
    setRefused(made.refused);
    if (made.machine) dispatch({ type: "setMachine", machine: made.machine });
  };
  const travel = (size: AxisSize, value: number | undefined) => {
    const made = withAxisSize(machine, size, value);
    const why = "refused" in made ? made.refused : travelRefusal(made.machine.axis);
    setRefused(why);
    if (why || "refused" in made) return NOT_TAKEN;
    dispatch({ type: "setMachine", machine: made.machine });
  };
  const waiting = draft !== null && "waiting" in jawOfDraft(draft);
  const shows = screenShows(machine.axis);
  const num = (label: string, value: number | undefined, onChange: (v: number | undefined) => unknown, unit: string, retake?: boolean) => (
    <Num deferred optional retake={retake} label={label} unit={unit} value={value} onChange={onChange} />
  );
  // A default shown becomes the user's own when they type it.
  const retake = !stored;

  return (
    <>
      <h4>The chucks' jaws</h4>
      {shows.jaws && <JawPictures />}
      <table className="set-table">
        <tbody>
          {draft?.steps.map((step, i) => (
            <Row
              key={i}
              label={i === 0 ? "Step 1, the long one" : `Step ${i + 1}`}
              what={
                canRemoveStep(draft) && (
                  <button type="button" className="link set-own" aria-label={`Remove step ${i + 1}`} onClick={() => change(removeStep(draft, i), applySteps)}>
                    Remove
                  </button>
                )
              }
            >
              <span className="pair">
                {num(`Step ${i + 1} wide`, step.wide, (v) => change(setStep(draft, i, "wide", v)), "mm wide", retake)}
                {num(`Step ${i + 1} out`, step.out, (v) => change(setStep(draft, i, "out", v)), "mm out", retake)}
              </span>
            </Row>
          ))}
          {draft && (
            <Row
              label="Jaw, thick across"
              what={
                <>
                  {!stored && <span className="axis-unmeasured">{MEASURED_MARK}</span>} One mark for the whole jaw.
                  {stored && (
                    <button type="button" className="link set-own" onClick={putDefault}>
                      Put back the Carvera Air's jaw
                    </button>
                  )}
                  <button type="button" className="link set-own" onClick={() => swap(removeJaws)}>
                    Remove the jaws
                  </button>
                </>
              }
            >
              {num("Jaw thick across", draft.thick, (v) => change({ ...draft, thick: v }), "mm", retake)}
            </Row>
          )}
        </tbody>
      </table>
      {!shows.jaws && (
        <>
          <SweepPicture />
          <table className="set-table">
            <tbody>
              {shows.sweeps.map((size) => {
                const first = size === "chuckDiameter";
                const label = first ? "First chuck and jaws sweep" : "Second chuck and jaws sweep";
                return (
                  <Row
                    key={size}
                    label={label}
                    what={
                      <>
                        {machine.axis?.[size] === undefined && <SweepMissing missing={first ? "sweep" : "farSweep"} />}
                        {first && " Across the jaws' outer corners, opened for your widest bar."}
                      </>
                    }
                  >
                    {/* Empty until typed, so that the number typed is kept as typed. */}
                    {num(label, machine.axis?.[size], (v) => travel(size, v), "mm across")}
                  </Row>
                );
              })}
            </tbody>
          </table>
        </>
      )}
      <div className="jaw-more">
        {draft === null ? (
          <button type="button" onClick={() => swap(putBackJaws)}>
            Put back the jaws' steps
          </button>
        ) : (
          canAddStep(draft) && (
            <button type="button" onClick={() => change(addStep(draft), applySteps)}>
              Add a step
            </button>
          )
        )}
        {waiting && <span className="hint">Kept as before until every size is typed.</span>}
        {refused && (
          <span className="axis-line" role="alert">
            {refused}
          </span>
        )}
      </div>
      {draft && (
        <details>
          <summary>How far the jaws travel (optional)</summary>
          <table className="set-table">
            <tbody>
              <Row label="Inner end from the axis, nearest" what="A bar outside what a face can hold is warned of.">
                {num("Jaws nearest to the axis", machine.axis?.jawsFrom, (v) => travel("jawsFrom", v), "mm")}
              </Row>
              <Row label="Inner end from the axis, furthest">{num("Jaws furthest from the axis", machine.axis?.jawsTo, (v) => travel("jawsTo", v), "mm")}</Row>
            </tbody>
          </table>
        </details>
      )}
    </>
  );
}
