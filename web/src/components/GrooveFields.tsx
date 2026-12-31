// What the panel of a grooves step holds besides the part and the mills: the row of picked grooves, what cannot be cut, the ridge,
// the last pass and what the step comes to; and the lines of a part's card for grooves no step cuts.

import { useEffect } from "react";
import type { Built, GroovesStep, PlacedModel } from "../core/types";
import { along, grooveLines, grooveRow, groovesWords, NO_GROOVE_HERE, withAllGrooves, withoutGone, type GrooveLine } from "../model/grooves";
import { RANGES } from "../model/turningPanel";
import { useGrooveLists } from "../model/useGrooveLists";
import { drawnWords, threadLines } from "../model/barThread";
import { clickThread, threadPicked } from "../model/barPicking";
import { barPointed, useBarPointed } from "../state/barPointed";
import { grooveChoice, useGrooveChoice, useGroovePointed } from "../state/grooveChoice";
import { fmt } from "../state/model";
import { useApp } from "../state/store";
import { formatMinutes } from "./fileStatus";
import { HelpTip, Tip } from "./HelpTip";
import { NumberField } from "./NumberField";
import { ShowIn3d, useAsked3d } from "./pickedIn3d";
import "./barThread.css";
import "./grooveFields.css";

type Change = (change: Partial<GroovesStep>) => void;

export function GrooveFields({ task, onChange }: { task: GroovesStep; onChange: Change }) {
  const { project, activeStepId } = useApp();
  const model = project.design?.models?.find((m) => m.id === task.model);
  const answer = useGrooveLists(project, model ? [model] : []);
  const said = model && answer.of(model);
  const list = said && "list" in said ? said.list : null;
  const lit = useGroovePointed() === "groove";
  const row = list && grooveRow(list, task.picked);
  useAsked3d(activeStepId);
  useEffect(
    () => () => {
      grooveChoice.point(null);
      barPointed.set(null);
    },
    [activeStepId],
  );
  const pointed = useBarPointed();
  return (
    <div className="field">
      <span className="field-label">Grooves</span>
      {row && row.count > 0 && (
        <div className={lit ? "groove-row hot" : "groove-row"} onPointerEnter={() => grooveChoice.point("row")} onPointerLeave={() => grooveChoice.point(null)}>
          <strong>{groovesWords(row.count)}</strong>
          <span>
            From {along(row.from!)} to {along(row.to!)} mm
          </span>
          <button type="button" className="small" title="Take all out" aria-label="Take all grooves out" onClick={() => onChange({ picked: [] })}>
            ×
          </button>
          {row.more > 0 && (
            <button type="button" className="groove-more" title={`Add the ${groovesWords(row.more)} like the one picked last`} onClick={() => onChange({ picked: withAllGrooves(list!, task.picked) })}>
              + {row.more} alike
            </button>
          )}
        </div>
      )}
      {row && row.gone > 0 && (
        <p className="hint warn groove-gone">
          {groovesWords(row.gone)} {row.gone === 1 ? "is" : "are"} not there any more{" "}
          <button type="button" className="small" title="Take out what is not there" aria-label="Take out what is not there" onClick={() => onChange({ picked: withoutGone(list!, task.picked) })}>
            ×
          </button>
        </p>
      )}
      {row && row.count === 0 && row.gone === 0 && <strong className="turning-count">{list!.grooves.length === 0 ? NO_GROOVE_HERE : "Click grooves on the part"}</strong>}
      {said && "refused" in said && (
        <p className="hint warn">
          This part's grooves cannot be listed <Tip entry={{ title: "Why they cannot be listed", text: said.refused }} />
        </p>
      )}
      {list?.cannot.map((one, i) => (
        <p className="hint warn" key={i}>
          Not cut: {along(one.from)} to {along(one.to)} mm <Tip entry={{ title: "Why it is not cut", text: one.why }} />
        </p>
      ))}
      {/* A drawn thread is a groove too: listed last, and cut here if wanted. */}
      {list?.threads.map((thread, i) => {
        const clicked = clickThread(list, task.picked, thread);
        const key = `drawn-${i}`;
        return (
          <button
            key={key}
            type="button"
            className={pointed?.key === key && pointed.from === "view" ? "bar-pick hot" : "bar-pick"}
            aria-pressed={threadPicked(list, task.picked, thread)}
            disabled={"refused" in clicked}
            title={"refused" in clicked ? clicked.refused : undefined}
            onClick={() => "picked" in clicked && onChange({ picked: clicked.picked })}
            onPointerEnter={() => barPointed.set({ key, from: "row" })}
            onPointerLeave={() => barPointed.set(null)}
          >
            <strong>Looks like a thread</strong>
            <small>{drawnWords(thread).detail}</small>
          </button>
        );
      })}
      {model && !said && <p className="hint">Looking for grooves…</p>}
      <ShowIn3d stepId={activeStepId} />
    </div>
  );
}

/** What follows the mills: the ridge, the last pass, and how deep and wide the picked grooves are and the time. */
export function GrooveNumbers({ task, built, onChange }: { task: GroovesStep; built: Built | undefined; onChange: Change }) {
  const { project } = useApp();
  const model = project.design?.models?.find((m) => m.id === task.model);
  const answer = useGrooveLists(project, model ? [model] : []);
  const said = model && answer.of(model);
  const row = said && "list" in said ? grooveRow(said.list, task.picked) : null;
  const size = (mm: number | undefined) => (mm === undefined ? "–" : `${fmt(Math.round(mm * 100) / 100)} mm`);
  return (
    <>
      <NumberField label="Ridge between passes" unit="mm" min={RANGES.ridge[0]} max={RANGES.ridge[1]} value={task.ridge} help="grooveRidge" onChange={(v) => v !== undefined && onChange({ ridge: v })} />
      <div className="check-row">
        <label className="check">
          <input type="checkbox" checked={task.twice === true} onChange={(e) => onChange({ twice: e.target.checked || undefined })} />
          Last pass twice
        </label>
        <HelpTip topic="grooveTwice" />
      </div>
      <dl className="stats">
        <dt>Deep</dt>
        <dd>{size(row?.deep)}</dd>
        <dt>Wide</dt>
        <dd>{size(row?.wide)}</dd>
        <dt>Time, about</dt>
        <dd>{built ? formatMinutes(built.stats.minutes) : "–"}</dd>
      </dl>
    </>
  );
}

/** The lines of a part's card for the grooves and drawn threads no step cuts, one to a kind or a thread. */
export function useGrooveLines(model: PlacedModel): GrooveLine[] {
  const { project } = useApp();
  const choice = useGrooveChoice();
  const wanted = choice?.model === model.id || project.steps.some((step) => (step.task.type === "grooves" || step.task.type === "bar_thread") && step.task.model === model.id);
  const answer = useGrooveLists(project, wanted ? [model] : []);
  const said = wanted ? answer.of(model) : undefined;
  return said && "list" in said ? [...grooveLines(project, model.id, said.list, choice), ...threadLines(project, model.id, said.list, choice)] : [];
}
