import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Built, Step, PocketPreview, Project, StockTimeline, TimelineStep } from "../core/types";
import { aboveOrBelow, fmt, isInlayBound, stepColor, stockColor } from "../state/model";
import { originOf } from "../state/origin";
import { message, useApp, useDispatch, type Timeline } from "../state/store";
import { STOCK, isCancelled, stockCalledOff, stockOf, stockRows } from "../state/work";
import { StepIcon } from "./icons";
import { ProgressLine, useTask } from "./Progress";
import { checkedWhole } from "./againstKinds";
import { Viewer3D, type KeptCamera } from "./Viewer3D";
import { useShownParts } from "../model/useOutlines";
import { lieAt, sizeOfStock } from "../model/lyingAt";
import { partsAtAngle, partsInStock } from "../model/lookParts";
import { sidesNow } from "../model/sidesNow";
import { lieOf, shownLying } from "../model/lying";
import { boardSize, lieShownKey } from "../model/boardLying";
import { fullerWords, lookButtons, lookStatus, type Look, notComparedWords } from "../model/lookViews";
import { useSeenFrom } from "../state/useSeenFrom";
import { useWalls } from "../state/useWalls";
import { FIRST_LIE, sizeLying } from "../model/lie";
import { snapshotGrid } from "../model/snapshotGrid";
import { isTurningType } from "../model/turningNew";
import { lieToShow, type LieShown } from "../model/turnCamera";
import { useSidesOf } from "../state/useStepSides";
import { againstAt, againstBelowAt, hasAgainst } from "../model/againstSeen";
import { ringsAtPoint, type JoinedModel } from "../model/joinedRings";
import { placedBoard } from "../state/lieFrame";
import { endNote, partLinesFor } from "../model/partCard";
import { stepNoteHead } from "../model/choices";
import { hasRapid, rapidOf } from "../model/rapid";
import { PartLines } from "./PartLines";
import { RapidAlert } from "./RapidAlert";
import { ChipStop } from "./StopMark";
import { chipLabels, sideSentence } from "../model/stockSides";
import { barOf, stockSizeWords } from "../state/axisWords";

/** Whether a step has something to say: it could not be done, went wrong, or wants a look. */
export function troubled(step: TimelineStep): boolean {
  return step.errors.length > 0 || step.problems.length > 0 || step.warnings.length > 0;
}

/** Taking the stock through the list, which also makes the files: the work, and whether it is going on. */
export function useWorkOut() {
  const { project } = useApp();
  const dispatch = useDispatch();
  // The one run there is, whichever tab or menu started it.
  const task = useTask(STOCK);
  // Whether it was called off for the project as it is, whoever had asked: what there was before is left as it is.
  // Read anew when it is: the task ending has this drawn again.
  const calledOff = task === null && stockCalledOff(project);
  const workOut = async (at?: number) => {
    try {
      const result = await stockOf(project);
      // Worked out to be looked at: nothing is recorded of what the steps cut, which is for files asked for.
      dispatch({ type: "setTimeline", timeline: { project, result, errors: [] } });
      dispatch({ type: "setTimelineAt", at: at ?? result.steps.length });
    } catch (e) {
      if (isCancelled(e)) return;
      dispatch({ type: "setTimeline", timeline: { project, result: null, errors: message(e).split("\n") } });
    }
  };
  return { busy: task !== null, task, calledOff, workOut };
}

/** Keeps the row of the step in hand in view, in a list longer than its frame. */
const inHand = (row: HTMLLIElement | null) => row?.scrollIntoView({ block: "nearest" });

/** What a step of the list is said to be while the stock is taken through it. */
const ROW_TEXT = { kept: "Kept", done: "Done", now: "In hand", wait: "Waiting" } as const;

/** Whether a step's file must not be run, or it could not be made: what its chip marks in red. Warnings alone are the amber "!". */
export const mustNotRun = (step: TimelineStep): boolean => step.errors.length > 0 || step.problems.length > 0;

/** What is wrong with a step, in a few words. */
export function summary(step: TimelineStep): string {
  if (step.errors.length > 0) return "could not be done";
  const parts: string[] = [];
  if (step.problems.length > 0) {
    const rapid = rapidOf(step.problems).length;
    parts.push(rapid === step.problems.length ? `Do not run this file: ${rapid} rapid move${rapid === 1 ? "" : "s"} through material` : `${step.problems.length} problem${step.problems.length === 1 ? "" : "s"} while cutting (do not run this file)`);
  }
  if (step.warnings.length > 0) parts.push(step.byHand ? "does not sit as designed" : "a warning");
  return parts.join(", ");
}

/**
 * What the stage shows before the stock has been taken through the list:
 * it is worked out there and then, the first time it is asked for. `at` is
 * the point of the list to show once it is.
 */
export function TimelineStart({ at }: { at?: number }) {
  const { timeline, project } = useApp();
  const { busy, task, calledOff, workOut } = useWorkOut();
  const names = useMemo(() => project.steps.map((s) => s.name), [project.steps]);
  const started = useRef(false);
  useEffect(() => {
    // Not what was called off: that is started again by asking for it.
    if (timeline !== null || started.current || stockCalledOff(project)) return;
    started.current = true;
    void workOut(at);
    // Once, when the view is first shown.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div className="timeline-start">
      {timeline === null && !busy && calledOff ? (
        <>
          <p className="status-line" role="status">
            Cancelled: the stock is not worked out.
          </p>
          <button onClick={() => workOut(at)}>Work it out</button>
        </>
      ) : timeline === null || busy ? (
        task?.shown ? (
          <>
            <ProgressLine task={task} />
            {task.total === names.length && (
              <ol className="stock-rows" aria-label="The steps of the list">
                {stockRows(names, task).map((row, at) => (
                  <li key={at} className={row.state} aria-current={row.state === "now" ? "step" : undefined} ref={row.state === "now" ? inHand : undefined}>
                    <span className="stock-row-name">{row.name}</span>
                    <span className="stock-row-state">{ROW_TEXT[row.state]}{row.percent !== null ? ` ${row.percent}%` : ""}</span>
                  </li>
                ))}
              </ol>
            )}
          </>
        ) : (
          <p className="status-line" role="status">
            Cutting the stock, one step after the other…
          </p>
        )
      ) : (
        <>
          <div className="callout error">
            <p>The stock could not be worked out:</p>
            <ul>
              {timeline.errors.map((error) => (
                <li key={error}>{error}</li>
              ))}
            </ul>
          </div>
          <button onClick={() => workOut(at)}>Try again</button>
        </>
      )}
    </div>
  );
}

const NO_PATH = new Float32Array(0);

/** What the 3D view is told about a point of the list that has no file: the stock as it lies there (`size`: width and depth), and nothing cut. */
function noFile(project: Project, thickness: number, size?: [number, number]): Built {
  return {
    part: "pocket",
    stock: { width: size?.[0] ?? project.design?.width ?? 0, height: size?.[1] ?? project.design?.height ?? 0, thickness, through: 0 },
    cuttable: [],
    flatFit: null,
    piece: null,
    cutWidth: null,
    shapes: null,
    narrow: [],
    fileName: "",
    gcode: "",
    stats: { lines: 0, cuttingLength: 0, minutes: 0, tools: [], toolChanges: 0, toolChangeMinutes: 0, perTool: [] },
    before: [],
    warnings: [],
    notes: [],
  };
}

/** A file's board at the size the material lies at the point shown. */
const stockAsItLies = (built: Built, width: number, height: number, thickness: number): Built => ({ ...built, stock: { ...built.stock, width, height, thickness } });

/** The stock in 3D at one point of the list, with the list to step through above it. */
export function TimelineView({ timeline, result }: { timeline: Timeline; result: StockTimeline }) {
  const { project, timelineAt, panelPage, activeStepId, stockAgainst, ringedPlace, lists } = useApp();
  const dispatch = useDispatch();
  const { busy, task, calledOff, workOut } = useWorkOut();
  // While the panel is on what to export, it stays there to be looked through.
  const stay = panelPage === "export" && activeStepId === null;
  // Names and colours are those of the project as it was when this was worked out.
  const made = timeline.project;
  const count = result.steps.length;
  const at = Math.min(timelineAt, count);
  const step = at > 0 ? result.steps[at - 1] : null;
  const stepOf = (id: string): Step | undefined => made.steps.find((j) => j.id === id);
  const camera = useRef<KeptCamera>({});
  // The parts of the 3D models, as the project had them when this was worked out.
  const { parts: firstParts } = useShownParts(made.design?.models);
  // At a step after a turn the stock lies as that side has it, and the part with it.
  const sides = sidesNow(useSidesOf(made), made.steps);
  const shownId = step?.stepId;
  const lieHere = lieAt(sides, shownId);
  const partsHere = useMemo(
    () => (made.design ? partsInStock(firstParts, step?.side, sides, shownId, sizeOfStock(made.design, result.thickness)) : firstParts),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [firstParts, step?.side, lieHere, shownId, made.design?.width, made.design?.height, made.design?.scale, result.thickness],
  );

  // The stock's colour, then that of each glued-in inlay, by its number in the snapshots.
  const colors = useMemo(
    () => [
      stockColor(made, lists),
      ...result.glued.map((id) => {
        const inlay = made.steps.find((j) => j.id === id);
        return inlay ? stepColor(inlay, made.steps) : stockColor(made, lists);
      }),
    ],
    [result, made, lists],
  );
  // What the stock is looked at from besides above: a face the list has cut from, or in a list with a slant an angle it has cut at.
  const choices = useMemo(() => lookButtons(result.steps, at, made), [result, at, made]);
  const [looked, setLooked] = useState<Look | null>(null);
  const chosen = looked !== null && choices.some((c) => c.look === looked) ? looked : null;
  const seenFace = useSeenFrom(made, at, chosen);
  // The view chosen as it is to be drawn; none while it is asked for, or where none is to be had (the stock is looked at from above then).
  const faceView = chosen !== null && seenFace ? seenFace : null;
  // The part lies in that view as the material lay there.
  const parts = useMemo(() => {
    if (!faceView || !made.design) return partsHere;
    const size = sizeOfStock(made.design, result.thickness);
    if (faceView.page) return partsAtAngle(firstParts, faceView.seen.rotation, size, faceView.page.depth, faceView.page.thickness);
    const lie = lieOf(faceView.seen.rotation);
    return lie ? shownLying(firstParts, lie, size) : partsHere;
  }, [faceView, firstParts, partsHere, made.design, result.thickness]);
  // How the stock lies as it is drawn, by the point of the list or by the face it is looked at from: the camera is fitted anew where it
  // changes. While a face's view is asked for, it stays as it was.
  const lieHeld = useRef<LieShown | null>(null);
  lieHeld.current = lieToShow(
    lieHeld.current,
    result,
    chosen !== null,
    seenFace && lieShownKey(seenFace.seen.rotation),
    // On the axis by the step's own, which the snapshot drawn goes with.
    lieShownKey((barOf(made) ? step?.side?.rotation : undefined) ?? sides.find((s) => s.stepId === result.steps[at - 1]?.stepId)?.rotation),
  );
  const lieShown = lieHeld.current.lie;
  const preview = useMemo<PocketPreview>(() => {
    const shown = at > 0 ? result.steps[at - 1] : null;
    // The file a step is part of gives the tools' names and the lines' numbers.
    const file = shown && shown.file !== null ? result.files[shown.file] : undefined;
    // The snapshot's own grid and thickness: after a quarter spin or with an edge up they are not the first lie's.
    const own = snapshotGrid(result, at);
    const rotation = (barOf(made) ? shown?.side?.rotation : undefined) ?? sides.find((s) => s.stepId === shown?.stepId)?.rotation;
    const [width, depth] = boardSize(rotation, shown?.side?.size, made.design ? sizeOfStock(made.design, result.thickness) : [0, 0, result.thickness]);
    if (faceView) {
      // The stock as that face saw it, on its own grid and thickness, in the lie the view is in: no tool path of another face's lie is drawn on it.
      const [w, d] = faceView.page ? [faceView.page.width, faceView.page.depth] : sizeLying(lieOf(faceView.seen.rotation) ?? FIRST_LIE, made.design ? sizeOfStock(made.design, result.thickness) : [0, 0, result.thickness]);
      return { built: noFile(made, faceView.seen.thickness, made.design ? [w, d] : undefined), problems: [], checks: [], cell: faceView.seen.cell, nx: faceView.seen.nx, ny: faceView.seen.ny, start: faceView.seen.start, heights: faceView.heights, path: NO_PATH };
    }
    return {
      // On the axis one file holds every side, and its board is the bar as it first lay: the dimensions and the zero are the bar's as it lies.
      built: file?.built ? (barOf(made) && made.design ? stockAsItLies(file.built, width, depth, own.thickness) : file.built) : noFile(made, own.thickness, made.design ? [width, depth] : undefined),
      problems: shown?.problems ?? [],
      checks: [],
      cell: result.cell,
      nx: own.nx,
      ny: own.ny,
      ...(result.snapshots[at].start ? { start: result.snapshots[at].start } : {}),
      heights: result.snapshots[at].heights,
      path: shown?.path ?? NO_PATH,
      ...(shown?.turned ? { turned: shown.turned } : {}),
    };
  }, [result, at, made, sides, faceView]);

  // Of a bar on the axis in the view from above: how it lies at this point, and the views its front and back faces are drawn from.
  const pointRotation = barOf(made) ? (at > 0 ? step?.side?.rotation : undefined) : undefined;
  const wallLie = !faceView && barOf(made) ? (at > 0 ? lieOf(pointRotation) : FIRST_LIE) : null;
  const wallSize = made.design && barOf(made) ? sizeOfStock(made.design, result.thickness) : null;
  const walls = useWalls(made, result.steps, at, wallLie, wallSize);

  // The switch is offered where the stock was held against a part; what it colours is the difference at the point shown.
  const checked = useMemo(() => hasAgainst(result), [result]);
  const onAgainst = useCallback((on: boolean) => dispatch({ type: "setStockAgainst", on }), [dispatch]);
  const everyCutChecked = useMemo(() => checkedWhole(result.models), [result]);
  const seen = againstAt(result, at);
  // After a turn: the face underneath's difference, and the places that still join a part, ringed in the frame of the side up.
  const seenBelow = againstBelowAt(result, at);
  const rings = useMemo(
    () => (made.design ? ringsAtPoint(result.models as JoinedModel[] | undefined, result.steps, at, placedBoard(made.design)) : []),
    [result, made, at],
  );

  const fuller = fullerWords(made, preview.cell);
  // The panel follows to the entry shown, unless it stays.
  const go = (to: number) => dispatch({ type: "setTimelineAt", at: to, open: !stay });
  const stale = made !== project;
  const chip = (index: number) => {
    const s = result.steps[index];
    const j = stepOf(s.stepId);
    const glued = j && isInlayBound(j.task) ? stepOf(j.task.inlayId) : undefined;
    return (
      <button
        key={s.stepId}
        className={`step${s.byHand ? " by-hand" : ""}${s.suppressed ? " suppressed" : ""}`}
        title={s.suppressed ? "Suppressed: it leaves the stock as it was." : undefined}
        aria-pressed={at === index + 1}
        onClick={() => go(index + 1)}
      >
        <span className="job-icon" style={glued ? { color: stepColor(glued, made.steps) } : undefined}>
          {j && <StepIcon type={j.task.type} />}
        </span>
        {j?.name ?? "?"}
        {mustNotRun(s) ? (
          <ChipStop words={summary(s)} />
        ) : (
          troubled(s) && (
            <span className="step-mark" aria-label={summary(s)} title={summary(s)}>
              !
            </span>
          )
        )}
      </button>
    );
  };

  // The small label before the first chip of each side, for a list with a turn that counts.
  const sideLabels = useMemo(() => chipLabels(made.steps, result.steps), [made, result]);

  const label = (index: number) => (index === 0 ? "the fresh stock" : `after "${stepOf(result.steps[index - 1].stepId)?.name ?? "?"}"`);

  return (
    <div className={`timeline-view${busy && task?.shown ? " making" : ""}`}>
      <div className="timeline">
        <div className="timeline-bar">
          <button className="arrow" aria-label="One step back" disabled={at === 0} onClick={() => go(at - 1)}>
            ‹
          </button>
          <input
            type="range"
            min={0}
            max={count}
            step={1}
            value={at}
            onChange={(e) => go(Number(e.target.value))}
            aria-label="The point of the list the stock is shown at"
            aria-valuetext={label(at)}
          />
          <button className="arrow" aria-label="One step on" disabled={at === count} onClick={() => go(at + 1)}>
            ›
          </button>
        </div>
        <div className="timeline-steps">
          <button className="step" aria-pressed={at === 0} onClick={() => go(0)}>
            Fresh stock
          </button>
          {result.steps.map((_, index) => (
            <Fragment key={result.steps[index].stepId}>
              {sideLabels[index] ? (
                // The label stays with the first chip of its side when the row wraps.
                <span className="side-group">
                  <span className="side-label">{sideLabels[index]}</span>
                  {chip(index)}
                </span>
              ) : (
                chip(index)
              )}
            </Fragment>
          ))}
        </div>
        {busy && task?.shown ? (
          // The stock as it was last worked out stays, dimmed, while it is worked out again.
          <ProgressLine task={task} className="in-view" />
        ) : (
          stale && (
            <p className="callout warn">
              The project has changed since this was worked out.{" "}
              <button className="link" disabled={busy} onClick={() => workOut(at)}>
                {busy ? "Working…" : "Work it out again"}
              </button>
            </p>
          )
        )}
        <StepNote step={step} at={at} result={result} made={made} />
        {chosen !== null && (
          <p className="status-line" role="status">
            {lookStatus(chosen, seenFace, barOf(made))}
          </p>
        )}
        {fuller && <p className="status-line muted">{fuller}</p>}
        <PartLines lines={partLinesFor({ timeline, project }, calledOff)} workOut={() => workOut(at)} busy={busy} prefix={endNote(at, count)} />
      </div>
      <Viewer3D
        preview={preview}
        walls={faceView ? undefined : walls}
        round={result.snapshots[at].round}
        turning={isTurningType(step ? (stepOf(step.stepId)?.task.type ?? "") : "")}
        thickness={faceView ? faceView.seen.thickness : snapshotGrid(result, at).thickness}
        color={colors[0]}
        owners={faceView ? undefined : result.snapshots[at].owners}
        below={faceView ? undefined : result.snapshots[at]}
        underside={faceView ? undefined : result.snapshots[at].underside}
        colors={colors}
        keepCamera={camera.current}
        lie={lieShown}
        simulatedCell={result.simulatedCell}
        origin={originOf(made.base.origin)}
        parts={parts}
        againstOn={stockAgainst}
        onAgainst={checked ? onAgainst : undefined}
        notCompared={notComparedWords(faceView, barOf(made))}
        difference={faceView ? undefined : seen?.difference}
        differenceKinds={faceView ? undefined : seen?.kinds}
        differenceBelow={faceView ? undefined : seenBelow?.difference}
        differenceBelowKinds={faceView ? undefined : seenBelow?.kinds}
        rings={faceView ? undefined : rings}
        lookFaces={choices.length > 0 ? { choices, chosen: typeof chosen === "number" && !faceView ? null : chosen, onChoose: setLooked } : undefined}
        ringed={ringedPlace}
        smallest={result.smallest}
        // Of a project that has changed since, nothing is said to be uncut.
        everyCutChecked={everyCutChecked && !stale}
        scope={step ? `tl:${step.stepId}` : undefined}
      />
    </div>
  );
}

/** What happened at the point of the list that is shown. */
function StepNote({ step, at, result, made }: { step: TimelineStep | null; at: number; result: StockTimeline; made: Project }) {
  if (!step) {
    return (
      <p className="status-line" role="status">
        The stock before anything is done to it: {stockSizeWords(made, result.thickness)}.
      </p>
    );
  }
  const name = made.steps.find((j) => j.id === step.stepId)?.name ?? "?";
  if (step.suppressed) {
    return (
      <p className="status-line" role="status">
        Step {at} of {result.steps.length}: "{name}" is suppressed, so the stock is as the step before left it.
      </p>
    );
  }
  if (step.errors.length > 0) {
    return (
      <div className="callout error" role="status">
        <p>
          "{name}" could not be done, so the stock is as the step before left it:
        </p>
        <ul>
          {step.errors.map((error) => (
            <li key={error}>{error}</li>
          ))}
        </ul>
      </div>
    );
  }
  const seat = step.seat;
  // Problems of other kinds than a rapid move through material, which has its own alert.
  const others = step.problems.filter((p) => p.kind !== "rapid");
  return (
    <>
      <p className="status-line" role="status">
        {stepNoteHead(at, result.steps.length, name, (made.design?.models?.length ?? 0) > 0)}{" "}
        {sideSentence(result.steps, step, barOf(made)) && `${sideSentence(result.steps, step, barOf(made))} `}
        {seat
          ? `Glued in by hand, its top is ${aboveOrBelow(seat.above)} the surface${
              Math.abs(seat.proud) >= 0.02 ? `, ${fmt(Math.round(Math.abs(seat.proud) * 100) / 100)} mm ${seat.proud > 0 ? "higher" : "lower"} than designed` : ""
            }.`
          : step.byHand
            ? "Done by hand."
            : step.stats
            ? `${step.startsAbove !== null ? `Its first pass starts ${fmt(step.startsAbove)} mm above the surface, where the material stands on the stock.` : ""}${(made.design?.models?.length ?? 0) > 0 ? "" : `${step.startsAbove !== null ? " " : ""}Cut into the stock as the step before left it.`}`
            : ""}
      </p>
      {hasRapid(step.problems) && (
        <RapidAlert
          problems={step.problems}
          project={made}
          stepId={step.stepId}
          scope={`tl:${step.stepId}`}
          perTool={step.file !== null ? result.files[step.file]?.built?.stats.perTool : undefined}
          at={at}
        />
      )}
      {others.length > 0 && (
        <div className="callout error" role="alert">
          <p>Do not run this file.</p>
          <ul>
            {others.slice(0, 5).map((problem) => (
              <li key={`${problem.line} ${problem.message}`}>
                Line {problem.line}: {problem.message}
              </li>
            ))}
            {others.length > 5 && <li>And {others.length - 5} more.</li>}
          </ul>
        </div>
      )}
      {step.warnings.length > 0 && (
        <div className="callout warn">
          <ul>
            {step.warnings.map((warning) => (
              <li key={warning}>{warning}</li>
            ))}
          </ul>
        </div>
      )}
    </>
  );
}
