// What no side of the list reaches of a part, in the part's detail: a warning line, "▲ No side reaches: 2 faces, 145 mm²", over a table
// of the faces, as "Still joined" is. A click on a row shows the face in 3D, lit, and its place marked; a second click clears it.

import { useId } from "react";
import type { PlacedModel } from "../core/types";
import { hasSlantTurn } from "../model/slant";
import { reachedAll, unreachedRows, unreachedTotal } from "../model/unreachedRows";
import { useUnreached } from "../model/useUnreached";
import { markOf, unreachedMark, useUnreachedMark } from "../state/unreachedMark";
import { pickSide } from "../state/pickSide";
import { useApp, useDispatch } from "../state/store";

/** The most rows the table shows: the largest first, and a line for the rest. */
const MOST_ROWS = 8;

export function UnreachedRows({ model }: { model: PlacedModel }) {
  const { project, timeline, arranging, activeStepId } = useApp();
  const dispatch = useDispatch();
  const unreached = useUnreached(project, model, timeline);
  const marked = useUnreachedMark(project.id);
  const id = useId();
  const total = unreachedTotal(unreached, hasSlantTurn(project));
  const reached = reachedAll(unreached);
  if (reached !== null) {
    return (
      <p className="muted unreached-ok" role="status">
        {reached}
      </p>
    );
  }
  if (!unreached || total === null) return null;
  const rows = unreachedRows(unreached);
  const shown = rows.slice(0, MOST_ROWS);
  /** Shows the face in 3D: the drawing, no step open, the first side; a second click on the same row lets it go. */
  const show = (row: number) => {
    const on = unreachedMark.toggle(markOf(project.id, model.id, row, unreached.faces[row]));
    if (!on) return;
    pickSide.set(project.id, null);
    if (arranging) dispatch({ type: "setArranging", on: false });
    if (activeStepId !== null) dispatch({ type: "setActiveStep", id: null });
    dispatch({ type: "setStage", stage: "drawing" });
  };
  return (
    <div className="unreached">
      <p className="mark warn unreached-total" role="status">
        ▲ {total}
      </p>
      <table className="joined-table unreached-table" aria-describedby={id}>
        <thead>
          <tr>
            <th scope="col">Face</th>
            <th scope="col">Where</th>
            <th scope="col">Area</th>
          </tr>
        </thead>
        <tbody>
          {shown.map((row, i) => {
            const on = marked?.model === model.id && marked.row === i;
            return (
              <tr key={i} className={on ? "ringed" : undefined}>
                <td>
                  <button type="button" className="link joined-pick" aria-pressed={on} title={on ? "Stop showing it in 3D" : "Show it in 3D"} onClick={() => show(i)}>
                    {row.label}
                  </button>
                </td>
                <td>
                  {row.where}
                  <span className="muted unreached-height">{row.height}</span>
                </td>
                <td>{row.area}</td>
              </tr>
            );
          })}
          {rows.length > shown.length && (
            <tr className="muted">
              <td colSpan={3}>And {rows.length - shown.length} more</td>
            </tr>
          )}
        </tbody>
      </table>
      <span id={id} hidden>
        Faces of the part that a tool straight down cannot reach from any side the list brings up.
      </span>
    </div>
  );
}
