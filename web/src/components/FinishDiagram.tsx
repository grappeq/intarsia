// A ball end mill in section over the ridge it leaves between two passes. Not to scale: the shapes stay as they are, and the
// numbers beside them are the step's.

import { fmt } from "../state/model";
import "./finish.css";

/** The ball's radius, how far apart the passes are drawn and where the floor lies, in the picture's units. */
const R = 62;
const APART = 46;
const FLOOR = 96;
const CREST = FLOOR - 4.4;

export function FinishDiagram({ ridge, stepover }: { ridge: number; stepover: number | undefined }) {
  let surface = `M0 120V${CREST}`;
  for (let i = 0; i < 7; i++) surface += `A${R} ${R} 0 0 0 ${(i + 1) * APART} ${CREST}`;
  const at = 2.5 * APART;
  const apart = stepover === undefined ? "" : `, passes ${fmt(stepover)} mm apart`;
  return (
    <svg className="finish-ridge" viewBox="0 0 320 120" role="img" aria-label={`The ball in section: ridges ${fmt(ridge)} mm high${apart}`}>
      <path className="fr-stock" d={`${surface}V120Z`} />
      <path className="fr-ball" d={`M${at - R} 0V${FLOOR - R}A${R} ${R} 0 0 0 ${at + R} ${FLOOR - R}V0`} />
      {stepover !== undefined && (
        <>
          <path className="fr-dim" d={`M${4.5 * APART} 70v18M${5.5 * APART} 70v18M${4.5 * APART} 74h${APART}`} />
          <text x={5 * APART} y="64" textAnchor="middle">
            {fmt(stepover)}
          </text>
        </>
      )}
      <path className="fr-dim" d={`M296 ${CREST}h18M296 ${FLOOR}h18M305 ${FLOOR - 26}v20`} />
      <text x="318" y="62" textAnchor="end">
        {fmt(ridge)}
      </text>
    </svg>
  );
}
