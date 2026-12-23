// The cut of a step tied to the model, in its panel: where its heights come
// from, a row to a shape with what the core cuts of it, what is left above
// the floors, and how far round the part a Pocket on its outline clears. In place of
// the depth and start fields of a step cut to its own numbers.

import { Fragment, useEffect, useId, useMemo, useRef, useState } from "react";
import { core } from "../core/client";
import type { Feature, FromModel, Step, StepWood } from "../core/types";
import { oneAtATime, type Asking, samePartsAs } from "../model/oneAtATime";
import { lineFor, lineKey, pointsOf, stripWide, type Line } from "../model/sideView";
import { publishSide } from "../state/sideView";
import { cutRow, cutTable, cutsHeading, hotRowSelector, scrollToSee, ownWords, sayingsByMember, sayingsByShape, type CutRow, type CutsAnswer, type RowWidth } from "../model/cuts";
import { deepestTyped, depthTyped, startTyped, type End, type Member } from "../model/depths";
import { groupFieldTaken, groupsOf, groupWarnings, isPicked, memberId, membersOf, membersOfGroup, partsWords, pickedRow, readOnlyEnds, slopeGroups, withGroupEndOwn, withGroupGivenBack, withGroupTakenOut, type Group } from "../model/groups";
import { MOST_WIDTH, plainField, widthTaken, withWidth } from "../model/widths";
import { lostShapes, MARGIN, takesMargin, tieOf, withTie, withoutLost } from "../model/tie";
import { changedCuts, sameCounts, stepsToAsk } from "../model/built";
import { edgeHeld } from "../model/rowWarnings";
import { chosenBit, edgeFit } from "../model/edgeBits";
import { MOST_MARGIN } from "../model/features";
import { clearsOf, DOWN_TO_PART_ONLY, firstBit, heldToLine, holdsSlope, leastDeepest, levelsLine, MOST_ALLOWANCE, MOST_DEEPEST, MOST_START, offersDownToPart, SLOPE_DOWN_ONLY, toModelOf, toModelProblem, withClears, withToModelNumber, type ToModelKey } from "../model/downToPart";
import { LEVEL_LOST, levelRows, pointedLevel, pointedWhole, pointingAt, targetOf, targetOfMembers, withShapeTakenOut, type Target } from "../model/levels";
import { pieceOffers, pieceTarget, pieceWords, withPiecesAdded, type PieceOffer } from "../model/pieceOffers";
import { alikeOffers, alikeWords, focusAfterTakeOut, focusOnRender, focusWhenChanged, withShapesAdded, type FocusAfter, type TableRow } from "../model/alike";
import { faceUpAt, sideAt, slantShown } from "../model/shapeFaces";
import { sidesNow } from "../model/sidesNow";
import { useStepWhere } from "../state/useStepThickness";
import { fmt, resolveTool } from "../state/model";
import { useStepSides } from "../state/useStepSides";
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

/** Wood is asked of the core this long after the project last changed, ms: it works the stock out step by step, and may be slow. */
const WOOD_AFTER = 400;
const WOOD_TAG = "stepWood";

/** What `useStepWood` knows: the answer, whether it is of the project as it is now, and whether its line is the one asked for now. */
export interface KnownWood {
  wood: StepWood | null;
  fresh: boolean;
  lineFresh: boolean;
}

/**
 * Where the wood stands over a tied step's shapes and levels, from the core (`stepWood`), for the warnings of its rows and a From that
 * starts where the wood does. Asked a little after what it hangs on last changes, and only after `after` (the cuts have come), and
 * never called off: a call running is let finish and its answer dropped if it is of an older state, and one more is made for the
 * newest, so that no other call to the core is restarted by it. `fresh`: the answer is of the project as it is; the rows and the
 * side view say nothing of the wood until it is. Null while it is not known, and for ever where the core cannot tell (the stock
 * cannot be worked out, or this build of the core has no `stepWood`).
 */
export function useStepWood(step: Step, on: boolean, line: Line | null = null): KnownWood {
  const { project } = useApp();
  const [known, setKnown] = useState<{ stepId: string; along: string; parts: unknown[]; wood: StepWood | null } | null>(null);
  const along = lineKey(line);
  // What the wood hangs on: the drawing, the stock, the steps and the tools. A change of anything else asks nothing.
  const parts = [project.design, project.base, project.steps, project.tools];
  const now = useRef({ on, stepId: step.id, along, line, project, parts });
  now.current = { on, stepId: step.id, along, line, project, parts };
  const asking = useRef<Asking | null>(null);
  if (!asking.current)
    asking.current = oneAtATime(async () => {
      const asked = now.current;
      if (!asked.on) return;
      let wood: StepWood | null = null;
      try {
        wood = await core.work(WOOD_TAG, () => undefined, "stepWood", asked.project, asked.stepId, asked.line ? pointsOf(asked.line) : null);
      } catch {
        wood = null;
      }
      const cur = now.current;
      // Of an older state: dropped, and the call made again for the newest.
      if (!asking.current!.awake()) return;
      if (cur.on && cur.stepId === asked.stepId && cur.along === asked.along && samePartsAs(asked.parts, cur.parts)) setKnown({ stepId: asked.stepId, along: asked.along, parts: asked.parts, wood });
      else if (cur.on) asking.current!.ask();
    });
  useEffect(() => {
    asking.current!.wake();
    return () => asking.current!.rest();
  }, []);
  useEffect(() => {
    if (!on) {
      setKnown(null);
      return;
    }
    // Only the line has moved, another row picked: the stock is at hand in the core, and the answer comes at once.
    const timer = setTimeout(() => asking.current!.ask(), known?.stepId === step.id && samePartsAs(known.parts, parts) ? 0 : WOOD_AFTER);
    return () => clearTimeout(timer);
  }, [on, step.id, along, ...parts]); // eslint-disable-line react-hooks/exhaustive-deps
  if (!on || known?.stepId !== step.id) return { wood: null, fresh: false, lineFresh: false };
  const fresh = samePartsAs(known.parts, parts);
  return { wood: known.wood, fresh, lineFresh: fresh && known.along === along };
}

/** The rows and the margin. `said`: what the last files of the step said, for a mark beside a row they name. */
export function ModelCuts({ step, known, said }: { step: Step; known: KnownCuts; said: string[] }) {
  const { project, tools, hovered, pickedGroup } = useApp();
  const dispatch = useDispatch();
  // What a row pointed at last stays marked, and the group picked stays picked, no longer than the card is shown.
  useEffect(
    () => () => {
      dispatch({ type: "hoverTarget", target: null });
      dispatch({ type: "pickGroup", stepId: step.id, members: null });
    },
    [dispatch, step.id],
  );
  // A shape pointed at in the drawing brings its row into view, but not while the pointer is over the table itself. Only the
  // panel's own scrolling box moves, never the page: in a narrow window the panel lies under the drawing, and the page moved
  // would move the drawing from under the pointer.
  const body = useRef<HTMLTableSectionElement>(null);
  const overTable = useRef(false);
  const tie = tieOf(step);
  const design = project.design;
  // The stock's thickness as the material lies where this step is cut: with an edge up, the depth of the stock along it, not the first lie's.
  const where = useStepWhere(step);
  const thick = where.thickness;
  const type = step.task.type;
  const down = clearsOf(step) === "part" && offersDownToPart(step, design);
  // Wood is of use to a row that takes a start or an end: not a chamfer's, and not a pocket that clears down to the part.
  const rest = step.task.type === "pocket" && step.task.rest === true;
  const cuts = known.answer && "cuts" in known.answer ? known.answer.cuts : null;
  const stock = useMemo(() => ({ width: (design?.width ?? 0) * (design?.scale ?? 1), height: (design?.height ?? 0) * (design?.scale ?? 1) }), [design?.width, design?.height, design?.scale]);
  const pickedNow = pickedGroup?.stepId === step.id ? pickedGroup.members : null;
  // The side view cuts through the first of the picked group, or the first row: found from the cuts alone, so that the wood it is asked
  // along the line does not wait on itself.
  const line = useMemo(() => {
    if (!tie || type === "chamfer" || down || !cuts) return null;
    const row = pickedRow(groupsOf(membersOf(cuts, { step, design, thickness: thick, rest, wood: null }).members), pickedNow ?? []);
    return lineFor(design, row?.members[0] ?? null, stock, project.base.thickness);
  }, [tie, type, down, cuts, step, design, thick, rest, stock, pickedNow, project.base.thickness]);
  // The wood is asked for once the cuts have come, and shown only while it is of the project as it is.
  const woodAnswer = useStepWood(step, tie !== undefined && type !== "chamfer" && !down && known.fresh, line);
  const wood = woodAnswer.fresh ? woodAnswer.wood : null;
  const sideWood = useMemo(() => (wood && !woodAnswer.lineFresh ? { ...wood, line: undefined } : wood), [wood, woodAnswer.lineFresh]);
  // The rows of a pocket, a contour or a drilling: alike shapes and levels together, unless a kind is opened.
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const made = useMemo(() => {
    if (!tie || type === "chamfer" || down || !cuts) return null;
    const { members, plain } = membersOf(cuts, { step, design, thickness: thick, rest, wood });
    return { groups: groupsOf(members, open), plain };
  }, [tie, type, down, cuts, step, design, thick, rest, wood, open]);
  // A pocket down to the part has a row to each of its slopes, their From and To as cut, and none to its outline.
  const slopes = useMemo(
    () => (tie && down && cuts ? slopeGroups(cuts, { step, design, thickness: thick, rest: false, wood: null }, open) : []),
    [tie, down, cuts, step, design, thick, open],
  );
  const groups = made?.groups ?? null;
  // What the side view and the drawing are given of the table while it is shown: the rows, the wood, the line and the bit.
  const sideTool = step.task.type === "pocket" ? resolveTool(step.task.clearingToolIds[0] ?? null, tools, project) : step.task.type === "contour" || step.task.type === "drill" ? resolveTool(step.task.toolId, tools, project) : undefined;
  const sideBit = sideTool && sideTool.diameter > 0 ? { diameter: sideTool.diameter, shank: sideTool.shankDiameter > 0 ? sideTool.shankDiameter : sideTool.diameter, edge: step.task.type === "drill" ? sideTool.fluteLength || null : edgeHeld(step.task.type, sideTool), ...(sideTool.kind === "ball_end" ? { ball: true } : {}) } : null;
  const sideKey = sideBit ? `${sideBit.diameter}|${sideBit.shank}|${sideBit.edge}|${sideBit.ball ?? false}` : "";
  // A contour cuts a strip round its shapes: as wide as its end mill, or as a V-bit or a ball end mill is at the top of the deepest of them.
  const runsOn = step.task.type === "contour" ? step.task.side : null;
  const wide = runsOn && groups ? stripWide(sideTool, Math.max(0, ...groups.map((g) => g.end - g.start))) : 0;
  const strip = useMemo(() => (runsOn ? { wide, side: runsOn } : null), [runsOn, wide]);
  const side = useMemo(
    () => (groups && groups.length > 0 ? { stepId: step.id, groups, wood: sideWood, line, waiting: !woodAnswer.lineFresh, bit: sideBit, strip, thickness: thick, fresh: known.fresh } : null),
    [groups, strip, sideWood, line, woodAnswer.lineFresh, sideKey, step.id, thick, known.fresh], // eslint-disable-line react-hooks/exhaustive-deps
  );
  useEffect(() => publishSide(side), [side]);
  useEffect(() => () => publishSide(null), []);
  const groupHot = (group: Group): boolean => hovered !== null && group.members.some((m) => (m.key === undefined ? pointedWhole(hovered, m.shape) : pointedLevel(hovered, m.shape, m.key)));
  useEffect(() => {
    if (!hovered || overTable.current) return;
    const first = [...(groups ?? []), ...slopes].find(groupHot)?.members[0];
    const row = body.current?.querySelector<HTMLElement>(hotRowSelector(first ? { shape: first.shape, key: first.key } : hovered));
    const box = row ? scrollingBox(row) : null;
    if (!row || !box) return;
    const inside = box.getBoundingClientRect();
    const top = inside.top + box.clientTop;
    const to = scrollToSee(row.getBoundingClientRect(), { top, bottom: top + box.clientHeight }, box.scrollTop, ROW_MARGIN);
    if (to !== null) box.scrollTop = to;
  }, [hovered]); // eslint-disable-line react-hooks/exhaustive-deps
  const clearsName = useId();
  // What a step can add of shapes alike: asked again only when what it depends on changes.
  // Of the face up where the step stands: shapes of another face are none to add.
  const stepSides = useStepSides();
  const sidesThere = sidesNow(stepSides, project.steps);
  const sideThere = sideAt(sidesThere, step.id, project.steps);
  const faceUp = sideThere?.face === null && sideThere.angle !== undefined ? slantShown(sideThere.angle) : (faceUpAt(sidesThere, step.id, project.steps) ?? "top");
  const offers = useMemo(() => alikeOffers(step, design, faceUp), [step.regionIds, step.task.type, tie !== undefined, design, faceUp]); // eslint-disable-line react-hooks/exhaustive-deps
  // What a pocket can add of the pieces of a level it holds some of: by row, asked again as the rows change.
  const pieces = useMemo(() => (groups && !down ? pieceOffers(step, design, groups) : undefined), [groups, down, step, design]);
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
  const table = cutTable(step, design, known.answer, known.fresh, thick, fitOf);
  // The step's own width, for the plain edges it holds that have none typed: its field, the most it may be, and why it is not used.
  const plain = plainField(step, design, cuts, chosen?.kind === "corner_round" && (chosen.cornerRadius ?? 0) > 0);
  const regions = new Map((design?.regions ?? []).map((r) => [r.id, r]));
  const parts = [...new Set(step.regionIds.map((id) => regions.get(id)?.feature?.model).filter((m): m is number => m !== undefined))]
    .map((id) => design?.models?.find((m) => m.id === id)?.name)
    .filter((name): name is string => name !== undefined);
  const lost = lostShapes(step, design);
  // The tools' names, which a sentence gives in quotes and which may hold "shape 3" or an inch mark of their own.
  const toolNames = [...tools, ...project.tools].map((tool) => tool.name);
  const marks = sayingsByShape(said, toolNames);
  const memberMarks = sayingsByMember(said, (groups ?? []).flatMap((g) => g.members), toolNames);
  // The margin is a Pocket's on the outline.
  const marginShown = takesMargin(step, design);
  // A row pointed at marks its shape, or its level, in the drawing and the 3D view.
  const point = (target: Target | null) => dispatch({ type: "hoverTarget", target });
  // A pocket on a part's outline clears its flat levels or down to the part; one with `toModel` on shapes it cannot hold is said so.
  const pocket = step.task.type === "pocket";
  const offersPart = offersDownToPart(step, design);
  const toModel = toModelOf(step);
  const badPart = toModel !== undefined && !offersPart;
  const setClears = (clears: "levels" | "part") => dispatch({ type: "updateStep", id: step.id, update: (j) => withClears(j, clears) });
  const setNumber = (key: ToModelKey, v: number | undefined) => dispatch({ type: "updateStep", id: step.id, update: (j) => withToModelNumber(j, key, v) });
  const bit = firstBit(step, step.task.type === "pocket" ? resolveTool(step.task.clearingToolIds[0] ?? null, tools, project) : undefined, project.base.material);
  // How far the cutting edges of a pocket's first end mill, or a contour's, reach: what it can cut below the wood beside it.
  const edge = edgeHeld(step.task.type, sideTool);
  const outlineCuts = cuts ? cuts.filter((cut) => step.regionIds.includes(cut.shape)) : null;
  const levels = down ? levelsLine(outlineCuts, bit) : null;
  // Held to slopes without their part's outline: it clears only over them and beside them. A slope is cut down to the part only.
  const heldTo = down ? heldToLine(step, design) : null;
  const sloped = pocket && holdsSlope(step, design);
  const problem = down ? toModelProblem(toModel) : null;
  // A bevel's width typed for an edge, or taken out: the part's own typed again is none.
  const typeWidth = (shape: number, width: number | undefined, own: number) =>
    dispatch({ type: "updateStep", id: step.id, update: (j) => withWidth(j, shape, width, own) });
  // A shape taken out, as a click on it in the drawing takes it out, with what the step holds of it alone.
  const takeShape = (shape: number) => {
    const rows = table.rows.map((row) => ({ shape: row.shape }));
    focusTo.current = focusWhenChanged(focusAfterTakeOut(rows, { shape }, (row) => row.shape !== shape), step, withShapeTakenOut(step, design, shape));
    point(null);
    dispatch({ type: "updateStep", id: step.id, update: (j) => withShapeTakenOut(j, design, shape) });
  };
  // A group taken out in one change: its shapes, its levels, and what was typed for them.
  const takeMembers = (members: Member[]) => {
    const after = withGroupTakenOut(step, design, members);
    const rows: TableRow[] = (down ? slopes : (groups ?? [])).map((g) => ({ shape: g.members[0].shape, key: g.members[0].key }));
    focusTo.current = focusWhenChanged(
      focusAfterTakeOut(rows, { shape: members[0].shape, key: members[0].key }, (row) => !members.some((m) => m.shape === row.shape && m.key === row.key) && memberHeld(after, row)),
      step,
      after,
    );
    point(null);
    dispatch({ type: "pickGroup", stepId: step.id, members: null });
    dispatch({ type: "updateStep", id: step.id, update: (j) => withGroupTakenOut(j, design, members) });
  };
  // The shapes alike to a picked one, put in all at once, as clicks in the drawing put them in.
  const addShapes = (shape: number, ids: number[]) => {
    focusTo.current = focusWhenChanged({ shape }, step, design ? withShapesAdded(step, design, ids) : step);
    point(null);
    dispatch({ type: "updateStep", id: step.id, update: (j) => (design ? withShapesAdded(j, design, ids) : j) });
  };
  // The other pieces of a level put in all at once, as a click on them in the drawing puts them in.
  const addPieces = (offer: PieceOffer) => {
    focusTo.current = focusWhenChanged({ shape: offer.shape, key: offer.keys[0] }, step, withPiecesAdded(step, design, offer));
    point(null);
    dispatch({ type: "updateStep", id: step.id, update: (j) => withPiecesAdded(j, design, offer) });
  };
  const pick = (group: Group) => dispatch({ type: "pickGroup", stepId: step.id, members: membersOfGroup(group) });
  // A number typed for one end of every shape or level of a group, as one change: the part's own typed is none typed.
  const typeEnd = (group: Group, end: End, value: number | undefined) => {
    pick(group);
    dispatch({ type: "updateStep", id: step.id, update: (j) => withGroupEndOwn(j, group, end, value, known.fresh) });
  };
  const giveBack = (group: Group) => {
    pick(group);
    dispatch({ type: "updateStep", id: step.id, update: (j) => withGroupGivenBack(j, group) });
  };
  const openKind = (bucket: string) => setOpen((was) => new Set(was.has(bucket) ? [...was].filter((k) => k !== bucket) : [...was, bucket]));
  const takesRows = type === "pocket" || type === "contour" || type === "drill" || type === "thread";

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
              <input type="radio" name={clearsName} checked={!down} onChange={() => setClears("levels")} disabled={badPart || sloped} />
              Its flat levels
            </label>
            <label className="check">
              <input type="radio" name={clearsName} checked={down} onChange={() => setClears("part")} disabled={badPart} />
              Down to the part
            </label>
          </div>
          <HelpTip topic="toModelChoice" />
          </div>
          {sloped && !badPart && <p className="hint">{SLOPE_DOWN_ONLY}</p>}
        </div>
      )}
      {badPart && (
        <p className="hint warn">
          {DOWN_TO_PART_ONLY.slice(0, DOWN_TO_PART_ONLY.indexOf(":"))}.{" "}
          {/* With a slope in it, flat levels would not do either: the other shapes are to be taken out. */}
          {!sloped && (
            <button type="button" className="link" onClick={() => setClears("levels")}>
              Take it away
            </button>
          )}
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
          {heldTo && <p className="hint">{heldTo}</p>}
          {levels && <p className="hint">{levels}</p>}
          {slopes.length > 0 && where.sized !== false && (
            <DepthTable
              step={step}
              groups={slopes}
              readOnly
              plainRows={[]}
              lostLevels={[]}
              thickness={thick}
              dim={table.dim}
              wood={null}
              edge={null}
              hovered={hovered}
              picked={pickedGroup?.stepId === step.id ? pickedGroup.members : []}
              marks={marks}
              memberMarks={sayingsByMember(said, slopes.flatMap((g) => g.members), toolNames)}
              fresh={known.fresh}
              offers={offers}
              open={open}
              body={body}
              overTable={overTable}
              groupHot={groupHot}
              point={point}
              pick={pick}
              typeEnd={typeEnd}
              giveBack={giveBack}
              openKind={openKind}
              takeGroup={(group) => takeMembers(membersOfGroup(group))}
              takeShape={takeShape}
              takeMembers={takeMembers}
              addShapes={addShapes}
            />
          )}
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
      {!down && takesRows && where.sized !== false && groups && made && (groups.length > 0 || made.plain.length > 0) && (
        <DepthTable
          step={step}
          groups={groups}
          plainRows={made.plain.map((cut) => cutRow(cut, regions.get(cut.shape)?.feature, type, thick, null))}
          lostLevels={step.regionIds.flatMap((shape) => levelRows(step, design, shape).filter((row) => !row.area).map((row) => ({ shape, key: row.key })))}
          thickness={thick}
          dim={table.dim}
          wood={wood}
          edge={edge}
          hovered={hovered}
          picked={pickedGroup?.stepId === step.id ? pickedGroup.members : []}
          marks={marks}
          memberMarks={memberMarks}
          fresh={known.fresh}
          offers={offers}
          pieces={pieces}
          addPieces={addPieces}
          open={open}
          body={body}
          overTable={overTable}
          groupHot={groupHot}
          point={point}
          pick={pick}
          typeEnd={typeEnd}
          giveBack={giveBack}
          openKind={openKind}
          takeGroup={(group) => takeMembers(membersOfGroup(group))}
          takeShape={takeShape}
          takeMembers={takeMembers}
          addShapes={addShapes}
        />
      )}
      {!down && !(takesRows && groups) && table.rows.length > 0 && (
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
                <tr
                  key={row.shape}
                  data-shape={row.shape}
                  className={[row.nothing || row.lost ? "off" : "", row.changed ? "changed" : "", row.unfit ? "warn" : "", hovered !== null && pointedWhole(hovered, row.shape) ? "hot" : ""].filter(Boolean).join(" ") || undefined}
                  {...pointingAt(point, { shape: row.shape })}
                >
                  <td>{row.shape}</td>
                  <td title={row.title}>
                    {row.width ? <WidthCell step={step} shape={row.shape} width={row.width} after={row.after} onType={typeWidth} /> : row.text}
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
      {marginShown && (
        <div className="row">
          <NumberField
            label={FIELD.clearRound.label}
            unit="mm"
            min={0}
            max={MOST_MARGIN}
            value={tie.margin ?? MARGIN}
            help="margin"
            onChange={(v) => v !== undefined && setTie({ margin: v })}
          />
          <span />
        </div>
      )}
      {/* A project from before the levels had keys may still leave material above the floors of an outline's areas: said, and taken away. */}
      {tie.leave ? (
        <p className="hint warn" title="This step was made with material left above the floors of areas that have no keys yet, so that it cannot be a start or an end of a level. Open the project with the part's STEP file at hand to type levels instead.">
          {fmt(tie.leave)} mm left above the floors of areas without keys{" "}
          <button type="button" className="link" onClick={() => setTie({ leave: undefined })}>
            Take it away
          </button>
        </p>
      ) : null}
    </>
  );
}

/** Whether `step` still holds a row's first member: its shape, and of a level, the level among those cleared. */
function memberHeld(step: Step, member: Member): boolean {
  if (!step.regionIds.includes(member.shape)) return false;
  const picked = tieOf(step)?.levels?.[String(member.shape)];
  return member.key === undefined || picked === undefined || picked.includes(member.key);
}

export interface DepthTableProps {
  step: Step;
  groups: Group[];
  /** From and To as text, nothing to type: the rows of a pocket down to the part, whose three numbers hold for the whole step. */
  readOnly?: boolean;
  /** Rows of a cut that has no From and To: an outline whose levels cannot be told apart. */
  plainRows: CutRow[];
  /** Levels picked that the part's file no longer has. */
  lostLevels: { shape: number; key: string }[];
  thickness: number;
  dim: boolean;
  wood: StepWood | null;
  edge: number | null;
  hovered: Target | null;
  picked: readonly Member[];
  marks: Map<number, string[]>;
  /** The sentences by member, shapes by id and levels by `shape/key`: see `sayingsByMember`. */
  memberMarks: Map<string, string[]>;
  /** The rows are of the step as it stands: see `SideSource.fresh`. Taken as so where missing. */
  fresh?: boolean;
  offers: Map<number, number[]>;
  /** By row id: the pieces of a level the step holds some of, that the row can add. */
  pieces?: Map<string, PieceOffer[]>;
  addPieces?: (offer: PieceOffer) => void;
  open: ReadonlySet<string>;
  body: React.RefObject<HTMLTableSectionElement | null>;
  overTable: React.MutableRefObject<boolean>;
  groupHot: (group: Group) => boolean;
  point: (target: Target | null) => void;
  pick: (group: Group) => void;
  typeEnd: (group: Group, end: End, value: number | undefined) => void;
  giveBack: (group: Group) => void;
  openKind: (kind: string) => void;
  takeGroup: (group: Group) => void;
  takeShape: (shape: number) => void;
  takeMembers: (members: Member[]) => void;
  addShapes: (shape: number, ids: number[]) => void;
}

/**
 * The depth table of a pocket, a contour or a drilling tied to the part: a row to each group of shapes (or levels of a part's
 * outline) that are alike and cut alike, with From and To fields that type for them all in one change, the part's numbers grey and
 * what is typed framed, and under a row what is to be said of it: warnings with the button that mends them, and "Part's: ..." to
 * give the part's numbers back.
 */
export function DepthTable(props: DepthTableProps) {
  const { step, groups, thickness, hovered, picked, marks, offers } = props;
  const { pieces, addPieces } = props;
  // Why what was typed in a field is no number, by row and end, under the row.
  const [refused, setRefused] = useState<Record<string, string>>({});
  const refuse = (key: string, text: string | null) =>
    setRefused((was) => {
      if (text === null ? !(key in was) : was[key] === text) return was;
      const { [key]: _gone, ...rest } = was;
      return text === null ? rest : { ...rest, [key]: text };
    });
  return (
    <table
      className={`cut-table model-cuts depth-table${props.dim ? " dim" : ""}`}
      aria-busy={props.dim || undefined}
      onPointerEnter={() => (props.overTable.current = true)}
      onPointerLeave={() => (props.overTable.current = false)}
    >
      <thead>
        <tr>
          <th scope="col">Shapes</th>
          <th scope="col">From</th>
          <th scope="col">To</th>
          <th scope="col" className="take-out" aria-label="Take out" />
        </tr>
      </thead>
      <tbody ref={props.body}>
        {groups.map((group) => {
          const first = group.members[0];
          const on = isPicked(group, picked);
          const hot = props.groupHot(group);
          const notes = [...new Set(group.members.flatMap((m) => props.memberMarks.get(memberId(m)) ?? []))];
          const alike = group.members.map((m) => (m.key === undefined ? offers.get(m.shape) : undefined)).find((a) => a !== undefined);
          const alikeAt = group.members.find((m) => m.key === undefined && offers.get(m.shape) !== undefined)?.shape;
          const rowPieces = pieces?.get(group.id) ?? [];
          const warnings = props.readOnly ? [] : groupWarnings(group, props.wood, props.edge);
          const was = [...new Set(group.members.map((m) => m.was?.text).filter((t): t is string => t !== undefined))];
          const target = targetOfMembers(group.members) ?? { shape: first.shape, key: first.key };
          const lines = [
            ...(group.nothing !== undefined ? [{ text: "Nothing to cut", title: group.nothing, warn: true }] : []),
            ...(group.through && group.nothing === undefined ? [{ text: "Goes right through", title: undefined, warn: false }] : []),
            ...(group.endTyped && !group.through && group.ownThrough ? [{ text: "Not through: the part goes right through here", title: "The part goes right through here: cut short of the stock's bottom, it is not cut free, and has no tabs.", warn: true }] : []),
          ];
          const said = refused[`${group.id}:start`] ?? refused[`${group.id}:depth`];
          const typed = !props.readOnly && (group.startTyped || group.endTyped);
          const hasSay = lines.length > 0 || warnings.length > 0 || was.length > 0 || typed || notes.length > 0 || said !== undefined;
          const cls = [on ? "sel" : "", hot && !on ? "hot" : "", group.nothing !== undefined ? "off" : ""].filter(Boolean).join(" ");
          return (
            <Fragment key={group.id}>
              <tr
                data-shape={first.shape}
                data-key={first.key}
                data-row={group.id}
                className={cls || undefined}
                onClick={(e) => {
                  if (!(e.target as HTMLElement).closest("input, button")) props.pick(group);
                }}
                {...pointingAt(props.point, target ?? { shape: first.shape })}
              >
                <td>
                  <div className="grp">
                    {group.head ? (
                      <button type="button" className="tri" aria-expanded={props.open.has(group.bucket)} aria-label={props.open.has(group.bucket) ? `Show alike ${group.kind}s together` : `Show each ${group.kind} by itself`} onClick={() => props.openKind(group.bucket)}>
                        {props.open.has(group.bucket) ? "▾" : "▸"}
                      </button>
                    ) : (
                      <i />
                    )}
                    <span className="grp-name">
                      {group.name}
                      <small title={group.endTitle}>{[group.size, group.endWord ? `to ${group.endWord}` : null, group.members.length > 1 ? group.which : null].filter(Boolean).join(", ")}</small>
                      {alike && alikeAt !== undefined && (
                        <button
                          type="button"
                          className="tool quiet alike"
                          title={alikeWords(alike.length).title}
                          aria-label={alikeWords(alike.length, alikeAt).aria}
                          onClick={() => props.addShapes(alikeAt, alike)}
                          onMouseEnter={() => props.point(targetOf(alike))}
                          onMouseLeave={() => props.point(target)}
                          onFocus={() => props.point(targetOf(alike))}
                          onBlur={() => props.point(null)}
                        >
                          {alikeWords(alike.length).label}
                        </button>
                      )}
                      {!props.readOnly && addPieces && rowPieces.map((pieceOffer) => (
                        <button
                          key={`${pieceOffer.shape}:${pieceOffer.keys[0]}`}
                          type="button"
                          className="tool quiet alike"
                          title={pieceWords(pieceOffer).title}
                          aria-label={pieceWords(pieceOffer).aria}
                          onClick={() => addPieces(pieceOffer)}
                          onMouseEnter={() => props.point(pieceTarget(pieceOffer))}
                          onMouseLeave={() => props.point(target)}
                          onFocus={() => props.point(pieceTarget(pieceOffer))}
                          onBlur={() => props.point(null)}
                        >
                          {pieceWords(pieceOffer).label}
                        </button>
                      ))}
                    </span>
                  </div>
                </td>
                <td className="n">
                  {props.readOnly ? <span className="n-ro">{readOnlyEnds(group).from}</span> : <EndField step={step} group={group} end="start" thickness={thickness} fresh={props.fresh ?? true} onPick={() => props.pick(group)} onType={props.typeEnd} onRefused={refuse} />}
                </td>
                <td className="n">
                  {props.readOnly ? <span className="n-ro">{readOnlyEnds(group).to}</span> : <EndField step={step} group={group} end="depth" thickness={thickness} fresh={props.fresh ?? true} onPick={() => props.pick(group)} onType={props.typeEnd} onRefused={refuse} />}
                </td>
                <td className="take-out">
                  <button type="button" className="row-x" onClick={() => props.takeGroup(group)} aria-label={`Take ${group.name} out`} title="Take them out">
                    ×
                  </button>
                </td>
              </tr>
              {hasSay && (
                <tr className={`say${cls ? ` ${cls}` : ""}`} onClick={() => props.pick(group)} {...pointingAt(props.point, target ?? { shape: first.shape })}>
                  <td colSpan={4}>
                    {said !== undefined && (
                      <span className="cut-refused" role="alert">
                        {said}
                      </span>
                    )}
                    {lines.map((line) => (
                      <span key={line.text} className={line.warn ? "w" : "muted"} title={line.title}>
                        {line.text}
                      </span>
                    ))}
                    {warnings.map((w) => (
                      <span key={w.text} className="w">
                        {w.text}{" "}
                        {w.fix && (
                          <button type="button" className="link" onClick={() => props.typeEnd(group, w.fix!.end, w.fix!.value)}>
                            {w.fix.label}
                          </button>
                        )}
                      </span>
                    ))}
                    {was.map((text) => (
                      <span key={text} className="w" title={group.members.find((m) => m.was?.text === text)?.was?.title}>
                        {text}
                      </span>
                    ))}
                    {notes.length > 0 && (
                      <span className="mark warn" title={notes.join("\n")}>
                        see below
                      </span>
                    )}
                    {typed && (
                      <button type="button" className="link" onClick={() => props.giveBack(group)} title="Take the part's start and end again">
                        {partsWords(group)}
                      </button>
                    )}
                  </td>
                </tr>
              )}
            </Fragment>
          );
        })}
        {props.plainRows.map((row) => (
          <tr key={row.shape} data-shape={row.shape} className={`${row.nothing || row.lost ? "off" : ""}${hovered !== null && pointedWhole(hovered, row.shape) ? " hot" : ""}`.trim() || undefined} {...pointingAt(props.point, { shape: row.shape })}>
            <td colSpan={3} title={row.title}>
              {`Shape ${row.shape}: ${row.text}`}
              {(marks.get(row.shape) ?? []).length > 0 && (
                <span className="mark warn" title={(marks.get(row.shape) ?? []).join("\n")}>
                  see below
                </span>
              )}
            </td>
            <td className="take-out">
              <button type="button" className="row-x" onClick={() => props.takeShape(row.shape)} aria-label={`Take shape ${row.shape} out`} title="Take this shape out">
                ×
              </button>
            </td>
          </tr>
        ))}
        {props.lostLevels.map(({ shape, key }) => (
          <tr key={`${shape}/${key}`} data-shape={shape} data-key={key} className="level-row off" {...pointingAt(props.point, { shape, key })}>
            <td colSpan={3} title={LEVEL_LOST}>
              {`Shape ${shape}: Level lost`}
            </td>
            <td className="take-out">
              <button type="button" className="row-x" onClick={() => props.takeMembers([{ shape, key }])} aria-label={`Take the lost level of shape ${shape} out`} title="Take this level out">
                ×
              </button>
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/**
 * A From or a To field of a row: a number to the thousandth, grey where it is the part's and framed where it is typed. Taken on
 * Enter or on leaving the field, Escape puts it back; empty, or the part's own, is none typed. What is no number is said under the
 * row, and leaving the field puts back what the step holds. Focusing it picks the row.
 */
function EndField({ step, group, end, thickness, fresh, onPick, onType, onRefused }: { step: Step; group: Group; end: End; thickness: number; fresh: boolean; onPick: () => void; onType: (group: Group, end: End, value: number | undefined) => void; onRefused: (key: string, text: string | null) => void }) {
  const shown = fmt(end === "start" ? group.start : group.end);
  const typed = end === "start" ? group.startTyped : group.endTyped;
  const [text, setText] = useState(shown);
  const key = `${group.id}:${end}`;
  useEffect(() => {
    setText(shown);
    onRefused(key, null);
  }, [shown]); // eslint-disable-line react-hooks/exhaustive-deps
  const revert = () => {
    setText(shown);
    onRefused(key, null);
  };
  // Enter, then leaving the field, takes it once: the second finds the step as typed, and does nothing.
  const commit = (leaving: boolean) => {
    const taken = groupFieldTaken(step, group, end, text, shown, thickness, leaving, fresh);
    setText(taken.text);
    onRefused(key, taken.refused);
    if (taken.step) onType(group, end, taken.value);
  };
  const word = end === "start" ? "from" : "to";
  return (
    <input
      type="text"
      inputMode="decimal"
      autoComplete="off"
      className={`num${typed ? " typed" : ""}`}
      value={text}
      title={end === "depth" ? group.endTitle : undefined}
      aria-label={`${group.name}${group.members.length > 1 ? ` ${group.which}` : ""}, ${word}, mm below the top${end === "depth" ? `, at most ${fmt(deepestTyped(thickness))}` : ""}`}
      // What the row shows as it is, a "nothing to cut" row's 0 to 0 too, is no refused number: only what is typed over it can be.
      aria-invalid={text !== shown && onRefusedNow(text, end, thickness)}
      onFocus={onPick}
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
  );
}

/** Whether the text of a field, as it stands, is no number the file takes: for the red frame. */
function onRefusedNow(text: string, end: End, thickness: number): boolean {
  const read = end === "start" ? startTyped(text, thickness) : depthTyped(text, thickness);
  return "refused" in read;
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
