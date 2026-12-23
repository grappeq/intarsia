// The panel of a thread step: the thread (from a table, or typed), the cut (a section through the hole, how far, where it starts,
// the drilled hole), and the tool's passes with what they come to. What needs the thread's standard is asked of the core.

import { useEffect, useState } from "react";
import { core } from "../core/client";
import type { Hand, Step, ThreadAsk, ThreadNumbers, ThreadOp, ThreadStandard, Tool } from "../core/types";
import { cutRow, fmt, resolveTool, stepMaterial, stepSetup } from "../state/model";
import { stockThrough } from "../state/axisWords";
import { useApp } from "../state/store";
import { answerFor, passesOf, partHoles, tiedCaption, tiedHoles, tiedSample, tiedTask, withThreadPicked, STANDARDS, THREAD_LIMITS, circleOf, holeOf, lineNear, passRows, sizeFacts, tableLines, threadAsk, threadFactLines, threadFits, threadLine, threadSection, threadProblemsFor, threadWarnings, usualDrill } from "../model/threads";
import { useStepThickness } from "../state/useStepThickness";
import type { KnownCuts } from "./ModelCuts";
import { NumberField } from "./NumberField";
import { HelpTip } from "./HelpTip";
import { ThreadDiagram, type ThreadHot } from "./ThreadDiagram";

/** What the core says of a thread and a tool, asked again when they change; nothing shows while a new answer is on its way. */
export function useThreadNumbers(ask: ThreadAsk | null): ThreadNumbers | null {
  const key = ask === null ? "" : JSON.stringify(ask);
  const [answer, setAnswer] = useState<{ key: string; numbers: ThreadNumbers | null }>({ key: "", numbers: null });
  const setGot = (numbers: ThreadNumbers | null) => setAnswer({ key, numbers });
  useEffect(() => {
    if (key === "") return;
    let stale = false;
    core.call("threadNumbers", JSON.parse(key) as ThreadAsk).then(
      (next) => !stale && setGot(next),
      () => !stale && setGot(null),
    );
    return () => {
      stale = true;
    };
  }, [key]);
  // An answer to an earlier question is not shown as this one's: nothing shows until the answer to this one is there.
  return answerFor(key, answer);
}

/** Everything the thread step's three sections show: its tool and the row it runs, and the core's numbers. Nothing for any other step. */
export function useThreadView(step: Step, known: KnownCuts) {
  const { project, tools } = useApp();
  const stepThickness = useStepThickness(step);
  const own = step.task.type === "thread" ? step.task : null;
  const tied = own?.fromModel !== undefined;
  // A tied thread has the part's holes, each with the start and end the part gives it where the core has said them.
  const cuts = tied && known.answer && "cuts" in known.answer ? known.answer.cuts : null;
  const holes = tied ? tiedHoles(step.regionIds, project.design, cuts) : [];
  // The first is what the facts and the picture are for: its own numbers where known, else a sample length drawn without a reach.
  const first = holes[0];
  const real = own && first ? tiedTask(own, first) : null;
  const task = own && tied ? (real ?? tiedSample(own, partHoles(step.regionIds, project.design))) : own;
  const tool = task ? resolveTool(task.toolId, tools, project) : undefined;
  const profile = tool ? step.rowProfiles?.[tool.id] : undefined;
  const row = tool ? cutRow(tool, stepMaterial(step, project), profile) : undefined;
  const feed = row && tool ? (step.cutOverrides?.[tool.id]?.feed ?? row.feed) : undefined;
  const ask = task && threadFits(task.diameter, task.pitch) ? threadAsk(task, tool, row && feed !== undefined ? { passes: row.passes, feed } : undefined) : null;
  const numbers = useThreadNumbers(ask);
  return { task, tied, holes, sampled: tied && real === null, tool, row, numbers, setup: stepSetup(step, project), thickness: stepThickness, through: stockThrough(project, stepThickness), roundBar: project.base.held === "axis" && project.base.bar === "round" };
}

export type ThreadView = ReturnType<typeof useThreadView>;

/** A pair of buttons, one pressed. */
function Pair<T extends string>({ label, value, options, onChange }: { label: string; value: T; options: { value: T; label: string }[]; onChange: (value: T) => void }) {
  return (
    <div className="seg" role="group" aria-label={label}>
      {options.map((option) => (
        <button key={option.value} type="button" aria-pressed={option.value === value} onClick={() => onChange(option.value)}>
          {option.label}
        </button>
      ))}
    </div>
  );
}

/** The thread: from a table or typed, its hand, and what follows from it. */
export function ThreadPick({ task, numbers, tools, onChange }: { task: ThreadOp; numbers: ThreadNumbers | null; tools: Tool[]; onChange: (change: Partial<ThreadOp>) => void }) {
  const found = threadLine(task.diameter, task.pitch);
  const [typed, setTyped] = useState(found === null);
  const byHand = typed || found === null;
  const standard: ThreadStandard = found?.standard ?? STANDARDS[0].standard;
  // A new thread is drilled with its usual drill, and cut with the mill sold for it where the list has one.
  const pick = (diameter: number, pitch: number) => onChange(withThreadPicked(task, tools, diameter, pitch));
  const choose = (next: ThreadStandard) => {
    const line = lineNear(next, task.diameter);
    if (line) pick(line.diameter, line.pitch);
  };
  const facts = numbers ? threadFactLines(numbers.thread, numbers.hole, task.diameter) : null;
  return (
    <>
      <Pair
        label="Where the thread comes from"
        value={byHand ? "typed" : "table"}
        options={[
          { value: "table", label: "From the table" },
          { value: "typed", label: "Typed" },
        ]}
        onChange={(way) => {
          setTyped(way === "typed");
          if (way === "table" && found === null) {
            const line = lineNear("metricCoarse", task.diameter);
            if (line) pick(line.diameter, line.pitch);
          }
        }}
      />
      {byHand ? (
        <div className="row">
          <NumberField label="Diameter" unit="mm" min={THREAD_LIMITS.diameter[0]} max={THREAD_LIMITS.diameter[1]} value={task.diameter} onChange={(v) => v !== undefined && onChange(withThreadPicked(task, tools, v, task.pitch))} />
          <NumberField label="Pitch" unit="mm" min={THREAD_LIMITS.pitch[0]} max={THREAD_LIMITS.pitch[1]} value={task.pitch} onChange={(v) => v !== undefined && onChange(withThreadPicked(task, tools, task.diameter, v))} />
        </div>
      ) : (
        <div className="row">
          <label className="field">
            <span className="field-label">Standard</span>
            <select value={standard} onChange={(e) => choose(e.target.value as ThreadStandard)}>
              {STANDARDS.map((s) => (
                <option key={s.standard} value={s.standard}>
                  {s.label}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span className="field-label">Size</span>
            <select
              value={found?.line.name ?? ""}
              onChange={(e) => {
                const line = tableLines(standard).find((l) => l.name === e.target.value);
                if (line) pick(line.diameter, line.pitch);
              }}
            >
              {tableLines(standard).map((l) => (
                <option key={l.name} value={l.name}>
                  {l.name}
                </option>
              ))}
            </select>
          </label>
        </div>
      )}
      {byHand && task.pitch >= task.diameter / 2 && <p className="hint warn">The pitch has to be under half the diameter.</p>}
      <span className="field-label">Hand</span>
      <Pair<Hand>
        label="Hand"
        value={task.hand}
        options={[
          { value: "right", label: "Right" },
          { value: "left", label: "Left" },
        ]}
        onChange={(hand) => onChange({ hand })}
      />
      {facts && (
        <div className="thread-facts">
          {facts.map((f) => (
            <div key={f.label} className="fact">
              <b>{f.value}</b>
              <span>{f.label}</span>
            </div>
          ))}
        </div>
      )}
      {byHand && numbers && !numbers.thread.fromTable && <p className="hint">No line of the table has this thread.</p>}
    </>
  );
}

/** The cut: the section through the hole, how far the thread goes, where it starts, the drilled hole, and what keeps the tool out. */
export function ThreadCut({ view, onChange }: { view: ThreadView; onChange: (change: Partial<ThreadOp>) => void }) {
  const { task, tool, numbers, setup, thickness, through } = view;
  const [hot, setHot] = useState<ThreadHot>(null);
  if (!task) return null;
  const mark = (which: ThreadHot) => (focused: boolean) => setHot(focused ? which : null);
  const circle = circleOf(numbers?.cutter);
  const section = threadSection({
    diameter: task.diameter,
    pitch: task.pitch,
    hole: holeOf(task),
    start: task.startDepth,
    length: task.depth,
    thickness,
    throughCut: setup.throughCut,
    tool: tool ? { diameter: tool.diameter, reach: view.sampled ? undefined : (tool.shoulderLength ?? tool.fluteLength), shank: tool.shankDiameter, neck: tool.neckDiameter, tipFlat: tool.tipFlat } : undefined,
    circle: circle?.circle.radius,
    reaches: circle?.passes.filter((p) => !p.again).map((p) => p.reach),
  });
  // Each of a tied step's holes is its own width, start and end: what keeps the tool out is said for each, once.
  const problems = tool ? threadProblemsFor(task, tool, thickness, setup.throughCut, numbers, view.tied ? view.holes : null, view.roundBar) : [];
  const warnings = view.holes.length > 1 ? [] : threadWarnings(task, tool, numbers);
  const past = !view.tied && task.depth !== null && task.startDepth + task.depth >= thickness;
  const blocked = problems.length > 0 || (!view.sampled && task.startDepth >= Math.min(section.bottom, thickness));
  const usual = usualDrill(task.diameter, task.pitch);
  return (
    <>
      <ThreadDiagram section={section} name={numbers?.thread.name ?? ""} toolName={tool?.name} start={task.startDepth} hot={hot} blocked={blocked} />
      {view.tied && <p className="hint">{tiedCaption(view.holes.map((h) => h.width))}</p>}
      {!view.tied && (<>
      <div className="check-row">
        <label className="check">
          <input type="checkbox" checked={task.depth === null} onChange={(e) => onChange({ depth: e.target.checked ? null : Math.max(1, Math.min(5, (thickness - task.startDepth) / 2)) })} />
          Right through the stock
        </label>
        <HelpTip topic="throughCut" />
      </div>
      <div className="row">
        {task.depth !== null && <NumberField label="Thread length" unit="mm" min={0.01} value={task.depth} onChange={(v) => v !== undefined && onChange({ depth: v })} onFocusChange={mark("length")} />}
        <NumberField label="Start depth" unit="mm" min={0} value={task.startDepth} help="threadStart" onChange={(v) => v !== undefined && onChange({ startDepth: v })} onFocusChange={mark("start")} />
        {task.depth === null && <span />}
      </div>
      <NumberField
        label="Drilled hole"
        unit="mm"
        min={0.1}
        help="threadHole"
        value={holeOf(task)}
        hint={task.hole === null ? "The usual drill" : `The usual drill is ${fmt(usual)} mm`}
        onChange={(v) => v !== undefined && onChange({ hole: Math.abs(v - usual) < 1e-9 ? null : v })}
        onFocusChange={mark("hole")}
      />
      </>)}
      <div className="check-row">
        <label className="check">
          <input type="checkbox" checked={task.holesThere} onChange={(e) => onChange({ holesThere: e.target.checked })} />
          The holes are already there
        </label>
        <HelpTip topic="threadHolesThere" />
      </div>
      {task.holesThere && <span className="hint">Made outside the app: the stock is not asked for them.</span>}
      {past && <p className="hint warn">{fmt(Math.round((task.startDepth + task.depth!) * 100) / 100)} mm deep, and {through}. To cut right through, choose "Right through the stock".</p>}
      {problems.map((p) => (
        <p key={p} className="hint warn">
          {p}
        </p>
      ))}
      {problems.length === 0 &&
        warnings.map((w) => (
          <p key={w} className="hint warn">
            {w}
          </p>
        ))}
    </>
  );
}

/** What a thread mill makes of the thread: how many passes, the fit, the last pass twice, the passes in a table and the facts of the cutter's size. */
export function ThreadPasses({ view, onChange }: { view: ThreadView; onChange: (change: Partial<ThreadOp>) => void }) {
  const { task, tool, row, numbers } = view;
  if (!task) return null;
  const cut = circleOf(numbers?.cutter);
  return (
    <>
      <div className="row">
        <NumberField
          label="Passes"
          whole
          optional
          min={THREAD_LIMITS.passes[0]}
          max={THREAD_LIMITS.passes[1]}
          help="threadPasses"
          value={task.passes ?? undefined}
          placeholder={String(passesOf({ passes: null }, row))}
          hint={task.passes === null ? "The tool's row" : undefined}
          onChange={(v) => onChange({ passes: v ?? null })}
        />
        <NumberField label="Looser by" unit="mm" min={THREAD_LIMITS.looser[0]} max={THREAD_LIMITS.looser[1]} help="threadLooser" value={task.looser} onChange={(v) => v !== undefined && onChange({ looser: v })} />
      </div>
      <div className="check-row">
        <label className="check">
          <input type="checkbox" checked={task.spring} onChange={(e) => onChange({ spring: e.target.checked })} />
          Last pass twice
        </label>
        <HelpTip topic="threadSpring" />
      </div>
      {cut && (
        <>
          <div className="pass-wrap">
            <table className="pass-table">
              <thead>
                <tr>
                  <th>Pass</th>
                  <th>Out to</th>
                  <th>Centre's circle</th>
                  <th>Centre feed</th>
                </tr>
              </thead>
              <tbody>
                {passRows(cut.passes).map((r, i) => (
                  <tr key={i}>
                    <td>{r.pass}</td>
                    <td>{r.out}</td>
                    <td>{r.circle}</td>
                    <td>{r.feed}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <dl className="thread-sizes">
            {sizeFacts(cut.circle, tool?.tipFlat !== undefined).map((f) => (
              <div key={f.label}>
                <dt>{f.label}</dt>
                <dd>{f.value}</dd>
              </div>
            ))}
          </dl>
        </>
      )}
    </>
  );
}
