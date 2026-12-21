// The panel of a turn: the material turned over by hand, about X or about Y. It has a name, the choice of the line, a picture of
// what the turn does, and a few facts. Where the sides begin and end is the core's to say; this only shows it.

import type { Step, TurnAxis, TurnStep } from "../core/types";
import { overAbout } from "../model/lie";
import { useApp, useDispatch } from "../state/store";
import { originOf } from "../state/origin";
import { withSuppressed, withoutStep } from "../state/model";
import { turnDrawn, turnFacts, turnSaid, turnedAbout, type PlateDrawn } from "../state/turn";
import { useStepSides } from "../state/useStepSides";
import { StepIcon } from "./icons";
import { HelpTip } from "./HelpTip";
import { PictureChoice } from "./PictureChoice";

/** The small picture of a choice: the plate with the line it turns about, and the arc over it. */
function AboutPicture({ about }: { about: TurnAxis }) {
  return (
    <svg viewBox="0 0 64 44" aria-hidden="true">
      <rect x="10" y="10" width="44" height="24" rx="1.5" className="turn-plate" />
      {about === "y" ? (
        <>
          <line x1="32" y1="3" x2="32" y2="41" className="turn-axis-y" strokeDasharray="3 2" />
          <path d="M22 6 q10 -6 20 0" className="turn-arc turn-axis-y" />
          <path d="M42 6 l-4.5 -0.5 l2.5 -3.5 z" className="turn-head turn-axis-y" />
        </>
      ) : (
        <>
          <line x1="3" y1="22" x2="61" y2="22" className="turn-axis-x" strokeDasharray="3 2" />
          <path d="M5 13 q-5 9 0 18" className="turn-arc turn-axis-x" />
          <path d="M5 31 l-0.5 -4.5 l-3.5 2.5 z" className="turn-head turn-axis-x" />
        </>
      )}
    </svg>
  );
}

/** The origin's two axes at the plate's lower left corner, which stays the origin as the material lies. */
function OriginMarks({ plate }: { plate: PlateDrawn }) {
  const { x, y } = plate.origin;
  return (
    <>
      <line x1={x} y1={y} x2={x + 18} y2={y} className="turn-origin-x" />
      <line x1={x} y1={y} x2={x} y2={y - 18} className="turn-origin-y" />
    </>
  );
}

/** The plate from above before the turn and after it, with one edge marked as the same edge of the material in both. */
function TurnPicture({ about, width, height }: { about: TurnAxis; width: number; height: number }) {
  const d = turnDrawn(about, width, height);
  const plate = (p: PlateDrawn, className: string) => (
    <>
      <rect x={p.x} y={p.y} width={p.w} height={p.h} rx="2" className={className} />
      <line x1={p.mark.x1} y1={p.mark.y1} x2={p.mark.x2} y2={p.mark.y2} className="turn-mark" />
      <OriginMarks plate={p} />
    </>
  );
  const { axis, arrow } = d;
  return (
    <svg viewBox={`0 0 ${d.view.w} ${d.view.h}`} role="img" aria-label={`The plate from above before the turn and after it, turned about ${axis.letter}`}>
      {plate(d.before, "turn-plate")}
      <line x1={axis.x1} y1={axis.y1} x2={axis.x2} y2={axis.y2} className={about === "y" ? "turn-axis-y" : "turn-axis-x"} strokeDasharray="5 3" />
      <text x={axis.lx} y={axis.ly} className={`turn-letter ${about === "y" ? "turn-axis-y" : "turn-axis-x"}`}>
        {axis.letter}
      </text>
      <path d={`M${arrow.x1} ${arrow.y} h34`} className="turn-arrow" />
      <path d={`M${arrow.x2} ${arrow.y} l-8 -5 v10 z`} className="turn-arrow-head" />
      {plate(d.after, "turn-plate turn-plate-under")}
    </svg>
  );
}

export function TurnPanel({ step }: { step: Step & { task: TurnStep } }) {
  const { project } = useApp();
  const dispatch = useDispatch();
  const sides = useStepSides();
  const task = step.task;
  const origin = originOf(project.base.origin);
  const side = sides.find((s) => s.stepId === step.id);
  // About X or Y by 180 is the turn over the panel has always drawn; any other turn is shown in the core's words alone, until its own panel.
  const over = overAbout(task);
  const said = turnSaid(task, side);
  const back = () => dispatch({ type: "setActiveStep", id: null });
  const remove = () => {
    dispatch({ type: "updateProject", update: (p) => ({ ...p, steps: withoutStep(p.steps, step.id) }) });
    back();
  };
  const design = project.design;
  const [width, height] = design ? [design.width * design.scale, design.height * design.scale] : [0, 0];
  // The side before and after, as the core numbers them; a turn that is suppressed turns nothing.
  const after = !step.suppressed && side && side.stretch > 0 ? side.side : null;
  const facts = turnFacts(origin, project.base.thickness);

  return (
    <aside className="panel" aria-label={`Turn over ${step.name}`}>
      <div className="panel-scroll">
        <section>
          <div className="editor-head">
            <button className="link" onClick={back}>
              ‹ All operations
            </button>
            <span className="tag turn-tag">
              <StepIcon type="turn" />
              Turn, by hand
            </span>
          </div>
          <label className="field">
            <span className="field-label">Name</span>
            <input type="text" value={step.name} onChange={(e) => dispatch({ type: "updateStep", id: step.id, update: (j) => ({ ...j, name: e.target.value }) })} />
          </label>
          {step.suppressed && (
            <p className="callout">
              Suppressed: the material is not turned for the steps below it.{" "}
              <button className="link" onClick={() => dispatch({ type: "updateProject", update: (p) => ({ ...p, steps: withSuppressed(p.steps, step.id, false) }) })}>
                Unsuppress
              </button>
            </p>
          )}
        </section>
        <section>
          <PictureChoice
            label="Turn the material over about"
            value={over ?? ""}
            onChange={(about) => about !== "" && dispatch({ type: "updateStep", id: step.id, update: (j) => turnedAbout(j, about) })}
            options={[
              { value: "y", label: "About Y", picture: <AboutPicture about="y" />, tip: "Left and right swap." },
              { value: "x", label: "About X", picture: <AboutPicture about="x" />, tip: "Front and back swap." },
            ]}
            hint={over === "y" ? "Left and right swap." : over === "x" ? "Front and back swap." : undefined}
          />
          {over && (
            <div className="turn-pic">
              <TurnPicture about={over} width={width} height={height} />
              <div className="turn-caps">
                <span>before{after !== null ? `: side ${after - 1} up` : ""}</span>
                <span>after{after !== null ? `: side ${after} up` : ""}</span>
              </div>
            </div>
          )}
          {said && <p className="derived">{said}</p>}
        </section>
        <section>
          <dl className="turn-facts">
            {facts.map((fact) => (
              <div key={fact.label} className="turn-fact">
                <dt>{fact.label}</dt>
                <dd>
                  {fact.text}
                  {fact.label === "Depths after it" && <HelpTip topic="turnDepths" />}
                  {fact.label === "Done" && <HelpTip topic="byHand" />}
                </dd>
              </div>
            ))}
          </dl>
          <div className="row end">
            <button className="danger" onClick={remove}>
              Delete step
            </button>
          </div>
        </section>
      </div>
    </aside>
  );
}
