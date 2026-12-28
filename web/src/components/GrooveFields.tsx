// What the panel of a grooves step holds besides the part and the mills: the row of picked grooves, what cannot be cut, the ridge,
// the last pass and what the step comes to; and the lines of a part's card for grooves no step cuts.

import { useEffect } from "react";
import type { Built, GroovesStep, PlacedModel } from "../core/types";
import { along, grooveLines, grooveRow, groovesWords, NO_GROOVE_HERE, withAllGrooves, withoutGone } from "../model/grooves";
import { RANGES } from "../model/turningPanel";
import { useGrooveLists } from "../model/useGrooveLists";
import { grooveChoice, useGrooveChoice, useGroovePointed } from "../state/grooveChoice";
import { pickAsk, usePickAsked } from "../state/pickAsk";
import { fmt } from "../state/model";
import { useApp } from "../state/store";
import { formatMinutes } from "./fileStatus";
import { HelpTip, Tip } from "./HelpTip";
import { NumberField } from "./NumberField";
import "./grooveFields.css";

type Change = (change: Partial<GroovesStep>) => void;

export function GrooveFields({ task, onChange }: { task: GroovesStep; onChange: Change }) {
  const { project, activeStepId } = useApp();
  const model = project.design?.models?.find((m) => m.id === task.model);
  const answer = useGrooveLists(project, model ? [model] : []);
  const said = model && answer.of(model);
  const list = said && "list" in said ? said.list : null;
  const asking = usePickAsked(activeStepId);
  const lit = useGroovePointed() === "groove";
  const row = list && grooveRow(list, task.picked);
  // An open step turns the view 3D: the flat drawing shows no groove. Leaving the panel, or Escape, asks for the view no more.
  useEffect(() => {
    if (activeStepId !== null) pickAsk.ask(activeStepId);
    return () => {
      pickAsk.stop();
      grooveChoice.point(null);
    };
  }, [activeStepId]);
  useEffect(() => {
    if (!asking) return;
    const away = (e: KeyboardEvent) => e.key === "Escape" && pickAsk.stop();
    window.addEventListener("keydown", away);
    return () => window.removeEventListener("keydown", away);
  }, [asking]);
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
      {list?.cannot.map((one) => (
        <p className="hint warn" key={`${one.from}-${one.to}-${one.why}`}>
          Not cut: {along(one.from)} to {along(one.to)} mm <Tip entry={{ title: "Why it is not cut", text: one.why }} />
        </p>
      ))}
      {model && !said && <p className="hint">Looking for grooves…</p>}
      <div className="turning-picks">
        <button type="button" aria-pressed={asking} disabled={!list || activeStepId === null} onClick={() => (asking ? pickAsk.stop() : pickAsk.ask(activeStepId!))}>
          Pick grooves in 3D ◎
        </button>
      </div>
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

/** The part's card: the grooves no step cuts, one line to a kind. */
export function GrooveRows({ model }: { model: PlacedModel }) {
  const { project } = useApp();
  const choice = useGrooveChoice();
  const wanted = choice?.model === model.id || project.steps.some((step) => step.task.type === "grooves" && step.task.model === model.id);
  const answer = useGrooveLists(project, wanted ? [model] : []);
  const said = wanted ? answer.of(model) : undefined;
  const lines = said && "list" in said ? grooveLines(project, model.id, said.list, choice) : [];
  if (lines.length === 0) return null;
  return (
    <ul className="part-rows">
      {lines.map((line) => (
        <li key={line.key}>{line.text}</li>
      ))}
    </ul>
  );
}
