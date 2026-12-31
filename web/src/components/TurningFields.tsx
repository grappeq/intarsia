// What the panel of a step that turns the bar holds besides what every operation's does: the two buttons that add one, the part, the
// picture and the numbers of a lathe profile and of a parting off, and what a made file came to.

import { useRef } from "react";
import type { BarThreadStep, Built, GroovesStep, LatheStep, PartOffStep, Step, StepType } from "../core/types";
import type { BarView } from "../model/useBarView";
import { BarThreadFields } from "./BarThreadFields";
import { NOT_TAKEN } from "./numberEntry";
import { useTurnedOutline } from "../model/useTurnedOutline";
import { addedByButton, neckSaid, neckTaken, NOTHING_AT_THE_FAR_END, RANGES, SLOT, slowestWords, typedEnd, unreachedLine } from "../model/turningPanel";
import { addedGrooves, whereAsked } from "../model/grooves";
import { addedBarThread } from "../model/barThreadNew";
import { grooveLists } from "../model/live";
import { grooveChoice } from "../state/grooveChoice";
import { GrooveFields } from "./GrooveFields";
import { insertNew } from "../model/newStepPlace";
import { cutChanged, noFacesWhy } from "../model/latheFaces";
import { partWords } from "../model/partName";
import { cutThroughAbove, endChosen } from "../model/partEnds";
import { endOf, type PartEnd, type TurningType } from "../model/turningNew";
import { farEndChoice, farEndOf } from "../state/axisFarEnd";
import { fmt, resolveTool, STEP_LABELS } from "../state/model";
import { useApp, useDispatch, useStateNow } from "../state/store";
import { formatMinutes } from "./fileStatus";
import { StepIcon } from "./icons";
import { LATHE_CUT_PICTURES } from "./LathePictures";
import { NumberField } from "./NumberField";
import { PickedFaceFields } from "./PickedFaceFields";
import { PictureChoice } from "./PictureChoice";
import { PART_END_PICTURES, PartingPicture, ProfilePicture } from "./TurningPictures";
import "./turningFields.css";

/** The mill a parting off is drawn with while none is chosen, mm. */
const PICTURED_MILL = 3.175;

/** The buttons that add a lathe profile, grooves, a thread on the bar and a parting off: of a bar on the 4th axis alone. */
export function TurningButtons({ about }: { about: (type: StepType | null) => void }) {
  const { project, defaults, tools, selection } = useApp();
  const dispatch = useDispatch();
  const now = useStateNow();
  // Grooves are asked of the core before their step is added: not twice over.
  const adding = useRef(false);
  if (project.base.held !== "axis") return null;
  const none = (project.design?.models?.length ?? 0) === 0;
  const add = async (type: TurningType) => {
    if (adding.current) return;
    adding.current = true;
    const listOf = (model: Parameters<typeof grooveLists.ask>[1]) => grooveLists.ask(project, model);
    const asked =
      type === "grooves"
        ? addedGrooves(project, defaults, selection, tools, grooveChoice.get(), listOf)
        : type === "bar_thread"
          ? addedBarThread(project, defaults, selection, tools, grooveChoice.get(), listOf)
          : Promise.resolve(addedByButton(type, project, defaults, selection, tools));
    const made = await whereAsked<{ step: Step; used?: boolean } | { refused: string }>(project.id, () => now().project.id, asked);
    adding.current = false;
    if (!made) return;
    if ("refused" in made) return dispatch({ type: "notice", notice: { kind: "info", text: made.refused } });
    dispatch({ type: "updateProject", update: (p) => ({ ...p, steps: insertNew(p.steps, undefined, made.step) }) });
    dispatch({ type: "setActiveStep", id: made.step.id });
    if (type === "grooves" || ("used" in made && made.used)) grooveChoice.clear();
  };
  return (
    <>
      {(["lathe", "grooves", "bar_thread", "part_off"] as const).map((type) => (
        <button key={type} className="choice" disabled={none} title={none ? "Bring a STEP or STL part in first: this step turns a part." : undefined} onClick={() => void add(type)} onPointerEnter={() => about(type)} onPointerLeave={() => about(null)} onFocus={() => about(type)} onBlur={() => about(null)}>
          <StepIcon type={type} />
          <strong>{STEP_LABELS[type]}</strong>
        </button>
      ))}
    </>
  );
}

/** `built` is the step's made file while it matches the project, else undefined. */
export function TurningFields({ stepId, task, built, bar, onChange }: { stepId: string; task: LatheStep | PartOffStep | GroovesStep | BarThreadStep; built: Built | undefined; bar: BarView; onChange: (change: Partial<LatheStep> | Partial<PartOffStep> | Partial<GroovesStep> | Partial<BarThreadStep>) => void }) {
  const { project, tools } = useApp();
  const dispatch = useDispatch();
  const models = project.design?.models ?? [];
  const model = models.find((m) => m.id === task.model);
  const outline = useTurnedOutline(project, task.type === "grooves" ? undefined : model);
  const drawn = outline && !outline.error ? outline : null;
  const farEnd = farEndOf(project.machine.axis);
  const held = drawn ? drawn.bar.farHeld : farEnd !== "none" && project.base.farEnd !== undefined;

  // The end and, where the order asks for it, the step's place in the list, as one change.
  const chooseEnd = (end: PartEnd) => dispatch({ type: "updateProject", update: (p) => ({ ...p, steps: endChosen(p, stepId, end) }) });
  const holds = held && !cutThroughAbove(project, stepId);

  return (
    <>
      {/* With one part there is none to choose. */}
      {(models.length > 1 || !model) && <label className="field">
        <span className="field-label">Part</span>
        {/* The stretch is the part's own: another part is turned from end to end. */}
        <select value={model ? task.model : ""} onChange={(e) => onChange(task.type === "lathe" ? { model: Number(e.target.value), from: undefined, to: undefined, ...(task.faces ? { faces: { ...task.faces, picked: [] } } : {}) } : task.type === "grooves" ? { model: Number(e.target.value), picked: [] } : task.type === "bar_thread" ? { model: Number(e.target.value), drawn: undefined, from: undefined, to: undefined } : { model: Number(e.target.value) })}>
          {!model && <option value="">No longer in the drawing</option>}
          {models.map((m) => (
            <option key={m.id} value={m.id}>
              {partWords(models, m.id, m.name)}
            </option>
          ))}
        </select>
      </label>}
      {outline?.error && <p className="hint warn">{outline.error}</p>}
      {task.type === "bar_thread" ? <BarThreadFields task={task} outline={drawn} view={bar} onChange={onChange} /> : task.type === "grooves" ? <GrooveFields task={task} onChange={onChange} /> : task.type === "lathe" ? <ProfileFields task={task} noFaces={noFacesWhy(model)} outline={drawn} built={built} onChange={onChange} /> : <PartingFields task={task} outline={drawn} held={held} heldWords={held ? farEndChoice(farEnd).held : "Free"} holds={holds} onEnd={chooseEnd} mill={resolveTool(task.toolId, tools, project)?.diameter} onChange={onChange} />}
    </>
  );
}

type Outline = ReturnType<typeof useTurnedOutline>;

function ProfileFields({ task, noFaces, outline, built, onChange }: { task: LatheStep; noFaces: string | undefined; outline: Outline; built: Built | undefined; onChange: (change: Partial<LatheStep>) => void }) {
  const length = outline?.length;
  // What the step says, also where that is past the part: the core's refusal is of these numbers. An end left out is the part's.
  const [from, to] = [task.from ?? (length === undefined ? undefined : 0), task.to ?? length];
  const typed = (which: "from" | "to") => (value: number | undefined) => {
    const next = typedEnd(task, which, value, length);
    if (next === false) return NOT_TAKEN;
    onChange(next);
  };
  const line = unreachedLine(built?.leftStanding);
  const cut = (
    <div className="lathe-choice">
      <PictureChoice
        label="Cut"
        value={task.faces ? "faces" : "round"}
        onChange={(way) => onChange(cutChanged(task, way === "faces"))}
        options={[
          { value: "faces", label: "Picked faces", picture: LATHE_CUT_PICTURES.faces, off: task.faces ? undefined : noFaces, tip: "The faces clicked on the part, the bar turned only as far as they need" },
          { value: "round", label: "All round", picture: LATHE_CUT_PICTURES.round, tip: "The part's outline, the bar turned all the way round" },
        ]}
        hint={task.faces ? undefined : noFaces}
      />
    </div>
  );
  if (task.faces)
    return (
      <>
        {cut}
        <PickedFaceFields task={{ ...task, faces: task.faces }} built={built} onChange={onChange} />
      </>
    );
  return (
    <>
      {cut}
      {outline && <ProfilePicture outline={outline} task={task} left={built?.leftStanding} onChange={onChange} />}
      <div className="row">
        <NumberField deferred optional label="From" unit="mm" min={RANGES.stretch[0]} max={RANGES.stretch[1]} value={from} placeholder="end" help="turnStretch" onChange={typed("from")} />
        <NumberField deferred optional label="To" unit="mm" min={RANGES.stretch[0]} max={RANGES.stretch[1]} value={to} placeholder="end" onChange={typed("to")} />
      </div>
      <button type="button" className="turning-all" disabled={task.from === undefined && task.to === undefined} onClick={() => onChange({ from: undefined, to: undefined })}>
        All of the part
      </button>
      <div className="row">
        <NumberField label="Left for the finish" unit="mm" min={RANGES.allowance[0]} max={RANGES.allowance[1]} value={task.allowance} help="turnAllowance" onChange={(v) => v !== undefined && onChange({ allowance: v })} />
        <NumberField label="Ridge on slopes" unit="mm" min={RANGES.ridge[0]} max={RANGES.ridge[1]} value={task.ridge} help="turnRidge" onChange={(v) => v !== undefined && onChange({ ridge: v })} />
      </div>
      {line && <p className="turning-unreached">{line}</p>}
      {built && <Came built={built} />}
    </>
  );
}

function PartingFields({ task, outline, held, holds, heldWords, mill, onEnd, onChange }: { task: PartOffStep; outline: Outline; held: boolean; holds: boolean; onEnd: (end: PartEnd) => void; heldWords: string; mill: number | undefined; onChange: (change: Partial<PartOffStep>) => void }) {
  const end = endOf(task);
  const said = neckSaid(task.neck, end, holds);
  return (
    <>
      <PictureChoice<PartEnd>
        label="End"
        value={end}
        onChange={onEnd}
        options={[
          { value: "chuck", label: "By the chuck", picture: PART_END_PICTURES.chuck, tip: "The part's end towards the chuck that turns the bar" },
          { value: "far", label: "Far end", picture: PART_END_PICTURES.far, off: held || end === "far" ? undefined : "Nothing holds the bar's far end", tip: "The part's other end, parted first" },
        ]}
      />
      {end === "far" && !held && <p className="turning-unreached">{NOTHING_AT_THE_FAR_END}</p>}
      {outline && <PartingPicture outline={outline} end={end} neck={task.neck} slot={SLOT * (mill ?? PICTURED_MILL)} held={held} />}
      <NumberField
        deferred
        label="Neck across"
        unit="mm"
        min={end === "far" ? -RANGES.past : 0}
        max={RANGES.neck[1]}
        value={task.neck}
        help="partNeck"
        onChange={(v) => {
          if (v === undefined || !neckTaken(v, end)) return NOT_TAKEN;
          onChange({ neck: v });
        }}
      />
      {said && <p className={said.refused ? "turning-unreached" : "hint"}>{said.text}</p>}
      <dl className="stats">
        <dt>Far end</dt>
        <dd>{heldWords}, set with the material</dd>
        {mill !== undefined && (
          <>
            <dt>Slot</dt>
            <dd>{fmt(Math.round(SLOT * mill * 100) / 100)} mm wide, beside the part</dd>
          </>
        )}
      </dl>
    </>
  );
}

/** What a made profile came to: its time and its slowest cut. */
function Came({ built }: { built: Built }) {
  const slowest = slowestWords(built);
  return (
    <dl className="stats">
      <dt>Time</dt>
      <dd>{formatMinutes(built.stats.minutes)}</dd>
      {slowest && (
        <>
          <dt>Slowest cut</dt>
          <dd>{slowest}</dd>
        </>
      )}
    </dl>
  );
}
