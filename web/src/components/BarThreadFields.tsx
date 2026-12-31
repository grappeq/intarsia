// The panel of a thread on the bar: under its choice of part the bar with its pegs and the stretch, the pegs and drawn threads to
// choose from, the thread by its numbers or as drawn, its teeth with the V cutter, and the fit; after the cutter the last pass, the
// ridge and what the core says of the step. What it shares with the thread in a hole is in ThreadSize.tsx.

import { useEffect, useRef } from "react";
import type { BarThreadStep, Built } from "../core/types";
import type { TurnedOutline } from "../core/turnedOutline";
import { BAR_RIDGE, BAR_STARTS, BAR_THINNER, drawnFacts, drawnThreadOf, factLines, pickRows, typedThreadEnd, withThreadEnd } from "../model/barThread";
import { askedStep, drawnTeeth, radiusAt, scrolledTo, typedTeeth } from "../model/barView";
import { RANGES, VIEW, type Frame } from "../model/turningPanel";
import type { BarView } from "../model/useBarView";
import { formatMinutes } from "./fileStatus";
import { BarTeeth } from "./BarTeeth";
import { NumberField } from "./NumberField";
import { NOT_TAKEN } from "./numberEntry";
import { ShowIn3d, useAsked3d } from "./pickedIn3d";
import { barPointed, useBarPointed } from "../state/barPointed";
import { useApp } from "../state/store";
import { LastPassTwice, Pair, ThreadSize, useThreadTyped } from "./ThreadSize";
import { ProfilePicture } from "./TurningPictures";
import "./barThread.css";

type Change = (change: Partial<BarThreadStep>) => void;

const hundredth = (n: number) => Math.round(n * 100) / 100;

export function BarThreadFields({ task, outline, view, onChange }: { task: BarThreadStep; outline: TurnedOutline | null; view: BarView; onChange: Change }) {
  const { list, pegs, refused, tool, facts } = view;
  const typing = useThreadTyped(task.diameter, task.pitch);
  const at = list ? drawnThreadOf(list, task.drawn) : -1;
  const thread = at >= 0 ? list!.threads[at] : null;
  const drawn = task.drawn !== undefined;
  const rows = pickRows(task, list, pegs);
  // The chosen row is kept in sight of the list, which scrolls.
  const picks = useRef<HTMLDivElement>(null);
  const chosen = rows.find((row) => row.on)?.key;
  // The part is clicked in 3D while the panel is open; a place pointed at there lights its row, and the row its place.
  const { activeStepId } = useApp();
  useAsked3d(activeStepId);
  useEffect(() => () => barPointed.set(null), [activeStepId]);
  const pointed = useBarPointed();
  const hot = pointed?.from === "view" ? pointed.key : null;
  useEffect(() => {
    const box = picks.current;
    const on = box?.querySelector<HTMLElement>('[aria-pressed="true"]');
    if (box && on) box.scrollTop = scrolledTo(box.scrollTop, box.clientHeight, on.offsetTop, on.offsetHeight);
  }, [chosen]);

  const typed = (which: "from" | "to") => (value: number | undefined) => {
    const next = typedThreadEnd(task, which, value);
    if (next === false) return NOT_TAKEN;
    onChange(next);
  };
  const end = (which: "from" | "to") => (
    <NumberField deferred optional label={which === "from" ? "From" : "To"} unit="mm" min={RANGES.stretch[0]} max={RANGES.stretch[1]} value={task[which] === undefined ? undefined : hundredth(task[which]!)} placeholder="" onChange={typed(which)} />
  );

  // The pegs of the part, and the drawn thread with its hatching, over the outline.
  const over = (frame: Frame) =>
    outline && (
      <g>
        {pegs.map((peg, i) => {
          const high = frame.out(peg.across / 2);
          const on = !drawn && task.from !== undefined && task.to !== undefined && task.from >= peg.from - 0.01 && task.to <= peg.to + 0.01;
          return <rect key={i} className={on ? "bar-peg on" : "bar-peg"} x={frame.x(outline.low + peg.from)} y={VIEW.middle - high} width={Math.max(1, frame.x(outline.low + peg.to) - frame.x(outline.low + peg.from))} height={2 * high} />;
        })}
        {thread &&
          Array.from({ length: Math.min(60, Math.max(1, Math.floor((thread.to - thread.from) / thread.pitch))) }, (_, i) => {
            const x = frame.x(outline.low + thread.from + thread.pitch * (i + 0.25));
            const half = frame.x(outline.low + thread.pitch) - frame.x(outline.low);
            const high = frame.out(thread.crest / 2);
            return <path key={i} className="bar-turn" d={`M${x} ${VIEW.middle + high}L${x + half / 2} ${VIEW.middle - high}`} />;
          })}
      </g>
    );

  const asked = facts.told && askedStep(facts.told.question.ask.project, facts.told.question.ask.stepId);
  const answer = facts.told && "facts" in facts.told.answer ? facts.told.answer.facts : null;
  const teeth = !outline ? null : thread ? drawnTeeth(thread, outline, tool, answer?.v?.down) : !drawn && answer && asked ? typedTeeth(answer, asked, outline, tool) : null;

  return (
    <div className="bar-thread">
      {outline && (
        <ProfilePicture
          outline={outline}
          task={thread ? { from: thread.from, to: thread.to } : { from: task.from, to: task.to }}
          left={undefined}
          noHandles={drawn}
          put={withThreadEnd}
          over={over}
          onChange={onChange}
        />
      )}
      {!drawn && (
        <div className="row">
          {end("from")}
          {end("to")}
        </div>
      )}
      <span className="field-label">Thread</span>
      {rows.length > 0 && (
        <div ref={picks} className="bar-picks" role="group" aria-label="The part's pegs and threads">
          {rows.map((row) => (
            <button key={row.key} type="button" className={row.key === hot ? "bar-pick hot" : "bar-pick"} aria-pressed={row.on} onClick={() => !row.on && onChange(row.change)} onPointerEnter={() => barPointed.set({ key: row.key, from: "row" })} onPointerLeave={() => barPointed.set(null)}>
              <strong>{row.title}</strong>
              <small>{row.detail}</small>
            </button>
          ))}
        </div>
      )}
      <ShowIn3d stepId={activeStepId} />
      {refused && <p className="hint warn">{refused}</p>}
      {!refused && !view.known && <p className="hint">Looking for pegs and threads…</p>}
      {thread && (
        <div className="thread-facts">
          {drawnFacts(thread).map((f) => (
            <div key={f.label} className="fact">
              <b>{f.value}</b>
              <span>{f.label}</span>
            </div>
          ))}
        </div>
      )}
      {!drawn && (
        <>
          <ThreadSize diameter={task.diameter} pitch={task.pitch} hand={task.hand} typing={typing} pick={(diameter, pitch) => onChange({ diameter, pitch })} onHand={(hand) => onChange({ hand })} />
          <NumberField label="Starts" whole min={BAR_STARTS[0]} max={BAR_STARTS[1]} help="barStarts" value={task.starts} onChange={(v) => v !== undefined && onChange({ starts: v })} />
        </>
      )}
      {teeth && (
        <div className={!drawn && facts.working ? "bar-stale" : undefined}>
          <BarTeeth teeth={teeth} />
        </div>
      )}
      {!drawn && (
        <>
          <span className="field-label">Fit</span>
          <Pair
            label="Fit"
            value={task.fit}
            options={[
              { value: "as_bought", label: "As a bought screw" },
              { value: "exact", label: "Exact" },
            ]}
            onChange={(fit) => onChange({ fit })}
          />
        </>
      )}
      <NumberField label="Thinner by" unit="mm" min={BAR_THINNER[0]} max={BAR_THINNER[1]} help="barThinner" value={task.thinner} onChange={(v) => v !== undefined && onChange({ thinner: v })} />
      {drawn && <p className="hint">Cut as drawn, so there is no other fit to pick.</p>}
    </div>
  );
}

/** What follows the cutter: the last pass, the ridge, and what the core says the step comes to. `built` as for a lathe profile. */
export function BarThreadNumbers({ task, outline, view, built, onChange }: { task: BarThreadStep; outline: TurnedOutline | null; view: BarView; built: Built | undefined; onChange: Change }) {
  const { facts } = view;
  const told = facts.told?.answer;
  const answer = told && "facts" in told ? told.facts : null;
  const lines = answer ? factLines(answer, outline ? (place) => radiusAt(outline.points, place) : null) : [];
  return (
    <>
      <LastPassTwice checked={task.twice === true} help="grooveTwice" onChange={(twice) => onChange({ twice: twice || undefined })} />
      <NumberField label="Ridge between passes" unit="mm" min={BAR_RIDGE[0]} max={BAR_RIDGE[1]} help="barRidge" value={task.ridge} onChange={(v) => v !== undefined && onChange({ ridge: v })} />
      <div className={facts.working ? "bar-stale" : undefined} aria-busy={facts.working}>
        {told && "failed" in told && <p className="hint warn">{told.failed}</p>}
        {/* What the file built already says is not said twice. */}
        {answer && [...answer.why, ...answer.warnings.filter((line) => !built?.warnings.includes(line))].map((line) => (
          <p key={line} className="hint warn">
            {line}
          </p>
        ))}
        <dl className="stats">
          <dt>Time, about</dt>
          <dd>{built ? formatMinutes(built.stats.minutes) : "–"}</dd>
          {lines.map((line) => (
            <div className="bar-fact" key={line.label}>
              <dt>{line.label}</dt>
              <dd>{line.value}</dd>
            </div>
          ))}
        </dl>
      </div>
      {facts.working && <p className="hint">Working out…</p>}
    </>
  );
}
