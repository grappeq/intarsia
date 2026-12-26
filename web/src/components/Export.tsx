import { useEffect, useMemo, useRef, useState } from "react";
import type { BuildStats, Built, SimProblem, Step, StepSide, StepType, StockTimeline } from "../core/types";
import { aboveOrBelow, isInlay, isInlayBound, stepColor } from "../state/model";
import { byHandWords, fileSideLines } from "../state/exportSide";
import { useSidesOf } from "../state/useStepSides";
import { HelpTip } from "./HelpTip";
import { message, useApp, useDispatch } from "../state/store";
import { downloadText } from "../util/files";
import { StepIcon } from "./icons";
import { BeforeCut, CheckMarks, ChecksHere } from "./BeforeCut";
import { PartLines } from "./PartLines";
import { partLinesFor } from "../model/partCard";
import { FILES, buildBegins, joinedFile, recordBuilt, stockCalledOff } from "../state/work";
import { changedMark, changedNotes, recordRenewed } from "../model/built";
import { useChangedSteps } from "./ModelCuts";
import { originOf, originShort } from "../state/origin";
import { partName } from "./OutputPanel";
import { aboutTime, ESTIMATE, fileChecks, formatMinutes, timeIsEstimate } from "./fileStatus";
import { ProgressLine, Spinner, useTask } from "./Progress";
import { useWorkOut } from "./Timeline";
import { waitingOf, type Waiting } from "../model/undersideWaits";
import { waitingMark, waitingWhy } from "../model/waitingMarks";
import { rowMarks, type RowMark } from "../model/restMarks";
import { DoNotRun } from "./StopMark";
import { BeforeRun } from "./BeforeRun";
import { axisFileSummary, isHeld, takeFiles, whyNotGiven } from "./givenOut";
import { filesAwaited, staleLine, unnamedFile } from "./exportFiles";
import { splitBeforeAxis } from "./noteKinds";
import { barOf } from "../state/axisWords";
import { isAxisTurn } from "../state/axisTurn";
import { useMaterialHeldOf } from "../state/useMaterialHeld";
import "./givenOut.css";

/** Something a file can cut: an entry of the list on the stock, or an inlay's plug or inserts on a board of their own. */
interface Cut {
  kind: "cut";
  /** What it is ticked by. */
  key: string;
  stepId: string;
  /** The stretch of the list it is in, from one step done by hand to the next: what is ticked there shares a file. Null on a board of its own. */
  run: number | null;
  name: string;
  type: StepType;
  /** Its time and tools. Null when it cannot be made. */
  stats: BuildStats | null;
  errors: string[];
  warnings: string[];
  /** The problems the simulation found in it. */
  problems: SimProblem[];
  /** What is to be said of it beside its time: the air it cuts, what it was worked out without. */
  marks?: RowMark[];
  /** The point of the list the stock is shown at after it. */
  at?: number;
}

/** One line of the list: something to cut, or a step done by hand. */
type Row = Cut | { kind: "hand"; key: string; name: string; type: StepType; color?: string; how: string; seat: string; notes: string[]; warnings: string[]; at: number };

/** Everything there is to cut and to do, in the order to do it: a part is cut before the glue-up that needs it. */
export function rowsOf(result: StockTimeline, steps: Step[], waiting?: (step: Step) => Waiting | null, sideOf?: (stepId: string) => StepSide | undefined): Row[] {
  const out: Row[] = [];
  const shown = new Set<string>();
  const part = (inlayId: string) => {
    const found = result.parts.find((p) => p.stepId === inlayId);
    const inlay = steps.find((j) => j.id === inlayId);
    if (!found || !inlay || shown.has(inlayId)) return;
    shown.add(inlayId);
    const what = partName("plug", inlay) === "insert" ? "inserts" : "plug";
    out.push({
      kind: "cut",
      key: `part ${inlayId}`,
      stepId: inlayId,
      run: null,
      name: `${inlay.name}, ${what}`,
      type: inlay.task.type,
      stats: found.built?.stats ?? null,
      errors: found.errors,
      // What the simulation on its board found: the pieces it cuts free.
      warnings: fileChecks([], found.checks),
      problems: found.problems,
    });
  };
  result.steps.forEach((step, index) => {
    const listed = steps.find((j) => j.id === step.stepId);
    // Left out: there is nothing to cut or to do.
    if (!listed || step.suppressed) return;
    // A turn on the axis is made inside a file: it has no line of its own, unless it has something to say.
    const onAxis = isAxisTurn(listed.task);
    if (onAxis && step.errors.length === 0 && step.warnings.length === 0) return;
    if (step.byHand || onAxis) {
      const task = listed.task;
      // A turn has no inlay: only a glue-up or a sawing off does.
      const inlay = isInlayBound(task) ? steps.find((j) => j.id === task.inlayId) : undefined;
      if (inlay) part(inlay.id);
      out.push({
        kind: "hand",
        key: `hand ${step.stepId}`,
        name: listed.name,
        type: listed.task.type,
        color: inlay ? stepColor(inlay, steps) : undefined,
        how: byHandWords(task, sideOf?.(step.stepId), listed.suppressed === true),
        seat: step.seat ? `Its top is ${aboveOrBelow(step.seat.above)} the surface.` : "",
        notes: step.errors,
        warnings: step.warnings,
        at: index + 1,
      });
      return;
    }
    // A step whose shapes are of a side that is not the one it stands on gives no file: it says why, with the mark.
    const waits = waiting?.(listed) ?? null;
    out.push({
      kind: "cut",
      key: `stock ${step.stepId}`,
      stepId: step.stepId,
      run: step.file,
      name: isInlay(listed.task) ? `${listed.name}, pocket` : listed.name,
      type: listed.task.type,
      stats: waits ? null : step.stats,
      errors: waits ? [waitingWhy(waits)] : step.errors,
      warnings: step.warnings,
      problems: step.problems,
      marks: [...(waits ? [waitingMark(waits)] : []), ...rowMarks(step, steps)],
      at: index + 1,
    });
  });
  // Parts that no glue-up in the list asks for yet.
  for (const p of result.parts) part(p.stepId);
  return out;
}

/** A file that the ticks come to. */
interface Out {
  key: string;
  cuts: Cut[];
  /** The file, once it is there. */
  built: Built | null;
  /** Why it cannot be made. */
  errors: string[];
}

/**
 * Files joined from some of the entries between two steps done by hand, by the ids of those entries, for one working out of the
 * list: kept by its result, which stays when recording what was cut repoints the timeline to the project as it then is.
 */
interface Joined {
  of: StockTimeline | null;
  files: Record<string, Built | string[]>;
}

const short = (minutes: number) => (minutes < 1 ? "< 1 min" : formatMinutes(minutes));

/**
 * What of the project to export, as a tab of the panel: everything there is
 * to cut, in the order to do it, each with a tick; the steps done by hand
 * stand between. What is ticked on one board, between two steps done by
 * hand, comes to one file. The list is worked out the first time the tab is
 * shown.
 */
export function ExportList() {
  const { project, timeline } = useApp();
  const dispatch = useDispatch();
  const { busy, task, calledOff, workOut } = useWorkOut();
  const joining = useTask(FILES);
  const result = timeline?.result ?? null;
  const started = useRef(false);
  useEffect(() => {
    // Not what was called off: that is started again by asking for it.
    if (timeline !== null || started.current || stockCalledOff(project)) return;
    started.current = true;
    // Nothing made yet: make it now, without changing what the stage shows.
    void workOut();
    // Once, when the tab is first shown.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Names and colours are those of the project as it was when the list was worked out.
  const made = timeline?.project ?? project;
  const stale = timeline !== null && made !== project;
  const onAxis = made.base.held === "axis";
  const sticksOut = useMaterialHeldOf(made)?.sticksOut;
  // The sides the files were made from: the worked-out list's own, else the core's for the project they were made from (not the open
  // one, which a turn dragged since has changed).
  const madeSides = useSidesOf(made);
  const sides = useMemo(() => {
    const own = result?.steps.flatMap((s) => (s.side ? [s.side] : [])) ?? [];
    return own.length > 0 ? own : madeSides;
  }, [result, madeSides]);
  const rows = useMemo(() => (result ? rowsOf(result, made.steps, (step) => waitingOf(made, step), (id) => sides.find((s) => s.stepId === id)) : []), [result, made, sides]);
  // Everything is ticked until it is unticked.
  const [off, setOff] = useState<ReadonlySet<string>>(new Set());
  const cuts = rows.filter((row): row is Cut => row.kind === "cut");
  const can = (cut: Cut) => cut.stats !== null;
  const picked = cuts.filter((cut) => can(cut) && !off.has(cut.key));
  const tick = (key: string, on: boolean) =>
    setOff((was) => {
      const next = new Set(was);
      if (on) next.delete(key);
      else next.add(key);
      return next;
    });

  // The files the ticks come to, in the order of the list.
  const [joined, setJoined] = useState<Joined>({ of: null, files: {} });
  const have = result !== null && joined.of === result ? joined.files : {};
  const outs: Out[] = [];
  const wanted: string[] = [];
  for (const cut of picked) {
    if (cut.run === null) {
      outs.push({ key: cut.key, cuts: [cut], built: result?.parts.find((p) => p.stepId === cut.stepId)?.built ?? null, errors: [] });
      continue;
    }
    if (outs.some((o) => o.cuts[0].run === cut.run)) continue;
    const mine = picked.filter((c) => c.run === cut.run);
    const file = result?.files[cut.run];
    // The whole stretch is the file there is already; less of it is joined when asked for.
    if (file && file.complete && file.built && mine.length === file.stepIds.length) {
      outs.push({ key: `run ${cut.run}`, cuts: mine, built: file.built, errors: [] });
      continue;
    }
    const ids = mine.map((c) => c.stepId).join("\n");
    const got = have[ids];
    outs.push({ key: `run ${cut.run}`, cuts: mine, built: got && !Array.isArray(got) ? got : null, errors: Array.isArray(got) ? got : [] });
    if (!got) wanted.push(ids);
  }

  const asked = useRef<{ of: StockTimeline | null; ids: Set<string> }>({ of: null, ids: new Set() });
  const wantedKey = wanted.join("\n\n");
  useEffect(() => {
    if (!timeline || !result || stale || wanted.length === 0) return;
    if (asked.current.of !== result) asked.current = { of: result, ids: new Set() };
    for (const ids of wanted) {
      if (asked.current.ids.has(ids)) continue;
      asked.current.ids.add(ids);
      const put = (value: Built | string[]) => setJoined((was) => ({ of: result, files: { ...(was.of === result ? was.files : {}), [ids]: value } }));
      // Made to be shown: what the steps cut is recorded when the files are taken, not here.
      joinedFile(timeline.project, ids.split("\n")).then(put, (e) => put(message(e).split("\n")));
    }
    // `wanted` is what `wantedKey` says.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [wantedKey, result, stale]);

  const show = (at: number) => {
    dispatch({ type: "setTimelineAt", at });
    dispatch({ type: "setStage", stage: "timeline" });
  };
  // The stock in 3D after the step, with the path on and the first rapid move through material in hand.
  const showMoves = (at: number, stepId: string, first: SimProblem) => {
    show(at);
    dispatch({ type: "setRapidHand", hand: { scope: `tl:${stepId}`, n: 1, line: first.line } });
  };
  const ready = outs.filter((o) => o.built !== null);
  const waiting = filesAwaited(outs, stale);
  const outOfDate = staleLine(outs, stale);
  const minutes = ready.reduce((sum, o) => sum + (o.built ? o.built.stats.minutes + o.built.stats.toolChangeMinutes : 0), 0);
  const numbers = [...new Set(ready.flatMap((o) => o.built?.stats.perTool.map((t) => t.number) ?? []))].sort((a, b) => a - b);
  const download = () => {
    const begun = buildBegins();
    const taken = takeFiles(ready, downloadText);
    // The files are taken: what each tied step of them cut is recorded, and what they say changed since is gone from the steps.
    if (timeline && taken.length > 0) void recordBuilt(timeline.project, taken, dispatch, begun);
  };
  // Of the files there are, those that are given out: the others say why on their own cards.
  const givable = ready.filter((o) => o.built && whyNotGiven(o.built) === null);
  // A file that is held back says its line on its own card, also one the core refused to join: then there is nothing to download.
  const allHeld = !waiting && givable.length === 0 && (ready.length > 0 || outs.some((o) => isHeld(o.built, o.errors)));
  // The steps whose shapes cut otherwise than when their files were last made: said where the files are taken.
  const changed = useChangedSteps();

  // The stock's lines as they come to files: the lines from one step done by hand to the next together, and the steps done by hand between them.
  type Hand = Exclude<Row, Cut>;
  const stock: ({ cuts: Cut[] } | Hand)[] = [];
  for (const row of rows) {
    if (row.kind === "hand") {
      stock.push(row);
      continue;
    }
    if (row.run === null) continue;
    // By its stretch, not by what stands before it: a turn on the axis with something to say stands within one.
    const group = stock.find((g): g is { cuts: Cut[] } => "cuts" in g && g.cuts[0].run === row.run);
    if (group) group.cuts.push(row);
    else stock.push({ cuts: [row] });
  }
  const plugs = cuts.filter((cut) => cut.run === null);

  const line = (row: Cut) => {
    const on = can(row) && !off.has(row.key);
    const at = row.at;
    return (
      <li className="export-row" key={row.key}>
        <label>
          <input type="checkbox" checked={on} disabled={!can(row)} onChange={(e) => tick(row.key, e.target.checked)} />
          <span className="job-icon">
            <StepIcon type={row.type} />
          </span>
          <span className="export-name">{row.name}</span>
        </label>
        {(() => {
          const mark = changedMark(changed.get(row.stepId) ?? 0);
          return (
            mark && (
              <span className="mark warn" title={mark.title}>
                {mark.text}
              </span>
            )
          );
        })()}
        {row.stats && (
          <span className="export-tools" title={row.stats.perTool.map((t) => `T${t.number}: ${t.name}`).join(", ")}>
            {row.stats.perTool.map((t) => `T${t.number}`).join(" ")}
          </span>
        )}
        <span className="export-time">{row.stats ? short(row.stats.minutes) + (timeIsEstimate([row.type]) ? ESTIMATE : "") : ""}</span>
        {(row.marks ?? []).map((mark) => (
          <span className="mark warn" key={mark.text} title={mark.title}>
            {mark.text}
          </span>
        ))}
        {at !== undefined && (
          <button className="link export-show" onClick={() => show(at)} title="Show the stock after this step in 3D" aria-label={`Show the stock after "${row.name}" in 3D`}>
            3D
          </button>
        )}
        {row.problems.length > 0 && <DoNotRun problems={row.problems} project={made} stepId={row.stepId} show={at !== undefined ? (first) => showMoves(at, row.stepId, first) : undefined} />}
        {row.errors.length > 0 && (
          <span className="export-notes">
            <span>Cannot be made: {row.errors.join(" ")}</span>
          </span>
        )}
        <ChecksHere texts={row.warnings} />
      </li>
    );
  };
  /** What comes to one file, in a frame: its lines, and under them the file the ticked ones make. */
  const card = (key: string, lines: Cut[], out: Out | undefined) => {
    // Where the file's stretch lies: the side of its first step, said once a turn counts in the list. Not for a board of its own.
    const why = out?.built ? whyNotGiven(out.built) : null;
    const before = out?.built && onAxis ? splitBeforeAxis(out.built.before, made.steps.map((s) => s.name), barOf(made) === "round") : null;
    const marked = before ? before.rest : (out?.built?.before ?? []);
    const said = out && out.built && !onAxis && lines[0].run !== null ? fileSideLines(sides.find((s) => s.stepId === lines[0].stepId), sides, originOf(made.base.origin), made.base.thickness, made.design ? [made.design.width * made.design.scale, made.design.height * made.design.scale, made.base.thickness] : undefined) : null;
    return (
    <li className="export-card" key={key}>
      <ul>{lines.map(line)}</ul>
      <div className="export-file">
        {!out ? (
          <span className="muted">No file: nothing is ticked here.</span>
        ) : (
          <>
            <span className="export-file-name">{out.built ? out.built.fileName : unnamedFile(out, stale)}</span>
            <span className="export-time">{out.built ? short(out.built.stats.minutes + out.built.stats.toolChangeMinutes) + (timeIsEstimate(out.cuts.map((c) => c.type)) ? ESTIMATE : "") : ""}</span>
            {out.built && (
              <span className="export-file-origin muted">
                {onAxis
                  ? axisFileSummary(
                      out.cuts.map((c) => sides.find((s) => s.stepId === c.stepId)),
                      out.built.stats.perTool.length,
                    )
                  : said
                    ? said.head
                    : `· origin ${originShort(originOf(made.base.origin))}`}
              </span>
            )}
            {isHeld(out.built, out.errors) && (
              <button type="button" className="export-held" disabled>
                Download
              </button>
            )}
            {why !== null && <span className="export-notes not-given">{why}</span>}
            {said?.depths && (
              <span className="export-file-origin export-file-depths muted">
                {said.depths} <HelpTip topic="turnDepths" />
              </span>
            )}
            {out.errors.length > 0 && <span className="export-notes">{out.errors.join(" ")}</span>}
            {out.built && !lines.some((line) => recordRenewed(made, project, line.stepId)) && changedNotes(out.built.notes).length > 0 && (
              <span className="export-notes warn">{changedNotes(out.built.notes).join(" ")}</span>
            )}
            {out.built && (out.built.warnings.length > 0 || marked.length > 0) && (
              <span className="export-marks">
                <CheckMarks texts={out.built.warnings} names={made.steps.map((s) => s.name)} />
                <BeforeCut texts={marked} names={made.steps.map((s) => s.name)} />
              </span>
            )}
            {!out.built && out.errors.length === 0 && joining?.shown && (
              <div className="progress-bar" aria-hidden="true">
                <span className="now" />
              </div>
            )}
          </>
        )}
      </div>
      {before && before.lines.length > 0 && <BeforeRun lines={before.lines} sticksOut={sticksOut} />}
    </li>
    );
  };

  return (
    <section className="export">
      {timeline === null && !busy && calledOff ? (
        <p className="callout" role="status">
          Cancelled: the files are not made.{" "}
          <button className="link" onClick={() => workOut()}>
            Make them
          </button>
        </p>
      ) : (
        (busy || timeline === null) &&
        (task?.shown ? (
          <ProgressLine task={task} />
        ) : (
          <p className="status-line" role="status">
            Making the files and cutting the stock with them…
          </p>
        ))
      )}
      {!busy && timeline && timeline.errors.length > 0 && (
        <div className="callout error" role="alert">
          <p>The files could not be made:</p>
          <ul>
            {timeline.errors.map((error) => (
              <li key={error}>{error}</li>
            ))}
          </ul>
        </div>
      )}
      {!busy && stale && (
        <p className="callout warn">
          The project has changed since this was worked out.{" "}
          <button className="link" onClick={() => workOut()}>
            Work it out again
          </button>{" "}
          before downloading.
        </p>
      )}
      {!busy && result && (
        <>
          <div className="export-head">
            <span className="muted">Tick what to cut now.</span>
            <button className="link" onClick={() => setOff(new Set())}>
              All
            </button>
            <button className="link" onClick={() => setOff(new Set(cuts.map((c) => c.key)))}>
              None
            </button>
          </div>
          <h3 className="export-board">The stock</h3>
          <PartLines lines={partLinesFor({ timeline, project }, calledOff)} workOut={() => workOut()} busy={busy} />
          <ul className="export-rows">
            {stock.map((group) =>
              "cuts" in group ? (
                card(`run ${group.cuts[0].run}`, group.cuts, outs.find((o) => o.cuts[0].run === group.cuts[0].run))
              ) : (
                <li className="export-hand" key={group.key}>
                  <span className="job-icon" style={group.color ? { color: group.color } : undefined}>
                    <StepIcon type={group.type} />
                  </span>
                  <button className="link" onClick={() => show(group.at)} title={`${group.seat} Show the stock after this step in 3D`.trim()}>
                    {group.name}
                  </button>
                  <span className="muted">{group.how}</span>
                  {group.notes.length > 0 && <span className="export-notes">{group.notes.join(" ")}</span>}
                  <ChecksHere texts={group.warnings} />
                </li>
              ),
            )}
          </ul>
          {plugs.length > 0 && (
            <>
              <h3 className="export-board">
                Plugs and inserts <span className="muted">each on a board of its own</span>
              </h3>
              <ul className="export-rows">{plugs.map((cut) => card(cut.key, [cut], outs.find((o) => o.key === cut.key)))}</ul>
            </>
          )}
          {!allHeld && (
          <div className="export-foot">
            <button className="primary" disabled={stale || waiting || givable.length === 0} onClick={download}>
              {waiting ? (
                <>
                  <Spinner /> {ready.length} of {outs.length} files ready
                </>
              ) : givable.length > 1 ? (
                `Download ${givable.length} files`
              ) : (
                "Download file"
              )}
            </button>
            <span className="muted">
              {outs.length === 0
                ? "Nothing is ticked."
                : waiting
                  ? "Making the files…"
                  : outOfDate !== null
                  ? outOfDate
                  : `${capital(aboutTime(minutes))} of cutting${timeIsEstimate(ready.flatMap((o) => o.cuts.map((c) => c.type))) ? ESTIMATE : ""}. Tools: ${numbers.map((n) => `T${n}`).join(", ")}.`}
            </span>
          </div>
          )}
        </>
      )}
    </section>
  );
}

function capital(text: string): string {
  return text.replace(/^./, (c) => c.toUpperCase());
}
