// What the panel of a lathe profile on picked faces holds in place of the stretch and the neck: what is picked, how the mill moves,
// the ridge on curves, and what the made file says of the bar and the time.

import type { Built, LatheStep } from "../core/types";
import { alikeFacesWords, alikeToAddCount, withAllAlike } from "../model/alikeFaces";
import { facesWords, turnWords } from "../model/latheFaces";
import { RANGES } from "../model/turningPanel";
import { useBarFaces } from "../model/useBarFaces";
import { useApp } from "../state/store";
import { formatMinutes } from "./fileStatus";
import { LATHE_MOVES_PICTURES } from "./LathePictures";
import { NumberField } from "./NumberField";
import { ShowIn3d, useAsked3d } from "./pickedIn3d";
import { PictureChoice } from "./PictureChoice";

export function PickedFaceFields({ task, built, onChange }: { task: LatheStep & { faces: NonNullable<LatheStep["faces"]> }; built: Built | undefined; onChange: (change: Partial<LatheStep>) => void }) {
  const { project, activeStepId } = useApp();
  const model = project.design?.models?.find((m) => m.id === task.model);
  const { faces, why } = useBarFaces(project, model);
  const { moves, picked } = task.faces;
  useAsked3d(activeStepId);
  const more = faces ? alikeToAddCount(faces, picked) : 0;
  const setFaces = (change: Partial<NonNullable<LatheStep["faces"]>>) => onChange({ faces: { ...task.faces, ...change } });
  return (
    <>
      <div className="field">
        <span className="field-label">Faces</span>
        <div className={picked.length === 0 ? "picked-faces none" : "picked-faces"}>
          <strong>{facesWords(faces, picked)}</strong>
          {more > 0 && (
            <button type="button" className="link" title={alikeFacesWords(more).title} aria-label={alikeFacesWords(more).title} onClick={() => setFaces({ picked: withAllAlike(faces!, picked) })}>
              {alikeFacesWords(more).label}
            </button>
          )}
          {picked.length > 0 && (
            <button type="button" className="link" title="Take all faces out" onClick={() => setFaces({ picked: [] })}>
              Clear
            </button>
          )}
          <ShowIn3d stepId={activeStepId} />
        </div>
        {why && <p className="hint warn">{why}</p>}
      </div>
      <div className="lathe-choice">
        <PictureChoice
          label="Mill moves"
          value={moves}
          onChange={(next) => setFaces({ moves: next })}
          options={[
            { value: "along", label: "Along the bar", picture: LATHE_MOVES_PICTURES.along, tip: "The bar is held still in each cut, and turned between cuts" },
            { value: "round", label: "Round the bar", picture: LATHE_MOVES_PICTURES.round, tip: "The bar rocks from one side of the faces to the other as it cuts" },
          ]}
        />
      </div>
      <div className="row">
        <NumberField label="Left for the finish" unit="mm" min={RANGES.allowance[0]} max={RANGES.allowance[1]} value={task.allowance} help="turnAllowance" onChange={(v) => v !== undefined && onChange({ allowance: v })} />
        <NumberField label="Ridge on curves" unit="mm" min={RANGES.ridge[0]} max={RANGES.ridge[1]} value={task.ridge} onChange={(v) => v !== undefined && onChange({ ridge: v })} />
      </div>
      {built && (
        <dl className="stats">
          <dt>Bar turns</dt>
          <dd>{turnWords(built.barTurns)}</dd>
          <dt>Time, about</dt>
          <dd>{formatMinutes(built.stats.minutes)}</dd>
        </dl>
      )}
    </>
  );
}
