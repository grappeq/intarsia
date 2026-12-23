// The panel of a turn: the material drawn as it will lie, with an arrow for each quarter turn from how it lies now. A click on an arrow
// turns the picture and sets the step's turn to the fewest moves that make the new lie. The words, where the material ends up and the
// moves in order, are the core's own; what the page works out is the picture and the numbers.

import { useEffect, useRef, useState } from "react";
import type { Step, TurnStep } from "../core/types";
import { ARROW_MOVES, sameLie, type Arrow, type Rot } from "../model/lie";
import { lieOf } from "../model/lying";
import { ARROWS, markShown, pictureOf, pointsText, swung, SWING_MS, VIEW, type Mat } from "../model/turnPicture";
import { useApp, useDispatch } from "../state/store";
import { originOf } from "../state/origin";
import { withSuppressed, withoutStep } from "../state/model";
import { arrowFields, asItLayFields, endsLine, fieldsOf, lieBefore, lieWouldBe, movesWords, panelFacts, sizeNow, visitAfter, withFields, type Visit } from "../state/turnPanel";
import { useStepSides } from "../state/useStepSides";
import { setLiveSwing } from "../state/turnSwingLive";
import { planSwing, queued, type Swing, type Tail } from "../state/turnSwing";
import { StepIcon } from "./icons";
import { HelpTip } from "./HelpTip";
import { isAxisTurn } from "../state/axisTurn";
import { AxisTurnPanel } from "./AxisTurnPanel";

/** The material as it lies, with the six arrows round it. `rotation` may be a lie or one in the middle of a turn. */
function TurnPicture({ rotation, stock, press }: { rotation: Mat; stock: [number, number, number]; press: (arrow: Arrow) => void }) {
  const faces = pictureOf(rotation, stock);
  return (
    <svg viewBox={`0 0 ${VIEW.w} ${VIEW.h}`} role="group" aria-label="The material as it will lie, with arrows to turn it">
      <defs>
        <marker id="turn-head" viewBox="0 0 10 10" refX="5" refY="5" markerWidth="5" markerHeight="5" orient="auto-start-reverse">
          <path d="M0 0 L10 5 L0 10 z" className="turn-head-fill" />
        </marker>
      </defs>
      <ellipse className="turn-ground" cx={VIEW.cx} cy={VIEW.cy + 70} rx="95" ry="14" />
      {faces.map((f) => (
        <g key={f.face} aria-hidden="true">
          <polygon className="turn-face" data-face={f.face} points={pointsText(f)} />
          {markShown(f) && (
            <text className="turn-mark" data-face={f.face} x={f.centre[0].toFixed(1)} y={(f.centre[1] + 4).toFixed(1)}>
              {f.mark}
            </text>
          )}
        </g>
      ))}
      {ARROWS.map((a) => (
        <g
          key={a.arrow}
          className="turn-arrow"
          role="button"
          tabIndex={0}
          aria-label={a.name}
          onClick={() => press(a.arrow)}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              press(a.arrow);
            }
          }}
        >
          <path d={a.path} className="turn-hit" />
          <path d={a.path} className="turn-arc" markerEnd="url(#turn-head)" />
          <text x={a.label.x} y={a.label.y} textAnchor={a.label.anchor}>
            {a.text}
          </text>
        </g>
      ))}
    </svg>
  );
}

export function TurnPanel({ step }: { step: Step & { task: TurnStep } }) {
  // A turn on the 4th axis is made by the machine, to an angle: its panel is another.
  const task = step.task;
  return isAxisTurn(task) ? <AxisTurnPanel step={{ ...step, task }} /> : <HandTurnPanel step={step} />;
}

function HandTurnPanel({ step }: { step: Step & { task: TurnStep } }) {
  const { project } = useApp();
  const dispatch = useDispatch();
  const sides = useStepSides();
  const origin = originOf(project.base.origin);
  const side = sides.find((s) => s.stepId === step.id);
  const design = project.design;
  const stock: [number, number, number] = design ? [design.width * design.scale, design.height * design.scale, project.base.thickness] : [0, 0, project.base.thickness];
  // How it lies before this step and after it, worked out here from the turns above, so that the picture is right the moment a click is made.
  const before = lieBefore(project.steps, step.id);
  // A suppressed turn is drawn where it would take the material: the words beside it are of that too.
  const now = lieWouldBe(before, step);
  // The core's words are of the lie it was asked about: until it has answered for this one, nothing is said, and nothing is guessed.
  const sideLie = side ? lieOf(side.rotation) : null;
  const told = side && sideLie && sameLie(sideLie, step.suppressed ? before : now) ? side : undefined;
  const ends = endsLine(told);
  const moves = told?.moves ? movesWords(told) : null;

  const [visit, setVisit] = useState<Visit>([]);
  const [swing, setSwing] = useState<{ from: Rot; arrow: Arrow; t: number } | null>(null);
  // The arrows clicked and not yet swung: a click made while the picture swings waits its turn, and none is lost.
  const queue = useRef<Swing[]>([]);
  const tail = useRef<Tail>(null);
  const running = useRef(false);
  const frame = useRef(0);
  const timer = useRef(0);
  const write = (fields: ReturnType<typeof arrowFields>) => dispatch({ type: "updateStep", id: step.id, update: (j) => withFields(j, fields) });
  // The latest `write`, for what is still waiting when the panel closes.
  const latest = useRef(write);
  latest.current = write;
  useEffect(
    () => () => {
      cancelAnimationFrame(frame.current);
      clearTimeout(timer.current);
      // Arrows still waiting are written, so that none of the clicks is lost.
      const last = queue.current[queue.current.length - 1];
      queue.current = [];
      running.current = false;
      if (last) latest.current(last.fields);
      setLiveSwing(null);
    },
    [],
  );

  const swingNext = () => {
    const item = queue.current[0];
    if (!item) {
      running.current = false;
      tail.current = null;
      setSwing(null);
      setLiveSwing(null);
      return;
    }
    running.current = true;
    let done = false;
    const finish = () => {
      if (done) return;
      done = true;
      cancelAnimationFrame(frame.current);
      clearTimeout(timer.current);
      queue.current.shift();
      setVisit((v) => visitAfter(v, item.was));
      write(item.fields);
      swingNext();
    };
    if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) return finish();
    const began = performance.now();
    const tick = () => {
      const t = Math.min(1, (performance.now() - began) / SWING_MS);
      setSwing({ from: item.from, arrow: item.arrow, t });
      setLiveSwing({ from: item.from, arrow: item.arrow, t });
      if (t < 1) frame.current = requestAnimationFrame(tick);
    };
    setSwing({ from: item.from, arrow: item.arrow, t: 0 });
    setLiveSwing({ from: item.from, arrow: item.arrow, t: 0 });
    frame.current = requestAnimationFrame(tick);
    // The swing ends in its quarter of a second even where frames come slowly or not at all.
    timer.current = window.setTimeout(finish, SWING_MS);
  };
  const press = (arrow: Arrow) => {
    const planned = planSwing(tail.current, before, now, fieldsOf(step.task), arrow);
    tail.current = planned.tail;
    queue.current = queued(queue.current, planned.swing);
    if (!running.current) swingNext();
  };
  const idle = swing === null && !running.current;
  const undo = () => {
    if (!idle || visit.length === 0) return;
    write(visit[visit.length - 1]);
    setVisit(visit.slice(0, -1));
  };
  const asItLay = () => {
    if (!idle) return;
    setVisit((v) => visitAfter(v, fieldsOf(step.task)));
    write(asItLayFields());
  };

  const back = () => dispatch({ type: "setActiveStep", id: null });
  const remove = () => {
    dispatch({ type: "updateProject", update: (p) => ({ ...p, steps: withoutStep(p.steps, step.id) }) });
    back();
  };
  const facts = panelFacts(origin, sizeNow(told, now, stock), now, step.suppressed === true);
  const shown: Mat = swing ? swung(swing.from, ARROW_MOVES[swing.arrow], swing.t) : now;

  return (
    <aside className="panel" aria-label={`Turn step ${step.name}`}>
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
              Suppressed: the material is not turned for the steps below it. This is where it would take it.{" "}
              <button className="link" onClick={() => dispatch({ type: "updateProject", update: (p) => ({ ...p, steps: withSuppressed(p.steps, step.id, false) }) })}>
                Unsuppress
              </button>
            </p>
          )}
        </section>
        <section>
          <div className="turn-pic">
            <TurnPicture rotation={shown} stock={stock} press={press} />
          </div>
          <div className="turn-visit">
            <button className="link" onClick={undo} disabled={visit.length === 0 || swing !== null}>
              Undo
            </button>
            <button className="link" onClick={asItLay} disabled={swing !== null}>
              As it lay
            </button>
          </div>
          {ends && <p className="derived turn-says">{ends}</p>}
          {moves !== null && (
            <>
              <div className="turn-lab">At the machine</div>
              <ol className="turn-moves">
                {moves.length > 0 ? moves.map((words, i) => <li key={i}>{words}</li>) : <li className="muted">No move: it lies as it lay.</li>}
              </ol>
            </>
          )}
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
