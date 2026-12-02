import { useEffect, useSyncExternalStore } from "react";
import type { Design, PlacedModel } from "../core/types";
import { marginOf, partLayer, shapesOf } from "../model/features";
import { featureNotes } from "../model/live";
import { pickTextFiles } from "../util/files";
import { holesBehind, noteMarks, type Noted } from "../model/notes";
import { CHECK_MARKS, unreadMark } from "../model/marks";
import { useModelChecks } from "../model/useModelChecks";
import { useOutlines } from "../model/useOutlines";
import { usePartFile } from "./partFile";
import { cardOf, goActions, partWhere, selectPartActions, type Card, type CardLine, type Go } from "../model/partCard";
import { SMALLEST_SAID_RANGE, smallestSaid, withSmallestSaid } from "../model/smallest";
import { fmt } from "../state/model";
import { useFileActions } from "../state/files";
import { useApp, useDispatch } from "../state/store";
import { NumberField } from "./NumberField";
import { useWorkOut } from "./Timeline";
import { Tip } from "./HelpTip";

const mm = (value: number) => Math.round(value * 1000) / 1000;

/**
 * The parts of the 3D models placed in the stock, a card each: its name and size, where it lies in a line, a link that selects it in
 * the drawing, its marks and what the list came to for it. Where it lies is changed under Edit, with the part selected.
 */
export function ModelsSection({ design, heading: Heading = "h2" }: { design: Design; heading?: "h2" | "h3" }) {
  const { project, timeline, arranging, activeStepId } = useApp();
  const dispatch = useDispatch();
  const { busy, calledOff, workOut } = useWorkOut();
  const { addDrawings } = useFileActions();
  const checks = useModelChecks(project);
  const outlines = useOutlines(design.models);
  // Writing a part's shapes and bringing a new version of its file: shared with the drawing's toolbar.
  const file = usePartFile(design);
  const { parts } = file;
  // What the core found of each part that is no shape: worked out with its shapes, or asked for here for a part whose shapes were
  // written in an earlier visit, once its model is read.
  const noted = useSyncExternalStore(featureNotes.hear, featureNotes.looks);
  useEffect(() => {
    for (const model of design.models ?? []) if (parts.has(model.fingerprint)) void featureNotes.ask(model);
  }, [design.models, parts, noted]);
  const models = design.models ?? [];
  if (models.length === 0) return null;
  const margin = file.margin;

  return (
    <section className="models-section">
      <Heading>3D models</Heading>
      <p className="model-add">
        <button type="button" className="link" title="STEP files (.step, .stp). They can also be dropped on the window." onClick={async () => addDrawings(await pickTextFiles(".step,.stp"))}>
          Add a part…
        </button>
      </p>
      {models.map((model) => (
        <div key={model.id} id={`part-${model.id}`} className="model-card" role="group" aria-label={model.name}>
          <p className="model-name">
            <strong>{model.name}</strong>
            <span className="muted">
              {fmt(mm(model.size[0]))} × {fmt(mm(model.size[1]))} × {fmt(mm(model.size[2]))} mm
            </span>
          </p>
          <p className="model-where muted" title={`${partWhere(model)}. X and Y are of the lower left corner of its box, from the stock's lower left corner. Change where it lies under Edit, with the part selected.`}>
            {partWhere(model)}
          </p>
          <p className="model-select">
            <button type="button" className="link" onClick={() => selectPartActions(design, model.id).forEach(dispatch)}>
              Select it in the drawing
            </button>
          </p>
          <ShapesLine design={design} model={model} margin={margin} noted={featureNotes.get(model)} writing={file.isWriting(model)} />
          {(() => {
            const card = cardOf(timeline, project, model, calledOff);
            const unread = card.state === "unchecked" ? "" : unreadMark(outlines.get(model.id));
            const marks = checks.get(model.id) ?? [];
            return (
              <>
                <CardLines card={card} busy={busy} workOut={() => workOut()} bring={async () => addDrawings(await pickTextFiles(".step,.stp"))} go={(go) => goActions(go, { arranging, activeStepId }).forEach(dispatch)} />
                {(unread || marks.length > 0) && (
                  <p className="model-marks" role="status">
                    {unread && <span className="mark warn">{unread}</span>}
                    {marks.map((check) => (
                      <Tip key={check.kind} className={`mark ${check.refused ? "danger" : "warn"}`} mark={CHECK_MARKS[check.kind]} entry={{ title: CHECK_MARKS[check.kind], text: check.text }} />
                    ))}
                  </p>
                )}
              </>
            );
          })()}
        </div>
      ))}
      <details className="more">
        <summary>More</summary>
        <NumberField
          deferred
          label="Ignore differences under"
          unit="mm"
          min={SMALLEST_SAID_RANGE[0]}
          max={SMALLEST_SAID_RANGE[1]}
          hint={`${fmt(SMALLEST_SAID_RANGE[0])} to ${fmt(SMALLEST_SAID_RANGE[1])} mm`}
          value={smallestSaid(project)}
          onChange={(v) => v !== undefined && dispatch({ type: "editDrawing", update: (p) => withSmallestSaid(p, v) })}
        />
      </details>
    </section>
  );
}

/** One row of a card: a link where it leads somewhere, with the sentence behind it in a tip that can be tapped. */
export function CardRow({ line, go }: { line: CardLine; go: (to: Go) => void }) {
  const text = line.tone === "check" ? `▲ ${line.text}` : line.text;
  const className = line.tone === "check" ? "mark warn" : line.tone === "quiet" ? "muted" : "";
  const to = line.go;
  return (
    <li>
      {to ? (
        <button type="button" className={`link ${className}`.trim()} onClick={() => go(to)}>
          {text}
        </button>
      ) : (
        <span className={className}>{text}</span>
      )}
      {line.title && <Tip entry={{ title: line.text, text: line.title }} label={`About: ${line.text}`} />}
    </li>
  );
}

/** What the list came to for a part: a few short facts, one to a row. A row that leads somewhere is a button, to the stock with the colours on or to the shapes lit in the drawing. */
function CardLines({ card, busy, workOut, bring, go }: { card: Card; busy: boolean; workOut: () => void; bring: () => void; go: (to: Go) => void }) {
  if (card.state === "nothing") return null;
  if (card.state === "notWorked" || card.state === "calledOff" || card.state === "failed" || card.state === "stale") {
    return (
      <p className="model-marks model-said">
        <span className={card.state === "failed" ? "mark warn" : "muted"}>{card.text}</span>
        {card.state === "failed" && <Tip entry={{ title: card.text, text: card.title }} label={`About: ${card.text}`} />}
        <button type="button" className="link" disabled={busy} onClick={workOut}>
          {busy ? "Working…" : card.action}
        </button>
      </p>
    );
  }
  if (card.state === "unchecked") {
    return (
      <p className="model-marks model-said">
        <Tip className="mark warn" mark={card.text} entry={{ title: card.text, text: card.title }} />
        {card.bring && (
          <button type="button" className="link" onClick={bring}>
            Bring the file…
          </button>
        )}
      </p>
    );
  }
  return (
    <ul className="model-rows">
      {card.lines.map((line) => (
        <CardRow key={line.key} line={line} go={go} />
      ))}
    </ul>
  );
}

/** A part's shapes in a line: how many, how many are lost, and the margin they were written with when the tool list now asks another. */
function ShapesLine({ design, model, margin, noted, writing }: { design: Design; model: PlacedModel; margin: number; noted?: Noted; writing: boolean }) {
  const shapes = shapesOf(design, model.id);
  const lost = shapes.filter((region) => region.feature?.lost).length;
  const written = marginOf(design, model.id);
  const count = shapes.length - lost;
  // A part of a project kept before parts had shapes has none until they are asked for: nothing is written by itself.
  const never = !partLayer(design, model.id);
  const mark = (text: string, title: string) => <Tip key={text} className="mark warn" mark={text} entry={{ title: text, text: title }} />;
  return (
    <p className="model-marks model-shapes">
      <span className="muted">{writing ? "Writing shapes…" : count === 0 ? "No shapes" : `${count} shape${count === 1 ? "" : "s"}`}</span>
      {lost > 0 && mark(`${lost} lost`, "Not in the part as it stands now, and used by a step: cut by nothing")}
      {!never && noted && holesBehind(noted, design, model.id) && mark("Holes not told apart", "Its shapes were written before the app told round holes apart by how they end: through, flat or to a point. Write the shapes anew for that.")}
      {(noted ? noteMarks(noted.notes) : []).map((m) => mark(m.text, m.title))}
      {written !== null && written !== margin && mark(`Margin ${fmt(written)} mm, now ${fmt(margin)} mm`, `Open areas run ${fmt(written)} mm into the waste. Your widest end mill now asks for ${fmt(margin)} mm: write the shapes anew for that.`)}
    </p>
  );
}
