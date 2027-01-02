// What the layers say of the parts of the 3D models: a part's row, opened, with its size, where it lies, its marks and what the list
// came to for it; and the foot of the list, which says the state of the stock once for all of them.

import { useGrooveLines } from "./GrooveFields";
import { useEffect, useId, useMemo, useState, useSyncExternalStore } from "react";
import type { Design, PlacedModel } from "../core/types";
import { featureNotes } from "../model/live";
import { unreadMark } from "../model/marks";
import type { JoinedTable } from "../model/between";
import { cardGroups, type CardRowData } from "../model/cardGroups";
import { partWhereRows, ringClickActions, type CardLine, type Go } from "../model/partCard";
import { hasSlantTurn } from "../model/slant";
import { fitsLowered } from "../model/unlaid";
import { reachedAll, unreachedTotal } from "../model/unreachedRows";
import { useUnreached } from "../model/useUnreached";
import { runGo } from "./runGo";
import { UnreachedRows } from "./UnreachedRows";
import { partsSaid, type PartSaid, type StockSaid } from "../model/partRow";
import { SMALLEST_SAID_RANGE, smallestSaid, withSmallestSaid } from "../model/smallest";
import { useModelChecks } from "../model/useModelChecks";
import { useOutlines, useParts } from "../model/useOutlines";
import { writing, writingKey } from "../model/writing";
import { partName } from "../model/scaledPart";
import { sizeShown } from "../model/madeShape";
import { useFileActions } from "../state/files";
import { fmt } from "../state/model";
import { useApp, useDispatch } from "../state/store";
import { pickTextFiles } from "../util/files";
import { cardTipEntry } from "./cardTipPictures";
import { cardTip } from "../model/cardTips";
import { Tip } from "./HelpTip";
import { NumberField } from "./NumberField";
import { useWorkOut } from "./Timeline";
import "./partCard.css";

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

/** A part's row, opened: its size, then what needs a look, what is left, what holds it and what was cut as drawn, and its facts folded away (`cardGroups`). Facts and marks only: the sentences are behind each "?". */
export function PartDetail({ model, said }: { model: PlacedModel; said: PartSaid }) {
  const { arranging, activeStepId, project, timeline } = useApp();
  const dispatch = useDispatch();
  const addPart = useAddPart();
  const grooves = useGrooveLines(model);
  const unreached = useUnreached(project, model, timeline);
  const size = sizeShown(model, useParts([model]).get(partName(model))?.made);
  const { card, marks, sits, unread, writing: busy } = said;
  const groups = cardGroups({
    card,
    marks,
    sits,
    unread,
    writing: busy,
    grooves,
    unreached: unreachedTotal(unreached, hasSlantTurn(project)) !== null ? "missed" : reachedAll(unreached) !== null ? "reached" : null,
    where: partWhereRows(model),
    heights: {
      high: `${fmt(mm(size[2]))} mm`,
      lift: (model.lift ?? 0) > 0 ? `${fmt(mm(model.lift!))} mm` : undefined,
      stock: `${fmt(mm(project.base.thickness))} mm`,
      fitsLowered: fitsLowered(model, project.base.thickness),
    },
  });
  const go = (to: Go) => runGo(to, { arranging, activeStepId }, dispatch, project.id);
  const rows = (list: CardRowData[]) =>
    list.map((row) => (row.source.of === "unreached" ? <li key={row.id}>{<UnreachedRows model={model} />}</li> : <CardRow key={row.id} row={row} go={go} addPart={addPart} />));
  return (
    <div id={`part-detail-${model.id}`} className="part-detail" role="group" aria-label={`About ${model.name}`}>
      <p className="part-size muted">
        {fmt(mm(size[0]))} × {fmt(mm(size[1]))} × {fmt(mm(size[2]))} mm
      </p>
      {groups.quiet.length > 0 && <ul className="card-rows">{rows(groups.quiet)}</ul>}
      {(
        [
          ["look", "Needs a look"],
          ["left", "Material left"],
          ["holding", "Holding"],
          ["drawn", "Cut as drawn"],
        ] as const
      ).map(([key, title]) =>
        groups[key].length > 0 ? (
          <div key={key} className="card-group" role="group" aria-labelledby={`part-${model.id}-${key}`}>
            <h4 id={`part-${model.id}-${key}`}>{title}</h4>
            <ul className="card-rows">{rows(groups[key])}</ul>
          </div>
        ) : null,
      )}
      {groups.other.length > 0 && <ul className="card-rows card-group">{rows(groups.other)}</ul>}
      {groups.details.length > 0 && (
        <details className="card-group">
          <summary>Part details</summary>
          <ul className="card-rows">{rows(groups.details)}</ul>
        </details>
      )}
    </div>
  );
}

/** The "?" of a row: in plain words with a picture what its sentence says (`cardTip`). A row with nothing to say has none. */
export function RowTip({ row }: { row: CardRowData }) {
  const { project } = useApp();
  const tip = cardTip(row, { axis: project.base.held === "axis" });
  if (!tip) return <span />;
  return <Tip entry={cardTipEntry(tip)} label={`About: ${row.text}`} />;
}

/** What a row shows: its words at the left, its value at the right, and a ▲ before a warning. */
function RowWords({ row }: { row: CardRowData }) {
  return (
    <>
      <span className="card-label">
        {(row.tone === "warn" || row.tone === "danger") && <span aria-hidden="true">▲ </span>}
        <span className="card-words">{row.label}</span>
      </span>
      {row.value && <span className="card-value">{row.value}</span>}
    </>
  );
}

/** How a row looks: a warning in a box of its colour, a quiet one grey. */
function rowClass(row: CardRowData): string {
  return ["card-row", row.tone === "warn" || row.tone === "danger" ? `boxed ${row.tone}` : "", row.tone === "quiet" ? "muted" : ""].filter(Boolean).join(" ");
}

/** A button's name where its words are set apart: the whole line, with the ▲ of a warning of the card. */
const rowName = (row: CardRowData) => (row.source.of === "line" && row.source.line.tone === "check" ? `▲ ${row.text}` : row.text);

/** One row: a button where it leads somewhere, with the sentence behind it in a "?" at its right. */
export function CardRow({ row, go, addPart }: { row: CardRowData; go: (to: Go) => void; addPart: () => void }) {
  const { source } = row;
  if (source.of === "line" && source.line.table) return <JoinedRows row={row} line={source.line} table={source.line.table} go={go} />;
  const to = source.of === "line" ? source.line.go : source.of === "mark" ? source.mark.go : undefined;
  return (
    <li className={rowClass(row)}>
      {to ? (
        <button type="button" className="link card-main" aria-label={rowName(row)} onClick={() => go(to)}>
          <RowWords row={row} />
        </button>
      ) : (
        <span className="card-main" role={row.help === "writing" || row.help === "file-unread" ? "status" : undefined}>
          <RowWords row={row} />
        </span>
      )}
      <RowTip row={row} />
      {source.of === "unchecked" && source.bring && (
        <button type="button" className="link card-bring" title={ADD_PART_TITLE} onClick={addPart}>
          Bring the file…
        </button>
      )}
    </li>
  );
}

/**
 * The row of what still joins a part: its words open the table of places, "Show" and the "?" stay on that line, and the table lies
 * under them. A click on a row of the table goes to the stock at the end and rings the place in the 3D view; a second one clears it.
 */
function JoinedRows({ row: card, line, table, go }: { row: CardRowData; line: CardLine; table: JoinedTable; go: (to: Go) => void }) {
  const { arranging, activeStepId, ringedPlace } = useApp();
  const dispatch = useDispatch();
  const [open, setOpen] = useState(false);
  const to = line.go;
  const id = useId();
  return (
    <li className={`${rowClass(card)} joined`}>
      <button type="button" className="link card-main" aria-expanded={open} aria-controls={id} aria-label={rowName(card)} onClick={() => setOpen(!open)}>
        <span aria-hidden="true">{open ? "▾" : "▸"}&nbsp;</span>
        <RowWords row={card} />
      </button>
      {to && (
        <button type="button" className="link" onClick={() => go(to)}>
          Show
        </button>
      )}
      <RowTip row={card} />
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
