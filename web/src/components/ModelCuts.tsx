// The cut of a step tied to the model, in its panel: where its heights come
// from, a row to a shape with what the core cuts of it, what is left above
// the floors, and how far round the part a Pocket on its outline clears. In place of
// the depth and start fields of a step cut to its own numbers.

import { Fragment, useEffect, useState } from "react";
import { core } from "../core/client";
import type { Feature, FromModel, Step } from "../core/types";
import { cutTable, cutsHeading, sayingsByShape, type CutsAnswer } from "../model/cuts";
import { lostShapes, MARGIN, takesMargin, tieOf, withTie, withoutLost } from "../model/tie";
import { changedCuts, sameCounts, stepsToAsk } from "../model/built";
import { chosenBit, edgeFit } from "../model/edgeBits";
import { MOST_MARGIN } from "../model/features";
import { chooseLevel, LEVEL_LOST, levelRows, levelSpan, levelWords, pointingAt, type Target } from "../model/levels";
import { ToolIcon } from "./icons";
import { fmt } from "../state/model";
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
  const { project, tools } = useApp();
  const dispatch = useDispatch();
  // What a row pointed at last stays marked no longer than the card is shown.
  useEffect(() => () => dispatch({ type: "hoverTarget", target: null }), [dispatch]);
  const tie = tieOf(step);
  if (!tie) return null;
  const design = project.design;
  const setTie = (change: Partial<FromModel>) => {
    const next: FromModel = { ...tie, ...change };
    // What is at its usual value is left out, as the file leaves it out.
    if (!next.leave) delete next.leave;
    if (next.margin === MARGIN) delete next.margin;
    dispatch({ type: "updateStep", id: step.id, update: (j) => withTie(j, next) });
  };
  // A chamfer's edges, held against the bits of the tool list and the step's own, as the core holds them when it builds the step.
  const chosen = step.task.type === "chamfer" ? chosenBit(step.task.toolId, project, tools) : undefined;
  const fitOf = step.task.type === "chamfer" ? (feature: Feature | undefined) => edgeFit(feature?.edge, tools, chosen, project.base.material) : undefined;
  const table = cutTable(step, design, known.answer, known.fresh, project.base.thickness, fitOf);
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
  const takeLevel = (shape: number, key: string) => {
    point(null);
    dispatch({
      type: "updateStep",
      id: step.id,
      update: (j) => {
        const chosen = design ? chooseLevel(j, design, { shape, key }, "take") : null;
        return chosen && "step" in chosen ? chosen.step : j;
      },
    });
  };

  return (
    <>
      <p className="derived">
        {cutsHeading(step.task.type, parts)}
        <HelpTip topic="fromModel" />
      </p>
      {table.rows.length > 0 && (
        <table className={`cut-table${table.dim ? " dim" : ""}`} aria-busy={table.dim || undefined}>
          <thead>
            <tr>
              <th scope="col">Shape</th>
              <th scope="col">{table.heading ?? ""}</th>
            </tr>
          </thead>
          <tbody>
            {table.rows.map((row) => {
              const notes = marks.get(row.shape) ?? [];
              return (
                <Fragment key={row.shape}>
                <tr className={[row.nothing || row.lost ? "off" : "", row.changed ? "changed" : "", row.unfit ? "warn" : ""].filter(Boolean).join(" ") || undefined} {...pointingAt(point, { shape: row.shape })}>
                  <td>{row.shape}</td>
                  <td title={row.title}>
                    {row.text}
                    {notes.length > 0 && (
                      <span className="mark warn" title={notes.join("\n")}>
                        see below
                      </span>
                    )}
                  </td>
                </tr>
                {/* The levels picked of a part's outline, one short row each. */}
                {levelRows(step, design, row.shape).map(({ key, area }) => {
                  const words = area ? levelWords(area, project.base.thickness) : "Level lost";
                  return (
                    <tr key={key} className={`level-row${area ? "" : " off"}`} {...pointingAt(point, { shape: row.shape, key })}>
                      <td />
                      <td title={area ? undefined : LEVEL_LOST}>
                        {words}
                        {area && <span className="level-span"> · {levelSpan(area, project.base.thickness)}</span>}
                        <button type="button" className="tool quiet" onClick={() => takeLevel(row.shape, key)} aria-label={`Take ${words.toLowerCase()} out`} title="Take this level out">
                          <ToolIcon name="remove" />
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
      {(leaves || open) && (
        <div className="row">
          {leaves && (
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
          {!(leaves && open) && <span />}
        </div>
      )}
      {leaves && tie.leave ? (
        <p className="hint" title="A cut to the part's own bottom, its outline or a way through it, is cut to that bottom: nothing is left above it.">
          {fmt(tie.leave)} mm on each floor · none on the outline or ways through
        </p>
      ) : null}
    </>
  );
}
