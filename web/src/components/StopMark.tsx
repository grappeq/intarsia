// The red mark of a file that must not be run: a filled red square with the tool going down into material, and a card through
// `Tip`. Used on the step's chip, in the Export tab's rows and at the head of the alert.

import type { Project, SimProblem } from "../core/types";
import { rapidOf } from "../model/rapid";
import { Tip } from "./HelpTip";
import { useRapidMoves } from "./useRapidMoves";

/** The glyph of the mark: the tool going down into material. */
export const STOP_GLYPH = "M8 1.5v8M5 6.5l3 3 3-3M2 10.5h12v4H2z";

/** The mark's picture, 16 by 16, drawn in the mark's colour. */
export function StopGlyph() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <path d={STOP_GLYPH} />
    </svg>
  );
}

/**
 * What the card of a file's mark says: where all of its problems are rapid moves through material, that and how many, and over what
 * (`over` of the moves' groups); else the count of problems. Both end with that the file is not to be run.
 */
export function stopCard(problems: readonly SimProblem[], over: string | null): { title: string; text: string } {
  const rapid = rapidOf(problems).length;
  if (rapid > 0 && rapid === problems.length) return { title: "Rapid through material", text: `${rapid} move${rapid === 1 ? "" : "s"}${over ? `, ${over}` : ""}. Do not run this file.` };
  return { title: `${problems.length} problem${problems.length === 1 ? "" : "s"} while cutting`, text: "Do not run this file." };
}

/** The mark with the card `entry`. */
export function StopMark({ entry, label }: { entry: { title: string; text: string }; label: string }) {
  return <Tip entry={entry} label={label} className="stop-mark" mark={<StopGlyph />} />;
}

/**
 * "Do not run" and the mark of a row, with the card of what was found. Where there is a rapid move through material and `show` is
 * given, a link beside the mark that shows the moves in 3D: the card of a `Tip` is closed by a press anywhere but on its mark, so
 * it cannot hold a button.
 */
export function DoNotRun({ problems, project, stepId, show }: { problems: readonly SimProblem[]; project: Project; stepId: string; show?: (first: SimProblem) => void }) {
  const moves = useRapidMoves(problems, project, stepId);
  const first = rapidOf(problems)[0];
  const entry = stopCard(problems, moves.over);
  return (
    <span className="stop-marks">
      Do not run
      <StopMark entry={entry} label={`Do not run this file: ${entry.title}`} />
      {first && show && (
        <button type="button" className="link" onClick={() => show(first)}>
          Show the moves in 3D
        </button>
      )}
    </span>
  );
}

/** The mark on a step's chip, which sits in a button and cannot hold another: the words are its title. */
export function ChipStop({ words }: { words: string }) {
  return (
    <span className="stop-mark small" role="img" aria-label={words} title={words}>
      <StopGlyph />
    </span>
  );
}
