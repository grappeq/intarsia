// The teeth of a thread on the bar, drawn from `teethOf`.

import type { Teeth } from "../model/barTeeth";

export function BarTeeth({ teeth }: { teeth: Teeth }) {
  return (
    <div className="turning-pic">
      <svg viewBox={`0 0 ${teeth.width} ${teeth.height}`} role="img" aria-label="The peg cut along its middle, upper half, with the thread's teeth and the V cutter">
        <path className="turning-part" d={teeth.body} />
        {teeth.cutter && <path className="turning-mill bar-vee" d={teeth.cutter} />}
        {teeth.labels.map((label) => (
          <text key={label.end} x={label.x} y={label.y} textAnchor={label.end}>
            {label.text}
          </text>
        ))}
      </svg>
    </div>
  );
}
