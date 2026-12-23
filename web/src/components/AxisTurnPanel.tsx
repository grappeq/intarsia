// The panel of a turn on the 4th axis: the bar's section turned to the angle, the four quarter angles and the facts. The machine
// makes the turn inside a file, so there are no moves to a hand. A turn to where the bar lies already says so in the core's words.

import { useState } from "react";
import type { Step, TurnStep } from "../core/types";
import { sameLie } from "../model/lie";
import { lieOf } from "../model/lying";
import { coreAngle, isSlantAngle } from "../model/slant";
import { turnTo } from "../state/axis";
import { QUARTER_ANGLES, barAngle, lieOfAngle } from "../state/axisTurn";
import { axisFacts, sectionOf, SECTION, type SectionSizes } from "../state/axisTurnPanel";
import { withSuppressed, withoutStep } from "../state/model";
import { useApp, useDispatch } from "../state/store";
import { lieBefore, sizeNow } from "../state/turnPanel";
import { useAxisEdit, useMaterialHeld } from "../state/useMaterialHeld";
import { useStepSides } from "../state/useStepSides";
import { StepIcon } from "./icons";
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
  const side = sides.find((s) => s.stepId === step.id);
  const sideLie = side ? lieOf(side.rotation) : null;
  // The core's words are of the lie it was asked about: nothing is said of it until it has answered for this one.
  const told = side && sideLie && sameLie(sideLie, suppressed ? before : now) ? side : undefined;
  // A turn to where the bar lies already starts no side: the core's words say it lies as it lay.
  const stays = !suppressed && barAngle(project.steps, project.steps.findIndex((s) => s.id === step.id)) === to;
  const size = design && !isSlantAngle(to) ? sizeNow(told, now, stock) : null;
  const facts = axisFacts(to, bar, size, held?.tailstock ?? project.base.tailstock === true, suppressed);
  const swept = held?.sweptDiameter;
  const sizes: SectionSizes | null = swept ? { bar, width: stock[1], thickness: stock[2], swept } : null;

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
          <div className="field">
            <span className="field-label">Turn to</span>
            <div className="axis-angles" role="group" aria-label="Turn to">
              {QUARTER_ANGLES.map((angle) => (
                <button key={angle} className="chip axis-angle" aria-pressed={to === angle} onClick={() => setRefused(edit((p) => turnTo(p, step.id, angle)))}>
                  {angle}°
                </button>
              ))}
            </div>
          </div>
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
