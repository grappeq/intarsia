// A small cross on a slant's own page at each place the check against the part found there, its words on hover.

import { slantMarks } from "../model/slantMarks";
import { useApp } from "../state/store";
import "./slantMarks.css";

/** `depthMm` is the page's (Y is drawn down), `across` the longer side of the picture, which sets the mark's size on the screen. */
export function SlantMarks({ angle, depthMm, across }: { angle: number; depthMm: number; across: number }) {
  const { project, timeline } = useApp();
  const arm = across * 0.009;
  const gap = arm * 0.4;
  // The faults last, so that a mark of a fact beside one does not lie over it.
  const marks = [...slantMarks(timeline, project, angle)].sort((a, b) => Number(a.tone === "check") - Number(b.tone === "check"));
  return marks.map((mark) => {
    const [x, y] = [mark.x, depthMm - mark.y];
    // A cross, not a ring, which would be taken for a drilled hole; open in the middle, so that a click at the place reaches the shape.
    const d = [[-1, -1], [1, 1], [1, -1], [-1, 1]].map(([a, b]) => `M${x + a * gap} ${y + b * gap}L${x + a * arm} ${y + b * arm}`).join("");
    return (
      <g key={`${mark.x} ${mark.y}`}>
        <path className="slant-mark-edge" d={d} />
        <path className={`slant-mark ${mark.tone}`} d={d} role="img" aria-label={mark.text}>
          <title>{mark.text}</title>
        </path>
      </g>
    );
  });
}
