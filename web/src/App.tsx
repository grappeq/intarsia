import { shapesSelected } from "./state/grooveChoice";
import { readFrom } from "./state/barRecounted";
import {
  useEffect,
  useMemo,
  useState,
  useSyncExternalStore,
  type DragEvent,
} from "react";
import { answerPairing, getLink, startLink, subscribeLink } from "./agent/link";
import { ArrangeBar, StageBar } from "./components/ArrangeBar";
import { useOpeningParts } from "./components/PartLoading";
import { DesignCanvas } from "./components/DesignCanvas";
import { freshTabs } from "./state/tabPlaces";
import { drawnLieOfStep, placedBoard, placesBack, tabsOfFile } from "./state/lieFrame";
import { useStepSides } from "./state/useStepSides";
import { DesignPanel } from "./components/DesignPanel";
import { FitView } from "./components/FitView";
import { Header } from "./components/Header";
import { ProjectsView } from "./components/ProjectsView";
import { partName } from "./components/OutputPanel";
import { isInlay, stepColor, stockColor } from "./state/model";
import { originOf } from "./state/origin";
import { StartGuide } from "./components/StartGuide";
import { TimelineStart, TimelineView } from "./components/Timeline";
import { SettingsView } from "./components/SettingsView";
import { FolderGate } from "./components/StorageView";
import { Viewer3D } from "./components/Viewer3D";
import { useShownParts } from "./model/useOutlines";
import { lieAt, sizeOfStock } from "./model/lyingAt";
import { partsInStock } from "./model/lookParts";
import { stepPreviewLie } from "./model/stepPreview";
import { isTurningType } from "./model/turningNew";
import { smallestSaid } from "./model/smallest";
import { sidesNow } from "./model/sidesNow";
import { useLevelKeys } from "./model/useLevelKeys";
import { useUndersides } from "./model/useUndersides";
import { useFileActions } from "./state/files";
import { readFile } from "./util/files";
import {
  AppProvider,
  message,
  settleConflict,
  useApp,
  useDispatch,
  type Stage,
} from "./state/store";
import { viewChoice } from "./state/solidView";
import { core } from "./core/client";
import * as db from "./storage/home";
import { duplicateProject } from "./state/model";
import { MakeraImportDialog } from "./components/LibraryDialogs";
import { Spinner, TaskNotices, useTask } from "./components/Progress";
import { LogRunHost } from "./components/LogRunDialog";
import { generateKey } from "./state/work";
import { tasks } from "./state/tasks";
import { thumbOf } from "./state/thumbs";
import { holeOf, holeWidthAt, withHoleCircles } from "./model/threads";

export function App() {
  return (
    <AppProvider>
      <Shell />
    </AppProvider>
  );
}

function Shell() {
  const { ready, view } = useApp();
  const { importAll } = useFileActions();
  // Here, as it goes on whatever is shown: the project list does not call off a part's loading.
  useOpeningParts();
  const [dragging, setDragging] = useState(false);
  const [dragTick, setDragTick] = useState(0);

  // A drag over the window sends dragover again and again; when they stop (the drag left the window, was cancelled
  // or ended somewhere that does not say so), the hint goes.
  useEffect(() => {
    if (!dragging) return;
    const timer = setTimeout(() => setDragging(false), 400);
    return () => clearTimeout(timer);
  }, [dragging, dragTick]);

  const hasFiles = (e: DragEvent) => e.dataTransfer.types.includes("Files");
  const onDrop = async (e: DragEvent) => {
    if (!hasFiles(e)) return;
    e.preventDefault();
    setDragging(false);
    const dropped = [...e.dataTransfer.files];
    const files = await tasks.run({ key: "read", label: dropped.length === 1 ? `Reading ${dropped[0].name}` : `Reading ${dropped.length} files`, place: "notice" }, () => Promise.all(dropped.map(readFile)));
    await importAll(files);
  };

  return (
    <div
      className={`app${dragging ? " dragging" : ""}`}
      onDragOver={(e) => {
        if (!hasFiles(e)) return;
        e.preventDefault();
        setDragging(true);
        setDragTick((n) => n + 1);
      }}
      onDragLeave={(e) => {
        // Leaving the window or pressing Escape leaves to nothing; moving onto another element of the app does not.
        const to = e.relatedTarget as Node | null;
        if (!to || !e.currentTarget.contains(to)) setDragging(false);
      }}
      onDrop={onDrop}
    >
      <Header />
      <ConflictBar />
      {/* Over the page, not in it: what comes and goes does not push what is under the header down. */}
      <div className="toasts">
        <NoticeBar />
        <TaskNotices />
      </div>
      <AgentPairing />
      <FolderGate />
      <MakeraIncoming />
      <LogRunHost />
      {!ready ? (
        <p className="loading">Loading…</p>
      ) : view === "projects" ? (
        <ProjectsView />
      ) : view === "design" ? (
        <DesignView />
      ) : (
        <SettingsView />
      )}
      {dragging && (
        <div className="drop-hint">
          Drop SVG or DXF drawings, STEP models, a project or tool file, or a Makera export
        </div>
      )}
    </div>
  );
}

function DesignView() {
  const { project, output, timeline, stockAt, stage, activeStepId, arranging, lists, stockAgainst, selection, selectedParts } =
    useApp();
  const dispatch = useDispatch();
  // Selecting shapes lets go of the grooves picked with no step open: here, as they are selected with the 3D view shut too.
  useEffect(() => shapesSelected(selection.length + selectedParts.length), [selection, selectedParts]);
  // Here, as a project with nothing in it yet has no drawing to be told by.
  useEffect(() => viewChoice.opened(project.id), [project.id]);
  // The files of the step shown being made: what is on the stage of it is the last made.
  // Only when they are made again, and not for the first moments: quick work does not flicker.
  const remaking = useTask(generateKey(activeStepId ?? ""));
  const making = remaking !== null && remaking.again && remaking.shown;
  // The parts of the 3D models, for the stock in 3D, and asked for only when that is what is looked at. The hook stands here,
  // before anything else is decided, as a hook has to.
  const { parts: firstParts } = useShownParts(project.design?.models, stage === "pocket");
  // The levels of a part kept before they had keys get them once its file is at hand, so that they can be picked.
  useLevelKeys();
  // The shapes of a part's underside are found once a turn over counts in the list, and again as the stock's thickness changes.
  useUndersides();
  // Which side each step is cut from: what a build says in places is of the material as it lies, and is taken back to the drawing.
  const sides = useStepSides();
  // The parts beside the stock of a step after a turn lie as the material lies there, as the stock does.
  const sidesHere = sidesNow(sides, project.steps);
  const lieOfStep = lieAt(sidesHere, activeStepId);
  // At a slant the parts are turned by the size the core says of the step.
  const sideOfStep = sidesHere.find((one) => one.stepId === activeStepId);
  const stockParts = useMemo(
    () => (project.design ? partsInStock(firstParts, sideOfStep, sidesHere, activeStepId, sizeOfStock(project.design, project.base.thickness)) : firstParts),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [firstParts, lieOfStep, sideOfStep?.size?.join(), activeStepId, project.design?.width, project.design?.height, project.design?.scale, project.base.thickness],
  );
  if (!project.design) return <StartGuide />;

  const step = project.steps.find((j) => j.id === activeStepId);
  const mine =
    step && output !== null && output.stepId === step.id ? output : null;
  const pocket = mine?.parts.pocket ?? null;
  const plug = mine?.parts.plug ?? null;
  const fit = mine?.fit ?? null;
  // Fall back to the drawing when what was asked for is not there (any more).
  const steps = timeline?.result ?? null;
  const shown: Stage =
    (stage === "pocket" && pocket) ||
    (stage === "plug" && plug) ||
    (stage === "fit" && fit) ||
    (stage === "timeline" && project.steps.length > 0)
      ? stage
      : "drawing";
  const preview = shown === "pocket" ? pocket : shown === "plug" ? plug : null;
  const stock = stockColor(project, lists);
  const plugColor =
    step && isInlay(step.task) ? stepColor(step, project.steps) : stock;
  const capital = (text: string) => text.replace(/^./, (c) => c.toUpperCase());
  const marks = pocket ?? plug;
  // A step after a turn is built from the material as it lies: its narrow stretches and outline are taken back into the drawing's
  // frame, over the shapes they belong to. Nothing is drawn where the lie is not one the core builds.
  const lie = step ? drawnLieOfStep(sides, step.id) : null;
  const lay = marks ? placesBack(lie, marks.built, placedBoard(project.design)) : null;
  const laidTabs = step ? freshTabs(mine, step.id, project) : null;
  // What there is to look at, besides the drawing.
  const tabs: [Stage, string][] = [["drawing", "Drawing"]];
  if (step && pocket)
    tabs.push(["pocket", `${capital(partName("pocket", step))} in 3D`]);
  if (step && plug)
    tabs.push(["plug", `${capital(partName("plug", step))} in 3D`]);
  if (fit) tabs.push(["fit", "Fit"]);
  // The stock step by step is there to look at as soon as there is something to do to it; it is worked out when first asked for.
  if (project.steps.length > 0) tabs.push(["timeline", "Stock, step by step"]);
  // From an inlay or operation, the stock is shown as that one leaves it.
  const mineAt = step ? project.steps.indexOf(step) + 1 : undefined;
  const show = (to: Stage) => {
    if (to === "timeline" && mineAt !== undefined && steps)
      dispatch({ type: "setTimelineAt", at: mineAt });
    dispatch({ type: "setStage", stage: to });
  };

  return (
    <div className="design-view">
      <main className={`stage${making && shown !== "drawing" && shown !== "timeline" ? " making" : ""}`}>
        {tabs.length > 1 && (
          <nav className="tabs stage-tabs" aria-label="What to look at">
            {tabs.map(([to, label]) => (
              <button
                key={to}
                aria-pressed={shown === to}
                onClick={() => show(to)}
              >
                {label}
              </button>
            ))}
          </nav>
        )}
        {making && shown !== "drawing" && shown !== "timeline" && (
          <p className="status-line stage-making" role="status">
            <Spinner /> Shown as last made, while it is made again.
          </p>
        )}
        {shown === "fit" && fit ? (
          <FitView fit={fit} baseColor={stock} plugColor={plugColor} />
        ) : shown === "timeline" && timeline && steps ? (
          <TimelineView timeline={timeline} result={steps} />
        ) : shown === "timeline" ? (
          // The point of the list an address named is the one shown.
          <TimelineStart at={stockAt ?? mineAt} />
        ) : preview ? (
          <Viewer3D
            key={shown}
            preview={preview}
            thickness={preview.built.stock.thickness}
            color={shown === "plug" ? plugColor : stock}
            // The files as they were made: the origin they were built with.
            origin={originOf((mine?.project ?? project).base.origin)}
            of={mine?.project}
            // On the 4th axis the block is the bar as it lies where the step stands.
            lie={stepPreviewLie(mine?.project ?? project, sideOfStep)}
            // A turned bar is drawn round, with its mill at a step that turns it and the difference from the part.
            turning={isTurningType(step?.task.type ?? "")}
            againstOn={stockAgainst}
            onAgainst={preview.round?.against.length ? (on) => dispatch({ type: "setStockAgainst", on }) : undefined}
            smallest={smallestSaid(mine?.project ?? project)}
            // The parts of the 3D models lie in the stock, not in the board a plug is cut from.
            parts={shown === "plug" ? undefined : stockParts}
            scope={step ? `${step.id}:${shown}` : undefined}
          />
        ) : (
          <>
            <StageBar />
            {arranging && <ArrangeBar design={project.design} />}
            <DesignCanvas
              design={project.design}
              narrow={lay?.narrow ?? []}
              // A thread's holes: the thread's outer width, as the core has it, and the drilled width inside it.
              cuttable={step?.task.type === "thread" && marks ? withHoleCircles(lay?.cuttable ?? [], step.task.fromModel ? holeWidthAt(step.regionIds, project.design, holeOf(step.task)) : holeOf(step.task)) : (lay?.cuttable ?? [])}
              // Every tab the step's last files leave, a contour's in its file and loose inserts' in theirs: while they are of the project as it is.
              // Tabs are of the board each file is cut on, so each part's are taken back by its own board.
              tabs={(lie && laidTabs?.flatMap(({ part, tab }) => tabsOfFile(lie, mine!.parts[part]!.built.stock, [tab]))) ?? []}
            />
          </>
        )}
      </main>
      <DesignPanel design={project.design} />
    </div>
  );
}

/** Starts the link to an AI agent, and asks before a pairing link switches it on for the first time. */
function AgentPairing() {
  const { asking } = useSyncExternalStore(subscribeLink, getLink);
  useEffect(() => startLink(), []);
  if (!asking) return null;
  return (
    <div className="backdrop">
      <div
        className="dialog"
        role="dialog"
        aria-modal="true"
        aria-label="Let an AI agent work in this app?"
      >
        <h2>Let an AI agent work in this app?</h2>
        <table className="set-table">
          <tbody>
            <tr>
              <th scope="row">Reads</th>
              <td>The open project, your projects and your tools</td>
            </tr>
            <tr>
              <th scope="row">Changes</th>
              <td>The project, in front of you</td>
            </tr>
            <tr>
              <th scope="row">Goes to</th>
              <td>The agent on this computer and its model provider</td>
            </tr>
          </tbody>
        </table>
        <div className="row end">
          <button onClick={() => answerPairing(false)}>Not now</button>
          <button className="primary" onClick={() => answerPairing(true)}>
            Allow
          </button>
        </div>
      </div>
    </div>
  );
}

/** Values from a Makera export to take into the tools, picked from the menu or dropped on the window. */
function MakeraIncoming() {
  const { makeraImport } = useApp();
  const dispatch = useDispatch();
  if (!makeraImport) return null;
  return (
    <MakeraImportDialog
      plan={makeraImport.plan}
      fileName={makeraImport.fileName}
      onClose={() => dispatch({ type: "setMakeraImport", incoming: null })}
    />
  );
}

/**
 * The open project was saved from another window or browser while it was
 * changed here too. Nothing is saved until one of the two is chosen, or both
 * kept: this one as a copy beside the other.
 */
function ConflictBar() {
  const { projectConflict: conflict, project, projects } = useApp();
  const dispatch = useDispatch();
  const [busy, setBusy] = useState(false);
  if (!conflict || conflict.id !== project.id) return null;

  const run = (work: () => Promise<void>) => async () => {
    setBusy(true);
    try {
      await work();
    } catch (e) {
      dispatch({ type: "notice", notice: { kind: "error", text: message(e) } });
    } finally {
      setBusy(false);
    }
  };
  const openOther = async () => {
    // As it is saved there now: it may have been saved again since the bar came up.
    const stored = await db.getProject(conflict.id);
    const now = stored
      ? { id: conflict.id, text: stored.text, token: stored.token }
      : conflict;
    const other = readFrom(now.text, await core.call("projectFromFile", now.text));
    settleConflict(now);
    dispatch({ type: "projectConflict", conflict: null });
    dispatch({ type: "openProject", project: other });
  };
  const keepThis = async () => {
    settleConflict(conflict);
    dispatch({ type: "projectConflict", conflict: null });
  };
  const keepBoth = async () => {
    const copy = duplicateProject(
      project,
      projects.map((p) => p.name),
    );
    await db.putProject({
      id: copy.id,
      name: copy.name,
      modified: Date.now(),
      text: await core.call("projectToFile", copy),
      steps: copy.steps.length,
      thumb: await thumbOf(copy.design),
      // Beside the one it is a version of.
      folder: projects.find((p) => p.id === project.id)?.folder,
    });
    dispatch({ type: "setProjects", ...(await db.readShelf()) });
    await openOther();
    dispatch({
      type: "notice",
      notice: {
        kind: "info",
        text: `Your version is kept as "${copy.name}", under Projects.`,
      },
    });
  };

  return (
    <div className="notice error" role="alert">
      <span>
        This project was saved from another window or browser while you changed
        it here. Your changes are not saved until you choose which version to
        keep.
      </span>
      <span className="notice-actions">
        <button
          disabled={busy}
          onClick={run(keepBoth)}
          title="Keep your version as a copy, and show the one saved elsewhere"
        >
          Keep both
        </button>
        <button
          disabled={busy}
          onClick={run(openOther)}
          title="Show the version saved elsewhere. Your changes here are dropped."
        >
          Use the other
        </button>
        <button
          disabled={busy}
          onClick={run(keepThis)}
          title="Save your version over the one saved elsewhere"
        >
          Keep mine
        </button>
      </span>
    </div>
  );
}

function NoticeBar() {
  const { notice } = useApp();
  const dispatch = useDispatch();
  // Pointed at or in focus, it stays: its Undo is not taken away under the pointer.
  const [held, setHeld] = useState(false);

  // Confirmations fade by themselves, one that can be undone a little later; errors stay until dismissed.
  useEffect(() => {
    if (notice?.kind !== "info" || held) return;
    const timer = setTimeout(
      () => dispatch({ type: "notice", notice: null }),
      notice.action ? 12000 : 8000,
    );
    return () => clearTimeout(timer);
  }, [notice, held, dispatch]);
  // A new notice starts its own time.
  useEffect(() => setHeld(false), [notice]);

  if (!notice) return null;
  const action = notice.action;
  return (
    <div
      className={`notice ${notice.kind}`}
      role={notice.kind === "error" ? "alert" : "status"}
      onMouseEnter={() => setHeld(true)}
      onMouseLeave={() => setHeld(false)}
      onFocus={() => setHeld(true)}
      onBlur={() => setHeld(false)}
    >
      <span>{notice.text}</span>
      <span className="notice-actions">
        {action && (
          <button
            onClick={() => {
              dispatch({ type: "notice", notice: null });
              action.run();
            }}
          >
            {action.label}
          </button>
        )}
        <button
          className="link"
          onClick={() => dispatch({ type: "notice", notice: null })}
        >
          Dismiss
        </button>
      </span>
    </div>
  );
}
