// What the panel of a lathe profile on picked faces holds in place of the stretch and the neck: what is picked, how the mill moves,
// the ridge on curves, and what the made file says of the bar and the time.

import { useEffect } from "react";
import type { Built, LatheStep } from "../core/types";
import { alikeFacesWords, alikeToAddCount, withAllAlike } from "../model/alikeFaces";
import { facesWords, turnWords } from "../model/latheFaces";
import { RANGES } from "../model/turningPanel";
import { useBarFaces } from "../model/useBarFaces";
import { faceAsk, useFaceAsked } from "../state/faceAsk";
import { useApp } from "../state/store";
import { formatMinutes } from "./fileStatus";
import { NumberField } from "./NumberField";

const ALONG = (
  <svg viewBox="0 0 120 50" aria-hidden="true">
    <rect className="turning-moves-bar" x="4" y="6" width="112" height="38" />
    <path className="turning-moves-way" d="M12 15H106M12 25H106M12 35H106" />
  </svg>
);
const ROUND = (
  <svg viewBox="0 0 120 50" aria-hidden="true">
    <rect className="turning-moves-bar" x="4" y="6" width="112" height="38" />
    <path className="turning-moves-way" d="M12 14V36H28V14H44V36H60V14H76V36H92V14H106" />
  </svg>
);

export function PickedFaceFields({ task, built, onChange }: { task: LatheStep & { faces: NonNullable<LatheStep["faces"]> }; built: Built | undefined; onChange: (change: Partial<LatheStep>) => void }) {
  const { project, activeStepId } = useApp();
  const model = project.design?.models?.find((m) => m.id === task.model);
  const { faces, why } = useBarFaces(project, model);
  const { moves, picked } = task.faces;
  const asking = useFaceAsked(activeStepId);
  const more = faces ? alikeToAddCount(faces, picked) : 0;
  const setFaces = (change: Partial<NonNullable<LatheStep["faces"]>>) => onChange({ faces: { ...task.faces, ...change } });
  // Leaving the panel, or Escape, asks for the view no more.
  useEffect(() => faceAsk.stop, []);
  useEffect(() => {
    if (!asking) return;
    const away = (e: KeyboardEvent) => e.key === "Escape" && faceAsk.stop();
    window.addEventListener("keydown", away);
    return () => window.removeEventListener("keydown", away);
  }, [asking]);
  return (
    <>
      <div className="field">
        <span className="field-label">Faces</span>
        <strong className="turning-count">{facesWords(faces, picked)}</strong>
        {why && <p className="hint warn">{why}</p>}
        <div className="turning-picks">
          <button type="button" aria-pressed={asking} disabled={!faces || activeStepId === null} onClick={() => (asking ? faceAsk.stop() : faceAsk.ask(activeStepId!))}>
            Pick faces in 3D ◎
          </button>
          {more > 0 && (
            <button type="button" title={alikeFacesWords(more).title} aria-label={alikeFacesWords(more).title} onClick={() => setFaces({ picked: withAllAlike(faces!, picked) })}>
              {alikeFacesWords(more).label}
            </button>
          )}
          <button type="button" disabled={picked.length === 0} onClick={() => setFaces({ picked: [] })}>
            Clear
          </button>
        </div>
      </div>
      <div className="field">
        <span className="field-label">Mill moves</span>
        <div className="turning-pair" role="group" aria-label="Mill moves">
          <button type="button" aria-pressed={moves === "along"} onClick={() => setFaces({ moves: "along" })}>
            {ALONG}
            Along the bar
          </button>
          <button type="button" aria-pressed={moves === "round"} onClick={() => setFaces({ moves: "round" })}>
            {ROUND}
            Round the bar
          </button>
        </div>
      </div>
      <div className="row">
        <NumberField label="Left for the finish" unit="mm" min={RANGES.allowance[0]} max={RANGES.allowance[1]} value={task.allowance} help="turnAllowance" onChange={(v) => v !== undefined && onChange({ allowance: v })} />
        {moves === "along" && <NumberField label="Ridge on curves" unit="mm" min={RANGES.ridge[0]} max={RANGES.ridge[1]} value={task.ridge} onChange={(v) => v !== undefined && onChange({ ridge: v })} />}
      </div>
      <dl className="stats">
        <dt>Bar turns</dt>
        <dd>{picked.length === 0 ? "nothing picked" : turnWords(built?.barTurns)}</dd>
        <dt>Time, about</dt>
        <dd>{built ? formatMinutes(built.stats.minutes) : "–"}</dd>
      </dl>
    </>
  );
}
