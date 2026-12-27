// The reach of the open step's bit over the flat drawing of a bar on the 4th axis: a switch with the drawing's other view controls,
// bands across the bar where the bit cannot cut or cuts shallower, and the shapes refused where they lie. Every number is the core's
// (`reachAsked`).

import { useEffect, useMemo, useState } from "react";
import { core } from "../core/client";
import type { Design } from "../core/types";
import { upright, type Matrix } from "../model/asLies";
import { askReach, questionOf, type ReachAnswer, type ReachCore, type ReachQuestion } from "../state/reachAsked";
import { bandsOf, labelRows, toldFacts } from "../state/reachBands";
import { lastStepOpen, noteStepOpen, pickBit, pickedBit } from "../state/reachBit";
import { reachView, useReachSwitchedOn } from "../state/reachView";
import { stepToolIds } from "../state/model";
import { useApp } from "../state/store";
import { askBar, useBitKept } from "../state/useBarReach";
import { Tip } from "./HelpTip";
import "./reachBands.css";

/** How long a question is to stay the same before the core is asked, ms: not at each key of a number typed. */
const ASK_AFTER = 150;

const CORE: ReachCore = {
  cuts: (project, stepId) => core.call("stepCuts", project, stepId),
  reach: askBar,
};

export interface Reach {
  /** Whether the switch is offered at all: the material is on the 4th axis and the flat drawing is what is shown. */
  offered: boolean;
  on: boolean;
  /** The answer to the question as it stands now; null while there is none. */
  answer: ReachAnswer | null;
  /** The words in place of an answer. */
  words: string | null;
  /** The step's name, where the bands are of the step that was open before Edit. */
  stepName: string | null;
  tools: { id: string; name: string }[];
  tool: string | null;
  choose: (id: string) => void;
}

/**
 * The reach for the drawing. `flat`: the flat drawing is what is shown. While the drawing is edited no step is open, so the bands stay
 * of the one that was open when Edit was pressed: a shape is moved only there.
 */
export function useReach(flat: boolean): Reach {
  const { project, tools, activeStepId, arranging } = useApp();
  const shown = useReachSwitchedOn();
  const offered = flat && project.base.held === "axis";
  const on = offered && shown;
  // The step and the bit are the bar's picture's too.
  useBitKept();
  const open = arranging ? undefined : project.steps.find((step) => step.id === activeStepId);
  const openId = open?.id;
  useEffect(() => {
    if (open) noteStepOpen(project.id, open.id, stepToolIds(open));
    // A step is noted when it is opened, not at each change of it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [project.id, openId]);
  const stepId = arranging ? lastStepOpen(project.id) : activeStepId;
  const chosen = pickedBit(project.id);
  const asked = useMemo(() => (on ? questionOf(project, stepId, tools, chosen) : null), [on, project, stepId, tools, chosen]);
  const question = asked && "question" in asked ? asked.question : null;
  const [kept, setKept] = useState<{ question: ReachQuestion; answer: ReachAnswer } | null>(null);
  useEffect(() => {
    if (!question) return;
    let current = true;
    const timer = setTimeout(() => {
      void askReach(CORE, question).then((answer) => current && setKept({ question, answer }));
    }, ASK_AFTER);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [question]);
  return {
    offered,
    on,
    // Never an answer to another question than the one there is now.
    answer: kept && kept.question === question ? kept.answer : null,
    words: asked && "words" in asked ? asked.words : null,
    stepName: arranging && question ? question.step.name : null,
    tools: asked && "tools" in asked ? asked.tools.map(({ id, name }) => ({ id, name })) : [],
    tool: question?.tool.id ?? null,
    choose: (id) => pickBit(project.id, id),
  };
}

const HELP_TEXT =
  "Across the bar, where the bit's middle cannot go, or goes less deep than in the middle. \"to 6\": up to 6 mm deep there, below the top of the bar. The edge of the bit reaches half its width further than its middle. The outlined shapes are a first look: what holds is the step's own check when its file is made. A mark is taken from a shape's outer box, a drilling's from its hole, so a ring or a turned shape near a jaw may be marked though its file builds.";

/** The switch, with the drawing's other view controls. */
export function ReachSwitch({ reach }: { reach: Reach }) {
  if (!reach.offered) return null;
  return (
    <div className="reach-switch">
      <div className="picking-for" role="group" aria-label="Clearances">
        <span className="picking-for-label">Clearances</span>
        <span className="seg picking-for-segments">
          {[false, true].map((value) => (
            <button key={String(value)} type="button" aria-pressed={reach.on === value} onClick={() => reachView.set(value)}>
              {value ? "On" : "Off"}
            </button>
          ))}
        </span>
        {reach.on && reach.tools.length > 1 && (
          <select aria-label="Clearances of the bit" value={reach.tool ?? ""} onChange={(e) => reach.choose(e.target.value)}>
            {reach.tools.map((tool) => (
              <option key={tool.id} value={tool.id}>
                {tool.name}
              </option>
            ))}
          </select>
        )}
        {reach.on && reach.tools.length === 1 && <span className="reach-tool">{reach.tools[0].name}</span>}
        {reach.on && <Tip entry={{ title: "Clearances", text: HELP_TEXT }} />}
      </div>
    </div>
  );
}

/** Over the foot of the drawing, clear of the bands and their words: what is counted and what the open step's shapes meet. */
export function ReachTold({ reach }: { reach: Reach }) {
  const said = reach.answer?.said;
  const facts = reach.words !== null ? [reach.words] : reach.answer ? toldFacts(reach.answer.reach, reach.answer) : [];
  if (!reach.on || (facts.length === 0 && reach.stepName === null)) return null;
  return (
    <div className={`reach-told${said && (said.marked.length > 0 || said.whole) ? " bad" : ""}${said?.stopped ? " stopped" : ""}`} role="status">
      {reach.stepName !== null && <b>{reach.stepName}</b>}
      {facts.map((fact) => (
        <p key={fact}>
          {fact}
          {fact === said?.line && said.detail && said.detail !== fact && <Tip entry={{ title: "Why", text: said.detail }} />}
        </p>
      ))}
    </div>
  );
}

/**
 * The bands and the refused shapes, in the picture's own millimetres, Y down. `pixel`: how many of them a pixel of the screen shows.
 * `laid`: the picture's transform where it is shown as it lies. `pathOf`: the path of a shape as it is drawn. `changing`: something
 * is being dragged, and no shape is marked where it was.
 */
export function ReachBandsLayer(props: {
  reach: Reach;
  design: Design;
  pixel: number;
  laid: Matrix | null;
  pathOf: (shape: number) => string | undefined;
  changing: boolean;
}) {
  const { reach, design, pixel, laid, pathOf, changing } = props;
  const answer = reach.answer;
  if (!reach.on || !answer || !answer.reach) return null;
  const length = design.width * design.scale;
  const depth = design.height * design.scale;
  const bands = bandsOf(answer.reach.stretches, length);
  const rows = labelRows(bands, 6.5 * pixel, 6 * pixel);
  // Where the core refuses altogether no "to N" is to read as a go-ahead: the bands are dimmed and say nothing.
  const stopped = !!answer.said.stopped;
  return (
    <g className={`reach-bands${stopped ? " stopped" : ""}`} aria-hidden="true" pointerEvents="none">
      {bands.map((band, i) => {
        const x = (band.from + band.to) / 2;
        const y = (14 + 15 * (rows[i] ?? 0)) * pixel;
        return (
          <g key={i} className={`reach-band ${band.kind}`}>
            {band.kind !== "full" && <rect x={band.from} y={0} width={Math.max(0, band.to - band.from)} height={depth} />}
            {pixel > 0 && !stopped && band.label !== null && (
              <text x={x} y={y} textAnchor="middle" transform={upright(laid, [x, y])} style={{ fontSize: 11 * pixel, strokeWidth: 3 * pixel }}>
                {band.label}
              </text>
            )}
          </g>
        );
      })}
      {!changing &&
        answer.said.marked.map((id) => {
          const d = pathOf(id);
          // A light rim under the red, so that it shows on the fill of a selected shape too.
          return d === undefined ? null : (
            <g key={id}>
              <path className="reach-refused-rim" d={d} />
              <path className="reach-refused" d={d} />
            </g>
          );
        })}
    </g>
  );
}
