// The alert of a file with a rapid move through material: red, with the moves grouped by what they lie over, the facts of the move in
// hand, and the cause where it is certain. A click on a move puts it in hand: the 3D view shows the file's path at it.

import { useEffect, useState } from "react";
import type { BuildStats, Project, SimProblem } from "../core/types";
import { rapidOf } from "../model/rapid";
import type { RapidCause, RapidGroup, RapidMove } from "../model/rapidMoves";
import type { Member } from "../model/depths";
import { useApp, useDispatch } from "../state/store";
import { goToPickedFrom } from "./goToFrom";
import { StopGlyph } from "./StopMark";
import { useRapidMoves } from "./useRapidMoves";

const two = (value: number): string => (Math.round(value * 100) / 100).toFixed(2);

/** A height of a move, mm from the board's top face with 0 at the top and negative below: as it is said, "1.35 mm below the top". */
export const belowTop = (height: number): string => (height > 0.005 ? `${two(height)} mm above the top` : `${two(-height)} mm below the top`);

/** The facts of a move, as label and words: where, how low the bit comes, how high the material stands, how far into it, the tool and the line. */
export function moveFacts(problem: SimProblem, tools: BuildStats["perTool"] | undefined): { label: string; text: string; strong?: boolean }[] {
  const at = problem.at;
  if (!at) return [{ label: "Line", text: String(problem.line) }];
  const tool = tools?.find((t) => t.number === at.tool);
  return [
    { label: "Place", text: `X ${two(at.x)} Y ${two(at.y)}` },
    { label: "Bit goes to", text: belowTop(at.bit) },
    { label: "Material stands at", text: belowTop(at.stood) },
    { label: "Into material", text: `${two(at.stood - at.bit)} mm`, strong: true },
    { label: "Tool", text: `T${at.tool}${tool?.name ? ` · ${tool.name}` : ""}` },
    { label: "Line", text: String(problem.line) },
  ];
}

/** The words of the button that goes to a From: "Go to From of level D". */
export const goWords = (cause: RapidCause, groups: readonly RapidGroup[]): string | null => {
  const go = cause.go;
  const group = go && groups.find((g) => g.member && g.member.shape === go.shape && g.member.key === go.key);
  return group?.kind ? `Go to From of ${group.kind} ${group.label}` : null;
};

/**
 * `problems`: the problems of a file of step `stepId` of `project` as it was made; the alert shows the rapid ones. `scope` is the
 * file as the 3D view that shows it names it. `perTool`: the file's tools. `show` is called when a move is put in hand, to bring the
 * 3D view up where it is not. `at`: the stock's list entry of the step, where the alert is of the list and the cause's button opens
 * the step's panel; without it the step is the one open.
 */
export function RapidAlert({ problems, project, stepId, scope, perTool, show, at }: { problems: readonly SimProblem[]; project: Project; stepId: string; scope: string; perTool?: BuildStats["perTool"]; show?: () => void; at?: number }) {
  const moves = useRapidMoves(problems, project, stepId);
  const { rapidHand, activeStepId } = useApp();
  const dispatch = useDispatch();
  const [closed, setClosed] = useState<ReadonlySet<string>>(new Set());
  // A From to go to, once the step's panel is open: the group is picked after the panel has taken its place, which clears its own.
  const [going, setGoing] = useState<{ stepId: string; member: Member } | null>(null);
  useEffect(() => {
    if (!going || activeStepId !== going.stepId) return;
    dispatch({ type: "pickGroup", stepId: going.stepId, members: [going.member] });
    setGoing(null);
    // After the panel has drawn the pick: bring the row into view, with the cursor in its From.
    requestAnimationFrame(() => goToPickedFrom());
  }, [going, activeStepId, dispatch]);

  const all = rapidOf(problems);
  if (all.length === 0) return null;
  const inHand = rapidHand && rapidHand.scope === scope && all[rapidHand.n - 1]?.line === rapidHand.line ? rapidHand.n : null;
  const put = (move: RapidMove) => {
    dispatch({ type: "setRapidHand", hand: { scope, n: move.n, line: move.problem.line } });
    show?.();
  };
  const go = (member: Member) => {
    if (at !== undefined) dispatch({ type: "setTimelineAt", at, open: true });
    setGoing({ stepId, member });
  };
  const plain = moves.groups.length === 1 && moves.groups[0].name === null;
  const view = (group: RapidGroup) => {
    const open = !closed.has(group.key);
    const here = group.moves.find((m) => m.n === inHand);
    return (
      <li key={group.key}>
        {!plain && (
          <button type="button" className="rapid-group" aria-expanded={open} onClick={() => setClosed((was) => { const next = new Set(was); if (open) next.add(group.key); else next.delete(group.key); return next; })}>
            <span aria-hidden="true">{open ? "▾" : "▸"}</span>
            <b>{group.name ?? "Elsewhere"}</b>
            <span>{group.moves.length} move{group.moves.length === 1 ? "" : "s"}</span>
            {group.deepest !== null && <span className="rapid-deep">up to {two(group.deepest)} mm deep</span>}
          </button>
        )}
        {open && (
          <>
            <ol className="rapid-moves" aria-label={group.name ?? "Moves through material"}>
              {group.moves.map((m) => (
                <li key={m.n}>
                  <button type="button" className="rapid-move" aria-pressed={m.n === inHand} aria-label={`Move ${m.n}, line ${m.problem.line}`} onClick={() => put(m)}>
                    {m.n}
                  </button>
                </li>
              ))}
            </ol>
            {here && (
              <dl className="rapid-facts">
                {moveFacts(here.problem, perTool).map((fact) => (
                  <div key={fact.label}>
                    <dt>{fact.label}</dt>
                    <dd>{fact.strong ? <b>{fact.text}</b> : fact.text}</dd>
                  </div>
                ))}
              </dl>
            )}
          </>
        )}
      </li>
    );
  };
  const cause = moves.cause;
  const button = cause && goWords(cause, moves.groups);
  return (
    <div className="rapid-alert" role="alert">
      <div className="rapid-head">
        <span className="stop-mark" aria-hidden="true">
          <StopGlyph />
        </span>
        <strong>Do not run this file</strong>
        <span>{moves.summary}</span>
      </div>
      <ul className="rapid-groups">{moves.groups.map(view)}</ul>
      {cause && (
        <div className="rapid-cause">
          <span>
            {cause.text}
            {cause.advice && <> {cause.advice}</>}
          </span>
          {cause.go && button && (
            <button type="button" className="rapid-go" onClick={() => go(cause.go!)}>
              {button}
            </button>
          )}
        </div>
      )}
    </div>
  );
}
