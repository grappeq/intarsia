// What the layers say of the parts of the 3D models: a part's row, opened, with its size, where it lies, its marks and what the list
// came to for it; and the foot of the list, which says the state of the stock once for all of them.

import { GrooveRows } from "./GrooveFields";
import { useEffect, useId, useMemo, useState, useSyncExternalStore } from "react";
import type { Design, PlacedModel } from "../core/types";
import { featureNotes } from "../model/live";
import { CHECK_MARKS, unreadMark } from "../model/marks";
import type { JoinedTable } from "../model/between";
import { partWhere, ringClickActions, type CardLine, type Go } from "../model/partCard";
import { runGo } from "./runGo";
import { UnreachedRows } from "./UnreachedRows";
import { partsSaid, type PartSaid, type StockSaid } from "../model/partRow";
import { SMALLEST_SAID_RANGE, smallestSaid, withSmallestSaid } from "../model/smallest";
import { useModelChecks } from "../model/useModelChecks";
import { useOutlines, useParts } from "../model/useOutlines";
import { writing, writingKey } from "../model/writing";
import { partName } from "../model/scaledPart";
import { useFileActions } from "../state/files";
import { fmt } from "../state/model";
import { useApp, useDispatch } from "../state/store";
import { pickTextFiles } from "../util/files";
import { Tip } from "./HelpTip";
import { NumberField } from "./NumberField";
import { useWorkOut } from "./Timeline";

const mm = (value: number) => Math.round(value * 1000) / 1000;

/** Brings STEP files and puts their parts on the stock. */
export function useAddPart() {
  const { addDrawings } = useFileActions();
  return async () => addDrawings(await pickTextFiles(".step,.stp"));
}

/** What a part's STEP file is, for whoever points at a button that brings one. */
export const ADD_PART_TITLE = "STEP files (.step, .stp). They can also be dropped on the window.";

/**
 * What is said of each part of the drawing, by its number, the state of the stock said once, and what the folded list says
 * (`partsSaid`): worked out again only when what it reads changes, not as the pointer moves or the selection changes. The core's
 * notes of a part whose shapes were written in an earlier visit are asked for here, once its model is read.
 */
export function usePartsSaid(design: Design) {
  const { project, timeline } = useApp();
  const { busy, calledOff, workOut } = useWorkOut();
  const checks = useModelChecks(project);
  const outlines = useOutlines(design.models);
  const parts = useParts(design.models);
  const written = useSyncExternalStore(writing.hear, writing.looks);
  const noted = useSyncExternalStore(featureNotes.hear, featureNotes.looks);
  useEffect(() => {
    for (const model of design.models ?? []) if (parts.has(partName(model))) void featureNotes.ask(model);
  }, [design.models, parts, noted]);
  // The outlines come as a new map at each drawing: what is read of them is the words for a file not read.
  const unread = (design.models ?? []).map((model) => unreadMark(outlines.get(model.id)));
  const unreadKey = unread.join("|");
  const said = useMemo(
    () =>
      partsSaid(timeline, project, design, calledOff, {
        noted: (model) => featureNotes.get(model),
        sits: (model) => checks.get(model.id) ?? [],
        unread: (model) => unread[(design.models ?? []).indexOf(model)] ?? "",
        writing: (model) => written.includes(writingKey(project.id, model.id)),
        read: (model) => parts.get(partName(model)),
      }),
    // `unread` is read through its words; `noted` tells that the notes have changed.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [timeline, project, design, calledOff, checks, unreadKey, noted, written, parts],
  );
  return { ...said, busy, workOut };
}

/** A part's row, opened: its size and where it lies, its marks, and the rows of its card. Facts and marks only: the sentences are on hover. */
export function PartDetail({ model, said }: { model: PlacedModel; said: PartSaid }) {
  const { arranging, activeStepId, project } = useApp();
  const dispatch = useDispatch();
  const addPart = useAddPart();
  const where = partWhere(model);
  const { card, marks, sits, unread, writing: busy } = said;
  return (
    <div id={`part-detail-${model.id}`} className="part-detail" role="group" aria-label={`About ${model.name}`}>
      <p className="part-facts muted">
        <span>
          {fmt(mm(model.size[0]))} × {fmt(mm(model.size[1]))} × {fmt(mm(model.size[2]))} mm
        </span>
        <span className="part-where" title={`${where}. X and Y are of the lower left corner of its box, from the stock's lower left corner. Change where it lies under Edit, with the part selected.`}>
          {where}
        </span>
      </p>
      {(busy || unread || sits.length > 0 || marks.length > 0) && (
        <p className="part-marks" role="status">
          {busy && <span className="muted">Writing shapes…</span>}
          {unread && <span className="mark warn">{unread}</span>}
          {sits.map((check) => (
            <Tip key={check.kind} className={`mark ${check.refused ? "danger" : "warn"}`} mark={CHECK_MARKS[check.kind]} entry={{ title: CHECK_MARKS[check.kind], text: check.text }} />
          ))}
          {marks.map((m) =>
            m.go ? (
              // A mark that leads to shapes: a click lights them in the drawing, the sentence behind it in a tip beside.
              <span key={m.text} className="part-mark-go">
                <button type="button" className={`link${m.quiet ? "" : " mark warn"}`} onClick={() => runGo(m.go!, { arranging, activeStepId }, dispatch, project.id)}>
                  {m.text}
                </button>
                <Tip entry={{ title: m.text, text: m.title }} label={`About: ${m.text}`} />
              </span>
            ) : (
              <Tip key={m.text} className={m.quiet ? "muted" : "mark warn"} mark={m.text} entry={{ title: m.text, text: m.title }} />
            ),
          )}
        </p>
      )}
      {card.state === "unchecked" && (
        <p className="part-marks">
          <Tip className="mark warn" mark={card.text} entry={{ title: card.text, text: card.title }} />
          {card.bring && (
            <button type="button" className="link" title={ADD_PART_TITLE} onClick={addPart}>
              Bring the file…
            </button>
          )}
        </p>
      )}
      {card.state === "checked" && (
        <ul className="part-rows">
          {card.lines.map((line) => (
            <CardRow key={line.key} line={line} go={(go) => runGo(go, { arranging, activeStepId }, dispatch, project.id)} />
          ))}
        </ul>
      )}
      <GrooveRows model={model} />
      <UnreachedRows model={model} />
    </div>
  );
}

/** One row of a card: a link where it leads somewhere, with the sentence behind it in a tip that can be tapped. */
export function CardRow({ line, go }: { line: CardLine; go: (to: Go) => void }) {
  const text = line.tone === "check" ? `▲ ${line.text}` : line.text;
  const className = line.tone === "check" ? "mark warn" : line.tone === "quiet" ? "muted" : "";
  const to = line.go;
  const table = line.table;
  if (table) return <JoinedRows line={line} table={table} text={text} go={go} />;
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

/**
 * The row of what still joins a part: its words open the table of places, the "?" and "Show" stay on that line, and the table lies
 * under them. A click on a row of the table goes to the stock at the end and rings the place in the 3D view; a second one clears it.
 */
function JoinedRows({ line, table, text, go }: { line: CardLine; table: JoinedTable; text: string; go: (to: Go) => void }) {
  const { arranging, activeStepId, ringedPlace } = useApp();
  const dispatch = useDispatch();
  const [open, setOpen] = useState(false);
  const to = line.go;
  const id = useId();
  return (
    <li className="joined">
      <button type="button" className="link joined-head" aria-expanded={open} aria-controls={id} onClick={() => setOpen(!open)}>
        {open ? "▾" : "▸"} {text}
      </button>
      {line.title && <Tip entry={{ title: line.text, text: line.title }} label={`About: ${line.text}`} />}
      {to && (
        <button type="button" className="link" onClick={() => go(to)}>
          Show
        </button>
      )}
      {open && (
        <table className="joined-table" id={id}>
          <thead>
            <tr>
              <th scope="col">What holds it</th>
              <th scope="col">How thick</th>
            </tr>
          </thead>
          <tbody>
            {table.rows.map((row, i) => {
              const on = ringedPlace?.model === table.model && ringedPlace.place === i;
              return (
                <tr key={i} className={on ? "ringed" : undefined}>
                  <td>
                    <button
                      type="button"
                      className="link joined-pick"
                      aria-pressed={on}
                      title={on ? "Clear the ring in the 3D view" : "Ring this place in the 3D view"}
                      onClick={() => ringClickActions(table, i, to, ringedPlace, { arranging, activeStepId }).forEach(dispatch)}
                    >
                      {row.what}
                      <span className="muted">{row.at}</span>
                    </button>
                  </td>
                  <td>{row.thick}</td>
                </tr>
              );
            })}
            {table.more > 0 && (
              <tr className="muted">
                <td colSpan={2}>And {table.more} more {table.more === 1 ? "place" : "places"}</td>
              </tr>
            )}
          </tbody>
        </table>
      )}
    </li>
  );
}

/**
 * The foot of the layers, where the drawing has parts: the state of the stock, once for all of them, with the button that works it
 * out; and behind "More", the smallest difference from a part that is said.
 */
export function PartsFoot({ stock, busy, workOut }: { stock: StockSaid | null; busy: boolean; workOut: () => void }) {
  const { project } = useApp();
  const dispatch = useDispatch();
  return (
    <footer className="layers-foot">
      {stock && (
        <p className="layers-stock" role="status">
          <span className={stock.warn ? "mark warn" : "muted"} title={stock.warn ? undefined : stock.title}>
            {stock.text}
          </span>
          {stock.warn && <Tip entry={{ title: stock.text, text: stock.title }} label={`About: ${stock.text}`} />}
          <button type="button" className="link" disabled={busy} onClick={workOut}>
            {busy ? "Working…" : stock.action}
          </button>
        </p>
      )}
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
    </footer>
  );
}
