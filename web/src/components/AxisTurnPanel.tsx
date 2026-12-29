// The panel of a turn on the 4th axis: the bar's section turned to the angle; the angle typed, one of the four quarters or that which
// brings a face of a part up; and the facts. The machine
// makes the turn inside a file, so there are no moves to a hand. A turn to where the bar lies already says so in the core's words.

import { useEffect, useRef, useState } from "react";
import { core } from "../core/client";
import type { Step, TurnStep } from "../core/types";
import { coreAngle, isSlantAngle, saidOfStep } from "../model/slant";
import { turnTo } from "../state/axis";
import { bringAsk, faceClicks } from "../state/bringAsk";
import { turnSolidChoice, useTurnSolidShown, viewChoice } from "../state/solidView";
import { QUARTER_ANGLES, barAngle, lieOfAngle } from "../state/axisTurn";
import { axisFacts, sectionOf, sideOfTurn, SECTION, TURN_TO, TURN_TO_UNUSABLE, type SectionSizes } from "../state/axisTurnPanel";
import { withSuppressed, withoutStep } from "../state/model";
import { useApp, useDispatch } from "../state/store";
import { lieBefore, sizeNow } from "../state/turnPanel";
import { useAxisEdit, useMaterialHeld } from "../state/useMaterialHeld";
import { useStepSides } from "../state/useStepSides";
import { StepIcon } from "./icons";
import { NumberField } from "./NumberField";
import { NOT_TAKEN } from "./numberEntry";
import "./axisTurnPanel.css";

/** The bar seen from the free end: chuck behind, front on the left, tool above, the circle swept dotted. */
function SectionPicture({ sizes, angle }: { sizes: SectionSizes; angle: number }) {
  const s = sectionOf(sizes, angle);
  const { cx, cy, width, height } = SECTION;
  const points = (list: [number, number][]) => list.map((p) => p.join(",")).join(" ");
  return (
    <svg viewBox={`0 0 ${width} ${height}`} role="img" aria-label={`The bar's section seen from the free end, turned to ${angle}°`}>
      <circle className="axis-chuck" cx={cx} cy={cy} r={s.chuck} />
      <text x={cx} y={cy + 86} textAnchor="middle">
        chuck, behind
      </text>
      <circle className="axis-swept" cx={cx} cy={cy} r={s.swept} />
      {s.round ? (
        <>
          <circle className="axis-bar" cx={cx} cy={cy} r={s.round.r} />
          <circle className="axis-mark" cx={s.round.dot[0]} cy={s.round.dot[1]} r="4" />
        </>
      ) : (
        <>
          <polygon className="axis-bar" points={points(s.corners!)} />
          <line className="axis-face" x1={s.face![0][0]} y1={s.face![0][1]} x2={s.face![1][0]} y2={s.face![1][1]} />
        </>
      )}
      <circle className="axis-centre" cx={cx} cy={cy} r="2.5" />
      <rect className="axis-tool" x={cx - 4} y="2" width="8" height={s.toolBottom - 2} />
      <path className="axis-way" d={`M${cx + 104} ${cy + 20} a106 106 0 0 0 -22 -78`} />
      <path className="axis-way-head" d={`M${cx + 82} ${cy - 58} l10 1 l-5 8 z`} />
      <text x="8" y={cy + 4}>
        front
      </text>
      <text x={width - 8} y={cy + 4} textAnchor="end">
        back
      </text>
      <text x={cx + 12} y="12">
        tool
      </text>
    </svg>
  );
}

export function AxisTurnPanel({ step }: { step: Step & { task: TurnStep & { to: number } } }) {
  const { project } = useApp();
  const dispatch = useDispatch();
  const held = useMaterialHeld();
  const edit = useAxisEdit();
  const sides = useStepSides();
  const [refused, setRefused] = useState<string | null>(null);
  const to = coreAngle(step.task.to);
  const suppressed = step.suppressed === true;
  const bar = project.base.bar === "round" ? "round" : "rectangular";
  const design = project.design;
  const stock: [number, number, number] = design ? [design.width * design.scale, design.height * design.scale, project.base.thickness] : [0, 0, project.base.thickness];
  const before = lieBefore(project.steps, step.id);
  const now = lieOfAngle(to);
  const angleBefore = barAngle(project.steps, project.steps.findIndex((s) => s.id === step.id));
  // The core's words are of the angle it was asked about: nothing is said of it until it has answered for this one.
  const told = sideOfTurn(sides.find((s) => s.stepId === step.id), to, angleBefore, before, suppressed);
  // A turn to where the bar lies already starts no side: the core's words say it lies as it lay.
  const stays = !suppressed && angleBefore === to;
  // At a slant the size is the core's or none.
  const size = !design ? null : isSlantAngle(to) ? saidOfStep(told).size : sizeNow(told, now, stock);
  const facts = axisFacts(to, bar, size, suppressed);
  const swept = held?.sweptDiameter;
  const sizes: SectionSizes | null = swept ? { bar, width: stock[1], thickness: stock[2], swept } : null;

  // What was typed is no angle: said by the field for as long as the angle it left stands.
  const [unusable, setUnusable] = useState<number | null>(null);
  // The field is made anew after a typed angle, so that one the core keeps as another number (359.9999 is 0) shows as it is kept.
  const [typed, setTyped] = useState(0);
  const clicks = useRef<ReturnType<typeof faceClicks> | null>(null);
  const turn = (angle: number): string | null => {
    // An angle typed or chosen is newer than any face still being asked about.
    clicks.current?.drop();
    setWarned(null);
    setUnusable(null);
    const no = edit((p) => turnTo(p, step.id, angle));
    setRefused(no);
    return no;
  };
  // A face no turn brings up: the core's line, kept for as long as the angle it left stands.
  const [warned, setWarned] = useState<{ text: string; at: number } | null>(null);
  // While the panel is open every face clicked in 3D sets the angle, with nothing to press first. The project and the angle are read
  // as they are at the click, not as they were when the panel opened.
  const current = useRef({ steps: project.steps, to, turn });
  current.current = { steps: project.steps, to, turn };
  useEffect(() => {
    const mine = faceClicks(
      step.id,
      () => current.current.steps,
      (angle, way) => core.call("angleBringingUp", angle, way),
      (answer) => {
        setRefused(null);
        setWarned(null);
        if ("warn" in answer) setWarned({ text: answer.warn, at: current.current.to });
        else current.current.turn(answer.angle);
      },
    );
    clicks.current = mine;
    bringAsk.ask(step.id, mine.take);
    return () => {
      mine.drop();
      bringAsk.stop();
    };
  }, [step.id]);
  const hasModels = (design?.models?.length ?? 0) > 0;
  const shows3d = useTurnSolidShown(step.id, hasModels);
  const showIn3d = () => {
    turnSolidChoice.set(step.id, true);
    // As the view's own switch does: 3D stays when the step is left.
    viewChoice.set(project.id, { pick: true });
  };

  const back = () => dispatch({ type: "setActiveStep", id: null });
  const remove = () => {
    dispatch({ type: "updateProject", update: (p) => ({ ...p, steps: withoutStep(p.steps, step.id) }) });
    back();
  };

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
              Turn, on the 4th axis
            </span>
          </div>
          <label className="field">
            <span className="field-label">Name</span>
            <input type="text" value={step.name} onChange={(e) => dispatch({ type: "updateStep", id: step.id, update: (j) => ({ ...j, name: e.target.value }) })} />
          </label>
          {suppressed && (
            <p className="callout">
              Suppressed: the material is not turned for the steps below it. This is where it would take it.{" "}
              <button className="link" onClick={() => dispatch({ type: "updateProject", update: (p) => ({ ...p, steps: withSuppressed(p.steps, step.id, false) }) })}>
                Unsuppress
              </button>
            </p>
          )}
        </section>
        <section>
          {sizes && (
            <div className="axis-pic">
              <SectionPicture sizes={sizes} angle={to} />
            </div>
          )}
          <div className="axis-turn-to">
            <NumberField
              key={typed}
              label="Turn to"
              unit="°"
              value={to}
              {...TURN_TO}
              deferred
              onUnusable={() => setUnusable(to)}
              onChange={(angle) => {
                if (angle === undefined || turn(angle)) return NOT_TAKEN;
                if (angle !== coreAngle(angle)) setTyped((n) => n + 1);
                return undefined;
              }}
            />
            <div className="field">
              <span className="field-label">Or</span>
              <div className="axis-angles" role="group" aria-label="Quarter angles">
                {QUARTER_ANGLES.map((angle) => (
                  <button key={angle} className="chip axis-angle" aria-pressed={to === angle} onClick={() => turn(angle)}>
                    {angle}°
                  </button>
                ))}
              </div>
            </div>
          </div>
          {hasModels && (
            <div className="field">
              <span className="field-label">Bring a face up</span>
              {shows3d ? (
                <span className="derived">Click a face of the part in 3D.</span>
              ) : (
                <button type="button" className="link axis-show" onClick={showIn3d}>
                  Show in 3D
                </button>
              )}
            </div>
          )}
          {unusable === to && (
            <p className="callout warn" role="status">
              {TURN_TO_UNUSABLE}
            </p>
          )}
          {warned && warned.at === to && (
            <p className="callout warn" role="status">
              {warned.text}
            </p>
          )}
          {refused && <p className="callout error">{refused}</p>}
          {stays && told?.ends && <p className="derived turn-says">{told.ends}</p>}
        </section>
        <section>
          <dl className="turn-facts">
            {facts.map((fact) => (
              <div key={fact.label} className="turn-fact">
                <dt>{fact.label}</dt>
                <dd>{fact.text}</dd>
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
