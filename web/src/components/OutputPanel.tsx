import { useEffect, useRef, useState } from "react";
import type { Built, FitCheck, Project, Step, Part, PocketPreview } from "../core/types";
import { fmt, isInlay, missingFor, missingSettings, partName, partsOf, resolveTool } from "../state/model";
import { heldFor, waitingOf } from "../model/undersideWaits";
import { underGenerate } from "../model/underGenerate";
import { stageMade } from "../state/route";
import { useApp, useDispatch, type Stage } from "../state/store";
import { tasks } from "../state/tasks";
import { buildBegins, builtByOutput, generateKey, isCancelled, recordBuilt, remakeOutput } from "../state/work";
import { downloadText } from "../util/files";
import { saveGiven, whyNotGiven } from "./givenOut";
import "./givenOut.css";
import { BeforeCut, CheckLines, NoteMarks } from "./BeforeCut";
import { cardStock, fileChecks, fileFacts, formatMinutes, timeIsEstimate } from "./fileStatus";
import { barOf } from "../state/axisWords";
import { fitAloneOnly, fitInList, fitRow, fitVerdict } from "../state/fitSays";
import { LIST_HEADING, cardSays, listSays } from "../state/listSays";
import { useStepSides } from "../state/useStepSides";
import { ProgressLine, Spinner, useTask } from "./Progress";
import { pointsToStockCheck, stockAtActions, stockAtStep } from "../model/choices";
import { useWorkOut } from "./Timeline";
import { hasRapid } from "../model/rapid";
import { RapidAlert } from "./RapidAlert";
import { oneTrackAsk, widthsById, withOneTrackBit, type OneTrackWidths } from "../model/edgeBits";
import { core } from "../core/client";
import { useStepThickness } from "../state/useStepThickness";

export { partName, partsOf };

function capital(text: string): string {
  return text.replace(/^./, (c) => c.toUpperCase());
}

/**
 * Generating an inlay's files: both parts are built and simulated, and for a
 * V-carve inlay the plug is then fitted into the pocket.
 */
export function useOutput(step: Step) {
  const { project, output, tools, lists, restore } = useApp();
  const dispatch = useDispatch();
  // The making of this step's files while it goes on, whoever asked for it and whatever the panel showed meanwhile.
  const busy = useTask(generateKey(step.id));
  // Held to the stock as the material lies where the step is cut.
  const thickness = useStepThickness(step);

  // The output as it is shown now, for work that goes on while it changes.
  const shown = useRef(output);
  shown.current = output;
  const mine = output?.stepId === step.id ? output : null;
  // Any edit since generating may have changed the result.
  const stale = mine !== null && mine.project !== project;
  // What has to be chosen before anything can be made.
  const missing = missingFor(step, project.design, (id) => resolveTool(id, tools, project), thickness, heldFor(project, step)) ?? missingSettings(step, [...project.tools, ...tools.filter((t) => !project.tools.some((p) => p.id === t.id))], lists, project);

  /** `want`: the stage to show when it is made, in place of the one that says most. */
  const generate = async (want?: Stage) => {
    // Already being made: a second asking does not start it again.
    if (tasks.find(generateKey(step.id))) return;
    try {
      const begun = buildBegins();
      const out = await remakeOutput(project, step, () => shown.current, (made) => dispatch({ type: "setOutput", output: made }));
      dispatch({ type: "setStage", stage: stageMade(out, want) });
      // Generated: what the step cuts is recorded, and what it said of changes since is gone from its rows.
      await recordBuilt(out.project, builtByOutput(out), dispatch, begun);
    } catch (e) {
      // Called off: what there was before is what there is, and nothing went wrong.
      if (!isCancelled(e)) throw e;
    }
  };

  // The page was loaded at an address that names this step's pocket, plug or
  // fit: they are not kept, so they are made again, once, and that one shown.
  const restoring = useRef<typeof restore>(null);
  useEffect(() => {
    if (!restore || restore.stepId !== step.id || restoring.current === restore) return;
    restoring.current = restore;
    const done = () => dispatch({ type: "restored" });
    if (mine || missing !== null) return done();
    void generate(restore.stage)
      .catch(() => undefined)
      .finally(done);
    // Once for each asking.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [restore, step.id]);

  // What the step's detail warns of above, which is not said again under the button while no files are shown.
  const noted = waitingOf(project, step);

  return { mine, stale, busy, missing, noted, generate: () => generate() };
}

type OutputState = ReturnType<typeof useOutput>;

/** The bar at the foot of the panel: the one button that makes the files, and where things stand. */
export function GenerateBar({ step, state }: { step: Step; state: OutputState }) {
  const { mine, stale, busy, missing, noted, generate } = state;
  const second = partName("plug", step);
  const single = !isInlay(step.task);
  // While the files are made, this stands for the first moments only: then the line with the bar takes its place.
  const usual = !mine
    ? single
      ? "Makes the file for this operation and simulates it."
      : `Makes the pocket file and the ${second} file${step.task.type === "vcarve" ? ", and checks how they fit" : ""}.`
    : stale
      ? "Settings have changed since the files were made."
      : mine.errors.length > 0
        ? "Not everything could be made. See why above."
        : "The files match the current settings.";
  const status = underGenerate(missing, noted, mine !== null, { text: usual, warn: mine !== null && stale });
  return (
    <div className="generate-bar">
      <button className="primary" disabled={busy !== null || missing !== null} aria-busy={busy !== null || undefined} onClick={generate}>
        {busy ? (
          <>
            <Spinner /> Working…
          </>
        ) : mine ? (
          "Generate again"
        ) : single ? (
          "Generate file"
        ) : (
          "Generate files"
        )}
      </button>
      {busy?.shown ? (
        <ProgressLine task={busy} />
      ) : (
        status && (
          <p className={`bar-status${!busy && status.warn ? " warn" : ""}`} role="status">
            {status.text}
          </p>
        )
      )}
    </div>
  );
}

/** Said once under a step's files, where its cut is one the stock's list holds against a part and this card does not: where to see it. */
function NotCheckedHere({ step, own }: { step: Step; own: Pick<PocketPreview, "fromList" | "against"> | undefined }) {
  const { project, timeline } = useApp();
  const dispatch = useDispatch();
  const { busy, workOut } = useWorkOut();
  if (!pointsToStockCheck(project, step.id, own)) return null;
  const go = () => {
    const to = stockAtStep(timeline, project, step.id);
    if (to.work) {
      dispatch({ type: "setStage", stage: "timeline" });
      void workOut(to.at);
    } else stockAtActions(to.at).forEach(dispatch);
  };
  return (
    <p className="hint">
      Not checked against the part here:{" "}
      <button type="button" className="link" disabled={busy} onClick={go}>
        see Stock, step by step
      </button>
    </p>
  );
}

/** What was generated: each file with its checks, and how the two parts fit. */
export function Results({ step, state }: { step: Step; state: OutputState }) {
  const { stage } = useApp();
  const dispatch = useDispatch();
  const { mine, stale, busy } = state;
  const top = useRef<HTMLDivElement>(null);
  // Bring fresh results into view: they appear below everything else in the panel.
  const finished = mine !== null && busy === null;
  const made = mine?.project;
  useEffect(() => {
    if (finished) top.current?.scrollIntoView({ block: "start" });
  }, [finished, made]);
  if (!mine) return null;
  const show = (to: Stage) => dispatch({ type: "setStage", stage: to });
  const flatFit = mine.parts.pocket?.built.flatFit ?? mine.parts.plug?.built.flatFit ?? null;

  return (
    <div className="results" ref={top}>
      <h3>{isInlay(step.task) ? "Files" : "File"}</h3>
      {stale && (
        <p className="callout warn">Settings have changed since these were made. Generate again before downloading.</p>
      )}
      {mine.errors.length > 0 && (
        <div className="callout error" role="alert">
          <p>
            {!isInlay(step.task) ? "The file could not be made:" : Object.keys(mine.parts).length === 0 ? "The files could not be made:" : "One file could not be made:"}
          </p>
          <ul>
            {mine.errors.map((error) => (
              <li key={error}>{error}</li>
            ))}
          </ul>
        </div>
      )}
      {partsOf(step).map((part) => {
        const preview = mine.parts[part];
        return preview ? (
          <PartCard key={part} made={mine.project} stepId={step.id} part={part} name={partName(part, step)} board={boardName(part, step)} preview={preview} stale={stale} shown={stage === part} onShow={() => show(part)} />
        ) : null;
      })}

      <NotCheckedHere step={step} own={mine.parts.pocket} />

      {step.task.type === "vcarve" && (mine.fit || mine.fitErrors.length > 0) && (
        <section className="card">
          <header className="card-head">
            <h4>Fit</h4>
            {mine.fit && (
              <button className="small" aria-pressed={stage === "fit"} onClick={() => show("fit")}>
                Show fit
              </button>
            )}
          </header>
          {mine.fitErrors.length > 0 && (
            <ul className="problems" role="alert">
              {mine.fitErrors.map((error) => (
                <li key={error}>{error}</li>
              ))}
            </ul>
          )}
          {mine.fit && <FitNumbers check={mine.fit} made={mine.project} stepId={step.id} />}
        </section>
      )}
      {flatFit && (
        <section className="card">
          <header className="card-head">
            <h4>Fit</h4>
          </header>
          <FlatFitNumbers fit={flatFit} backer={step.task.type === "flat" && step.task.insertStyle === "backer"} />
        </section>
      )}
    </div>
  );
}

/** What the board a part is cut from is called. */
function boardName(part: Part, step: Step): string {
  const inlay = step.task;
  if (part === "pocket" || !isInlay(inlay)) return "Stock";
  return inlay.cutOut && (inlay.type === "vcarve" || inlay.insertStyle === "backer")
    ? "Board, at least"
    : inlay.type === "vcarve" || inlay.insertStyle === "backer"
      ? "Plug blank"
      : "Insert board";
}

/** One file as it came out: its checks, its numbers and its download. */
function PartCard(props: { made: Project; stepId: string; part: Part; name: string; board: string; preview: PocketPreview; stale: boolean; shown: boolean; onShow: () => void }) {
  const { preview, name, board } = props;
  const { project, timeline } = useApp();
  // At a slant the size the card says is the core's, of the step's side.
  const sides = useStepSides();
  // A rapid move through material has its own alert; the other problems stay in a list.
  const others = preview.problems.filter((p) => p.kind !== "rapid");
  const { built } = preview;
  const why = whyNotGiven(built);
  // What the stock, step by step, finds of this file, where it is worked out for the project the file was made of.
  const list = listSays(timeline, props.made, props.stepId, props.part);
  const { found, checks, clean } = cardSays(list, preview, props.made, props.stepId, props.part);
  return (
    <section className="card">
      <header className="card-head">
        <h4>{capital(name)}</h4>
        <button className="small" aria-pressed={props.shown} onClick={props.onShow}>
          Show in 3D
        </button>
      </header>
      <p className="hint file-facts">
        {board} {fileFacts(cardStock(project, props.stepId, built.stock, sides.find((s) => s.stepId === props.stepId)), built.stats, barOf(project) === "round", timeIsEstimate(project.steps.filter((s) => s.id === props.stepId).map((s) => s.task.type)))}
      </p>

      {hasRapid(preview.problems) && (
        <RapidAlert problems={preview.problems} project={project} stepId={props.stepId} scope={`${props.stepId}:${props.part}`} perTool={built.stats.perTool} show={props.onShow} />
      )}
      {found && (
        <div className="callout error" role="alert">
          <p>{LIST_HEADING}</p>
          <ul>
            {found.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        </div>
      )}
      {others.length > 0 ? (
        <div className="callout error" role="alert">
          <p>The simulation found problems. Do not run this file.</p>
          <ul>
            {others.map((p) => (
              <li key={`${p.line}${p.message}`}>
                Line {p.line}: {p.message}
              </li>
            ))}
          </ul>
        </div>
      ) : (
        clean && <p className={clean.className}>{clean.text}</p>
      )}

      <FileNotes built={built} checks={checks} stepId={props.stepId} />

      <button className="download" disabled={props.stale || why !== null} onClick={() => saveGiven([built], downloadText)}>
        Download {name} file
      </button>
      {why !== null ? (
        <>
          <p className="hint file-name">{built.fileName}</p>
          <p className="not-given">{why}</p>
        </>
      ) : (
        <p className="hint file-name">
          {built.fileName}, {built.stats.lines} lines, {fmt(Math.round(built.stats.cuttingLength) / 1000)} m of cutting. Run a new file above the stock first: the app comes with no warranty.
        </p>
      )}
    </section>
  );
}

/**
 * How wide a bevel the V-bits that could stand in for a chamfer's bit cut from one track, as the core says it, asked again when the
 * bits or the step's tip clearance change. Undefined until the core answers, and where it fails or nothing is to be asked: the notes
 * are then as the core wrote them, and a bit named once the answer comes.
 */
function useOneTrackWidths(step: Step | undefined, project: Parameters<typeof oneTrackAsk>[1], tools: Parameters<typeof oneTrackAsk>[2]): OneTrackWidths | undefined {
  const asked = step ? oneTrackAsk(step, project, tools) : null;
  const key = asked ? JSON.stringify(asked) : "";
  const [known, setKnown] = useState<{ key: string; widths: OneTrackWidths } | null>(null);
  useEffect(() => {
    if (!asked) return;
    let current = true;
    core
      .call("oneTrackWidths", asked.tools, asked.tipClearance)
      .then((widths) => current && setKnown({ key, widths: widthsById(asked.tools, widths) }))
      .catch(() => undefined);
    return () => {
      current = false;
    };
  }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  return known?.key === key && key !== "" ? known.widths : undefined;
}

/**
 * What a file asks of whoever runs it, and what is worth knowing about it:
 * what to check, open, then what to do and the notes, as marks. `checks`:
 * what its simulation found worth checking, after its own warnings. Of a
 * chamfer's file, `stepId`, a bevel cut in layers names a V-bit of the tool
 * list that would cut it from one track.
 */
export function FileNotes({ built, checks, stepId }: { built: Built; checks?: string[]; stepId?: string }) {
  const { project, tools } = useApp();
  const step = stepId === undefined ? undefined : project.steps.find((s) => s.id === stepId);
  const widths = useOneTrackWidths(step, project, tools);
  const notes = step ? withOneTrackBit(built.notes, step, project, tools, widths) : built.notes;
  return (
    <>
      <CheckLines texts={fileChecks(built.warnings, checks)} />
      {(built.before.length > 0 || notes.length > 0) && (
        <p className="file-marks">
          <BeforeCut texts={built.before} roundBar={barOf(project) === "round"} />
          <NoteMarks texts={notes} />
        </p>
      )}
    </>
  );
}

function mm(v: number): string {
  return fmt(Math.round(v * 100) / 100);
}

function FitNumbers({ check, made, stepId }: { check: FitCheck; made: Project; stepId: string }) {
  const { timeline } = useApp();
  // Where the plug rests on the stock as the list has it, which the fit of the parts cut alone cannot know.
  const list = fitInList(timeline, made, stepId);
  const r = check.report;
  // The core judges the numbers; here they are only put into words.
  const { seat, gaps, atDepth, clear, good } = check.verdict;
  const rests = atDepth ? "at the designed depth" : r.proud > 0 ? `${mm(r.proud)} mm higher than designed` : `${mm(-r.proud)} mm lower than designed`;
  const verdict =
    seat === "pressed"
      ? `The plug seats once pressed: up to ${mm(r.pressOverlap)} mm of material has to give, over ${mm(r.pressOverlapArea)} mm² in all. Sharp corners do this when the V-bit's tip is not a true point: clamp the plug down firmly, or use a bit with a smaller tip flat.`
      : seat === "no"
        ? "The plug does not seat as designed. Check the numbers below."
        : gaps === "none"
          ? "The plug seats as designed, with no visible gaps."
          : gaps === "hairlines"
            ? "The plug seats as designed. Gaps in the face are hairlines at most."
            : "The plug seats, but the finished face will show gaps.";
  const shown = fitVerdict(verdict, good, list, fitAloneOnly(timeline, made, stepId));
  return (
    <>
      {list && <p className="warn">{list.line}</p>}
      <p className={shown.className}>{shown.text}</p>
      <dl className="stats">
        <dt>Plug rests</dt>
        <dd>
          {fitRow(rests, list)}; first touches at X {mm(r.firstContact[0])}, Y {mm(r.firstContact[1])} mm
        </dd>
        <dt>Pressed home</dt>
        <dd>
          {fitRow(clear ? "nothing in the way" : `material must crush by up to ${mm(r.pressOverlap)} mm over ${mm(r.pressOverlapArea)} mm²`, list)}
        </dd>
        <dt>Wall contact</dt>
        <dd>
          {Math.round(r.wallContact * 100)}% of the wall touches; largest gap {mm(r.wallGapMax)} mm, measured straight up
        </dd>
        <dt>Glue gap</dt>
        <dd>{r.glueGapMean === null ? "the pocket has no flat floor" : `${mm(r.glueGapMean)} mm on average, ${mm(r.glueGapMin ?? 0)} mm at least`}</dd>
        <dt>Finished face</dt>
        <dd>
          {gaps === "none"
            ? "no visible gaps"
            : `gaps of ${mm(r.voidArea)} mm² in total, up to ${mm(r.voidWidth)} mm wide`}
          , judged {mm(r.trimDepth)} mm below the surface
        </dd>
      </dl>
    </>
  );
}

function FlatFitNumbers({ fit, backer }: { fit: NonNullable<PocketPreview["built"]["flatFit"]>; backer: boolean }) {
  const even = Math.abs(fit.gapMax - fit.gapMin) < 0.02;
  return (
    <dl className="stats">
      <dt>Gap at the wall</dt>
      <dd>
        {fit.interferes
          ? `the insert overlaps the stock by ${mm(fit.interferenceArea)} mm²`
          : even
            ? `${mm(fit.gapMin)} mm all round`
            : `${mm(fit.gapMin)} to ${mm(fit.gapMax)} mm`}
      </dd>
      <dt>{backer ? "Backer sits" : "Insert stands"}</dt>
      <dd>{fit.proud < 0.005 ? (backer ? "on the surface" : "flush with the surface") : `${mm(fit.proud)} mm above the surface`}</dd>
      <dt>Against the drawing</dt>
      <dd>
        {fit.asDrawn
          ? "as drawn"
          : `${mm(fit.removedArea)} mm² left out, ${mm(fit.addedArea)} mm² added, where the tool cannot follow. The outline that is cut is dashed on the drawing.`}
      </dd>
    </dl>
  );
}

export { formatMinutes };
