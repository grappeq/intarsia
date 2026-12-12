// The cut of a step tied to the model, in its panel: where its heights come
// from, a row to a shape with what the core cuts of it, what is left above
// the floors, and how far round the part a Pocket on its outline clears. In place of
// the depth and start fields of a step cut to its own numbers.

import { Fragment, useEffect, useId, useMemo, useRef, useState } from "react";
import { core } from "../core/client";
import type { Feature, FromModel, Step } from "../core/types";
import { cutTable, cutsHeading, hotRowSelector, isHot, scrollToSee, ownWords, sayingsByShape, type CutsAnswer, type RowEnd, type RowWidth } from "../model/cuts";
import { deepestTyped, fieldTaken, fieldText, withDepth } from "../model/depths";
import { MOST_WIDTH, plainField, widthTaken, withWidth } from "../model/widths";
import { lostShapes, MARGIN, takesMargin, tieOf, withTie, withoutLost } from "../model/tie";
import { changedCuts, sameCounts, stepsToAsk } from "../model/built";
import { chosenBit, edgeFit } from "../model/edgeBits";
import { MOST_MARGIN } from "../model/features";
import { clearsOf, firstBit, leastDeepest, levelsLine, MOST_ALLOWANCE, MOST_DEEPEST, MOST_START, offersDownToPart, toModelOf, toModelProblem, withClears, withToModelNumber, type ToModelKey } from "../model/downToPart";
import { chooseLevel, LEVEL_LOST, levelRows, levelSpan, levelWords, pointingAt, targetOf, withShapeTakenOut, type Target } from "../model/levels";
import { alikeOffers, alikeWords, focusAfterTakeOut, focusOnRender, focusWhenChanged, rowHeld, tableRows, withShapesAdded, type FocusAfter } from "../model/alike";
import { fmt, resolveTool } from "../state/model";
import { message, useApp, useDispatch } from "../state/store";
import { FIELD } from "./fieldLabels";
import { HelpTip } from "./HelpTip";
import { NumberField } from "./NumberField";

/** What is known of a step's cuts: the core's answer, and whether it is for the project as it is now. */
export interface KnownCuts {
  answer: CutsAnswer | null;
  fresh: boolean;
}

/**
 * The core's cuts of a step tied to the model, asked again whenever the project changes: they hang on the shapes, the stock and
 * the other tied steps. What was known is kept for the step while it stays tied, marked not fresh until the new answer comes; it
 * is forgotten when the step is untied, or another step is shown.
 */
export function useStepCuts(step: Step, on: boolean): KnownCuts {
  const { project } = useApp();
  const [known, setKnown] = useState<{ stepId: string; project: unknown; answer: CutsAnswer | null } | null>(null);
  useEffect(() => {
    if (!on) {
      setKnown(null);
      return;
    }
    let current = true;
    core
      .call("stepCuts", project, step.id)
      .then((answer) => current && setKnown({ stepId: step.id, project, answer }))
      .catch((e: unknown) => current && setKnown({ stepId: step.id, project, answer: { failed: message(e) } }));
    return () => {
      current = false;
    };
  }, [project, step.id, on]);
  const mine = on && known?.stepId === step.id ? known : null;
  return { answer: mine?.answer ?? null, fresh: mine?.project === project };
}

/** How long the project is to stay as it is before the core is asked which steps changed since they were generated, ms: not at every move of a drag. */
const CHANGED_AFTER = 333;

const NONE: ReadonlyMap<string, number> = new Map();

/**
 * By step id, how many shapes of each step generated tied to the model cut otherwise than when it was last generated, as the core
 * says it, for the list's lines. Asked only of the steps with a record (`stepsToAsk`), and not at all where none has one, a third
 * of a second after the project last changed; an answer for an older project is dropped, and nothing is set where nothing changed.
 * A step the core refuses or fails on counts none.
 */
export function useChangedSteps(): ReadonlyMap<string, number> {
  const { project } = useApp();
  const [changed, setChanged] = useState<ReadonlyMap<string, number>>(NONE);
  const keep = (next: ReadonlyMap<string, number>) => setChanged((was) => (sameCounts(was, next) ? was : next));
  useEffect(() => {
    const ids = stepsToAsk(project);
    if (ids.length === 0) {
      keep(NONE);
      return;
    }
    let current = true;
    const timer = setTimeout(() => {
      void Promise.all(
        ids.map((id) =>
          core
            .call("stepCuts", project, id)
            .then((answer) => [id, answer && "cuts" in answer ? changedCuts(answer.cuts).length : 0] as const)
            .catch(() => [id, 0] as const),
        ),
      ).then((counts) => current && keep(new Map(counts.filter(([, n]) => n > 0))));
    }, CHANGED_AFTER);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [project]);
  return changed;
}

/** The leave field, the margin and the rows. `said`: what the last files of the step said, for a mark beside a row they name. */
export function ModelCuts({ step, known, said }: { step: Step; known: KnownCuts; said: string[] }) {
  const { project, tools, hovered } = useApp();
  const dispatch = useDispatch();
  // What a row pointed at last stays marked no longer than the card is shown.
  useEffect(() => () => dispatch({ type: "hoverTarget", target: null }), [dispatch]);
  // A shape pointed at in the drawing brings its row into view, but not while the pointer is over the table itself. Only the
  // panel's own scrolling box moves, never the page: in a narrow window the panel lies under the drawing, and the page moved
  // would move the drawing from under the pointer.
  const body = useRef<HTMLTableSectionElement>(null);
  const overTable = useRef(false);
  useEffect(() => {
    if (!hovered || overTable.current) return;
    const row = body.current?.querySelector<HTMLElement>(hotRowSelector(hovered));
    const box = row ? scrollingBox(row) : null;
    if (!row || !box) return;
    const inside = box.getBoundingClientRect();
    const top = inside.top + box.clientTop;
    const to = scrollToSee(row.getBoundingClientRect(), { top, bottom: top + box.clientHeight }, box.scrollTop, ROW_MARGIN);
    if (to !== null) box.scrollTop = to;
  }, [hovered]);
  const tie = tieOf(step);
  const design = project.design;
  const clearsName = useId();
  // What a step can add of shapes alike: asked again only when what it depends on changes.
  const offers = useMemo(() => alikeOffers(step, design), [step.regionIds, step.task.type, tie !== undefined, design]); // eslint-disable-line react-hooks/exhaustive-deps
  // Where the focus goes once the button it was on is gone: a row's X, of a shape or a level, or the heading.
  const heading = useRef<HTMLParagraphElement>(null);
  const focusTo = useRef<FocusAfter | null>(null);
  useEffect(() => {
    // Used by the render that shows the step changed, or dropped: a change that changed nothing moves no focus later.
    const to = focusOnRender(focusTo.current, step);
    focusTo.current = null;
    if (!to) return;
    const x = to.row === null ? null : body.current?.querySelector<HTMLElement>(`${hotRowSelector(to.row)} .row-x`);
    (x ?? heading.current)?.focus();
  });
  if (!tie) return null;
  const setTie = (change: Partial<FromModel>) => {
    const next: FromModel = { ...tie, ...change };
    // What is at its usual value is left out, as the file leaves it out.
    if (!next.leave) delete next.leave;
    if (next.margin === MARGIN) delete next.margin;
    dispatch({ type: "updateStep", id: step.id, update: (j) => withTie(j, next) });
  };
  // A chamfer's edges, held against the bits of the tool list and the step's own, as the core holds them when it builds the step.
  const chosen = step.task.type === "chamfer" ? chosenBit(step.task.toolId, project, tools) : undefined;
  // As wide as it is cut: the width typed, else the part's.
  const fitOf =
    step.task.type === "chamfer"
      ? (feature: Feature | undefined, cut: { width?: number }) => edgeFit(feature?.edge && { ...feature.edge, width: cut.width ?? feature.edge.width }, tools, chosen, project.base.material)
      : undefined;
  const table = cutTable(step, design, known.answer, known.fresh, project.base.thickness, fitOf);
  // The step's own width, for the plain edges it holds that have none typed: its field, the most it may be, and why it is not used.
  const plain = plainField(step, design, known.answer && "cuts" in known.answer ? known.answer.cuts : null, chosen?.kind === "corner_round" && (chosen.cornerRadius ?? 0) > 0);
  const regions = new Map((design?.regions ?? []).map((r) => [r.id, r]));
  const parts = [...new Set(step.regionIds.map((id) => regions.get(id)?.feature?.model).filter((m): m is number => m !== undefined))]
    .map((id) => design?.models?.find((m) => m.id === id)?.name)
    .filter((name): name is string => name !== undefined);
  const lost = lostShapes(step, design);
  // The tools' names, which a sentence gives in quotes and which may hold "shape 3" or an inch mark of their own.
  const marks = sayingsByShape(said, [...tools, ...project.tools].map((tool) => tool.name));
  // What is left above the floors is for floors: a chamfer shapes its edge whole. The margin is a Pocket's on the outline.
  const leaves = step.task.type !== "chamfer";
  const open = takesMargin(step, design);
  // A row pointed at marks its shape, or its level, in the drawing and the 3D view.
  const point = (target: Target | null) => dispatch({ type: "hoverTarget", target });
  // A pocket on a part's outline clears its flat levels or down to the part; one with `toModel` on shapes it cannot hold is said so.
  const pocket = step.task.type === "pocket";
  const offersPart = offersDownToPart(step, design);
  const toModel = toModelOf(step);
  const down = clearsOf(step) === "part" && offersPart;
  const badPart = toModel !== undefined && !offersPart;
  const setClears = (clears: "levels" | "part") => dispatch({ type: "updateStep", id: step.id, update: (j) => withClears(j, clears) });
  const setNumber = (key: ToModelKey, v: number | undefined) => dispatch({ type: "updateStep", id: step.id, update: (j) => withToModelNumber(j, key, v) });
  const bit = firstBit(step, step.task.type === "pocket" ? resolveTool(step.task.clearingToolIds[0] ?? null, tools, project) : undefined, project.base.material);
  const outlineCuts = known.answer && "cuts" in known.answer ? known.answer.cuts.filter((cut) => step.regionIds.includes(cut.shape)) : null;
  const levels = down ? levelsLine(outlineCuts, bit) : null;
  const problem = down ? toModelProblem(toModel) : null;
  // A depth typed for a shape, or taken out: the part's own typed again is none.
  const typeDepth = (shape: number, depth: number | undefined, own: number | null) =>
    dispatch({ type: "updateStep", id: step.id, update: (j) => withDepth(j, shape, depth, own) });
  // A bevel's width typed for an edge, or taken out: the part's own typed again is none.
  const typeWidth = (shape: number, width: number | undefined, own: number) =>
    dispatch({ type: "updateStep", id: step.id, update: (j) => withWidth(j, shape, width, own) });
  // A shape taken out, as a click on it in the drawing takes it out, with what the step holds of it alone.
  const takeShape = (shape: number) => {
    const rows = tableRows(step, design, table.rows.map((row) => row.shape));
    focusTo.current = focusWhenChanged(focusAfterTakeOut(rows, { shape }, (row) => row.shape !== shape), step, withShapeTakenOut(step, design, shape));
    point(null);
    dispatch({ type: "updateStep", id: step.id, update: (j) => withShapeTakenOut(j, design, shape) });
  };
  // The shapes alike to a picked one, put in all at once, as clicks in the drawing put them in.
  const addShapes = (shape: number, ids: number[]) => {
    focusTo.current = focusWhenChanged({ shape }, step, design ? withShapesAdded(step, design, ids) : step);
    point(null);
    dispatch({ type: "updateStep", id: step.id, update: (j) => (design ? withShapesAdded(j, design, ids) : j) });
  };
  // A level taken out, with the outline where it was its last: the focus by the same rule as a shape's.
  const levelTakenOut = (j: Step, shape: number, key: string): Step => {
    const chosen = design ? chooseLevel(j, design, { shape, key }, "take") : null;
    return chosen && "step" in chosen ? chosen.step : j;
  };
  const takeLevel = (shape: number, key: string) => {
    const after = levelTakenOut(step, shape, key);
    focusTo.current = focusWhenChanged(focusAfterTakeOut(tableRows(step, design, table.rows.map((row) => row.shape)), { shape, key }, (row) => rowHeld(after, design, row)), step, after);
    point(null);
    dispatch({ type: "updateStep", id: step.id, update: (j) => levelTakenOut(j, shape, key) });
  };

  return (
    <>
      <p className="derived" ref={heading} tabIndex={-1}>
        {cutsHeading(step.task.type, parts)}
        <HelpTip topic="fromModel" />
      </p>
      {pocket && (offersPart || badPart) && (
        <div className="field">
          <div className="row">
          <div className="row" role="radiogroup" aria-label="How the pocket clears">
            <label className="check">
              <input type="radio" name={clearsName} checked={!down} onChange={() => setClears("levels")} disabled={badPart} />
              Its flat levels
            </label>
            <label className="check">
              <input type="radio" name={clearsName} checked={down} onChange={() => setClears("part")} disabled={badPart} />
              Down to the part
            </label>
          </div>
          <HelpTip topic="toModelChoice" />
          </div>
        </div>
      )}
      {badPart && (
        <p className="hint warn">
          Down to the part is for a part's outline only.{" "}
          <button type="button" className="link" onClick={() => setClears("levels")}>
            Take it away
          </button>
        </p>
      )}
      {down && (
        <>
          <div className="row">
            <NumberField {...FIELD.toModelLeave} unit="mm" min={0} max={MOST_ALLOWANCE} value={toModel?.allowance ?? 0} onChange={(v) => v !== undefined && setNumber("allowance", v)} />
            <NumberField {...FIELD.toModelStart} unit="mm" min={0} max={MOST_START} value={toModel?.start ?? 0} onChange={(v) => v !== undefined && setNumber("start", v)} />
          </div>
          <div className="row">
            <NumberField
              {...FIELD.toModelDeepest}
              unit="mm"
              optional
              placeholder="the part"
              min={leastDeepest(toModel)}
              max={MOST_DEEPEST}
              value={toModel?.deepest}
              hint={problem ?? undefined}
              onChange={(v) => setNumber("deepest", v)}
            />
            <span />
          </div>
          {levels && <p className="hint">{levels}</p>}
        </>
      )}
      {plain && step.task.type === "chamfer" && (
        <div className="row">
          <NumberField
            {...FIELD.plainWidth}
            unit="mm"
            min={0.001}
            max={plain.most ?? MOST_WIDTH}
            value={step.task.width}
            deferred
            disabled={plain.off !== null}
            hint={plain.off ?? undefined}
            onChange={(v) => v !== undefined && dispatch({ type: "updateStep", id: step.id, update: (j) => (j.task.type === "chamfer" ? { ...j, task: { ...j.task, width: v } } : j) })}
          />
          <span />
        </div>
      )}
      {!down && table.rows.length > 0 && (
        <table
          className={`cut-table model-cuts${table.rows.some((row) => row.end?.from || row.width?.before) ? " with-from" : ""}${table.dim ? " dim" : ""}`}
          aria-busy={table.dim || undefined}
          onPointerEnter={() => (overTable.current = true)}
          onPointerLeave={() => (overTable.current = false)}
        >
          <thead>
            <tr>
              <th scope="col">Shape</th>
              <th scope="col">{table.heading ?? ""}</th>
              <th scope="col" className="take-out" aria-label="Take out" />
            </tr>
          </thead>
          <tbody ref={body}>
            {table.rows.map((row) => {
              const notes = marks.get(row.shape) ?? [];
              const alike = offers.get(row.shape);
              return (
                <Fragment key={row.shape}>
                <tr
                  data-shape={row.shape}
                  className={[row.nothing || row.lost ? "off" : "", row.changed ? "changed" : "", row.unfit ? "warn" : "", isHot(hovered, row.shape) ? "hot" : ""].filter(Boolean).join(" ") || undefined}
                  {...pointingAt(point, { shape: row.shape })}
                >
                  <td>{row.shape}</td>
                  <td title={row.title}>
                    {row.end ? (
                      <EndCell step={step} shape={row.shape} end={row.end} after={row.after} thickness={project.base.thickness} onType={typeDepth} />
                    ) : row.width ? (
                      <WidthCell step={step} shape={row.shape} width={row.width} after={row.after} onType={typeWidth} />
                    ) : (
                      row.text
                    )}
                    {notes.length > 0 && (
                      <span className="mark warn" title={notes.join("\n")}>
                        see below
                      </span>
                    )}
                    {alike && (
                      <button
                        type="button"
                        className="tool quiet alike"
                        title={alikeWords(alike.length).title}
                        aria-label={alikeWords(alike.length, row.shape).aria}
                        onClick={() => addShapes(row.shape, alike)}
                        onMouseEnter={() => point(targetOf(alike))}
                        onMouseLeave={() => point({ shape: row.shape })}
                        onFocus={() => point(targetOf(alike))}
                        onBlur={() => point(null)}
                      >
                        {alikeWords(alike.length).label}
                      </button>
                    )}
                  </td>
                  <td className="take-out">
                    <button type="button" className="row-x" onClick={() => takeShape(row.shape)} aria-label={`Take shape ${row.shape} out`} title="Take this shape out">
                      ×
                    </button>
                  </td>
                </tr>
                {/* The levels picked of a part's outline, one short row each. */}
                {levelRows(step, design, row.shape).map(({ key, area }) => {
                  const words = area ? levelWords(area, project.base.thickness) : "Level lost";
                  return (
                    <tr
                      key={key}
                      data-shape={row.shape}
                      data-key={key}
                      className={`level-row${area ? "" : " off"}${isHot(hovered, row.shape, key) ? " hot" : ""}`}
                      {...pointingAt(point, { shape: row.shape, key })}
                    >
                      <td />
                      <td title={area ? undefined : LEVEL_LOST}>
                        {words}
                        {area && <span className="level-span"> · {levelSpan(area, project.base.thickness)}</span>}
                      </td>
                      <td className="take-out">
                        <button type="button" className="row-x" onClick={() => takeLevel(row.shape, key)} aria-label={`Take ${words.toLowerCase()} out`} title="Take this level out">
                          ×
                        </button>
                      </td>
                    </tr>
                  );
                })}
                </Fragment>
              );
            })}
          </tbody>
        </table>
      )}
      {table.said.map((text) => (
        <p key={text} className={`hint warn${table.dim ? " dim" : ""}`}>
          {text}
        </p>
      ))}
      {lost.length > 0 && (
        <p className="hint warn">
          {lost.length === 1 ? "1 shape lost" : `${lost.length} shapes lost`}{" "}
          <button type="button" className="link" onClick={() => dispatch({ type: "updateStep", id: step.id, update: (j) => withoutLost(j, design) })}>
            Take lost shapes out
          </button>
        </p>
      )}
      {(down ? open : leaves || open) && (
        <div className="row">
          {leaves && !down && (
            <NumberField
              label="Leave above the floors"
              unit="mm"
              min={0}
              max={10}
              value={tie.leave ?? 0}
              help="leaveAbove"
              onChange={(v) => v !== undefined && setTie({ leave: v })}
            />
          )}
          {open && (
            <NumberField
              label={FIELD.clearRound.label}
              unit="mm"
              min={0}
              max={MOST_MARGIN}
              value={tie.margin ?? MARGIN}
              help="margin"
              onChange={(v) => v !== undefined && setTie({ margin: v })}
            />
          )}
          {!(leaves && !down && open) && <span />}
        </div>
      )}
      {leaves && !down && tie.leave ? (
        <p className="hint" title="A cut to the part's own bottom, its outline or a way through it, is cut to that bottom: nothing is left above it.">
          {fmt(tie.leave)} mm on each floor · none on the outline or ways through
        </p>
      ) : null}
    </>
  );
}

/** Room kept round a row brought into view, px. */
const ROW_MARGIN = 40;

/** The nearest box round `el` that scrolls up and down, short of the page itself; null where only the page does. */
function scrollingBox(el: HTMLElement): HTMLElement | null {
  for (let at = el.parentElement; at && at !== document.body && at !== document.documentElement; at = at.parentElement) {
    const { overflowY } = getComputedStyle(at);
    if ((overflowY === "auto" || overflowY === "scroll") && at.scrollHeight > at.clientHeight) return at;
  }
  return null;
}

/**
 * A row's end: where it starts, as text, the depth in a field, then "mm" and its chip; of a depth typed, a mark and the button that
 * gives the part's own back. What is typed is taken on Enter or on leaving the field, Escape puts it back; empty, or the part's own,
 * is no depth typed. What is no depth is said under the row, and leaving the field puts back what the step holds.
 */
function EndCell({ step, shape, end, after, thickness, onType }: { step: Step; shape: number; end: RowEnd; after?: string; thickness: number; onType: (shape: number, depth: number | undefined, own: number | null) => void }) {
  const shown = fieldText(end.value);
  const [text, setText] = useState(shown);
  const [refused, setRefused] = useState<string | null>(null);
  useEffect(() => {
    setText(shown);
    setRefused(null);
  }, [shown]);
  const revert = () => {
    setText(shown);
    setRefused(null);
  };
  // Enter, then leaving the field, takes it once: the second finds the step as typed, and does nothing.
  const commit = (leaving: boolean) => {
    const taken = fieldTaken(step, shape, text, shown, end.own, end.value, thickness, leaving);
    setText(taken.text);
    setRefused(taken.refused);
    if (taken.change) onType(shape, taken.change.depth, end.own);
  };
  return (
    <>
    <span className="cut-end">
      {/* Where it starts, in a slot of its own, so that every field of the table stands in one column. */}
      <span className="from">{end.from}</span>
      {/* The field, "mm" and its chips on one line: what comes before goes on the line above where the panel is narrow. */}
      <span className="cut-field">
      <input
        type="text"
        inputMode="decimal"
        className={`cell-in depth-in${end.typed ? " typed" : ""}`}
        value={text}
        title={end.title}
        aria-label={`Shape ${shape}, depth in mm, at most ${fmt(deepestTyped(thickness))}`}
        aria-invalid={refused !== null}
        aria-describedby={refused !== null ? `depth-refused-${shape}` : undefined}
        onChange={(e) => setText(e.target.value)}
        onBlur={() => commit(true)}
        onKeyDown={(e) => {
          if (e.key === "Enter") commit(false);
          else if (e.key === "Escape") {
            revert();
            e.stopPropagation();
          }
        }}
      />
      <span>mm</span>
      {end.chip && <span className={`chip${end.chip.warn ? " warn" : ""}`}>{end.chip.text}</span>}
      {end.typed && <span className="chip typed">typed</span>}
      </span>
      {end.typed && (
        <button type="button" className="link" onClick={() => onType(shape, undefined, end.own)} title="Take the part's depth again">
          {ownWords(end.own)}
        </button>
      )}
      {after && <span className="was">{after}</span>}
    </span>
    {refused !== null && (
      <span className="cut-refused" id={`depth-refused-${shape}`} role="alert">
        {refused}
      </span>
    )}
    </>
  );
}

/**
 * A chamfer's row: its bevel's width in a field, then "mm", and of a width typed a chip and the button that gives the part's own
 * back, then the bit and the rest. Taken as a depth field takes its text; a rounding refuses any width, said under the row as a
 * width that is no number is.
 */
function WidthCell({ step, shape, width, after, onType }: { step: Step; shape: number; width: RowWidth; after?: string; onType: (shape: number, width: number | undefined, own: number) => void }) {
  const shown = fmt(width.value);
  const [text, setText] = useState(shown);
  const [refused, setRefused] = useState<string | null>(null);
  useEffect(() => {
    setText(shown);
    setRefused(null);
  }, [shown]);
  const revert = () => {
    setText(shown);
    setRefused(null);
  };
  const edge = { angle: width.rounded ? undefined : 0, width: width.own };
  const commit = (leaving: boolean) => {
    const taken = widthTaken(step, shape, text, shown, edge, leaving, width.most);
    setText(taken.text);
    setRefused(taken.refused);
    if (taken.change) onType(shape, taken.change.width, width.own);
  };
  return (
    <>
      <span className="cut-end">
        <span className="from">{width.before}</span>
        <span className="cut-field">
        <input
          type="text"
          inputMode="decimal"
          className={`cell-in depth-in${width.typed ? " typed" : ""}`}
          value={text}
          title={
            width.rounded
              ? "A rounding is as wide as its bit's radius."
              : width.ownIs === "Step's"
                ? "The bevel's width seen from above, mm, for this edge alone: the step's width for plain edges until one is typed."
                : "The bevel's width seen from above, mm: wider than the part's is asked for, and no cut into the part."
          }
          aria-label={`Shape ${shape}, bevel width in mm, at most ${fmt(width.most?.most ?? MOST_WIDTH)}`}
          aria-invalid={refused !== null}
          aria-describedby={refused !== null ? `width-refused-${shape}` : undefined}
          onChange={(e) => setText(e.target.value)}
          onBlur={() => commit(true)}
          onKeyDown={(e) => {
            if (e.key === "Enter") commit(false);
            else if (e.key === "Escape") {
              revert();
              e.stopPropagation();
            }
          }}
        />
        <span>mm</span>
        {width.typed && <span className="chip typed">typed</span>}
        </span>
        {width.typed && (
          <button type="button" className="link" onClick={() => onType(shape, undefined, width.own)} title={width.ownIs === "Step's" ? "Take the step's width again" : "Take the part's width again"}>
            {ownWords(width.own, width.ownIs)}
          </button>
        )}
        {width.rest && <span className="was">{width.rest}</span>}
        {after && <span className="was">{after}</span>}
      </span>
      {refused !== null && (
        <span className="cut-refused" id={`width-refused-${shape}`} role="alert">
          {refused}
        </span>
      )}
    </>
  );
}
