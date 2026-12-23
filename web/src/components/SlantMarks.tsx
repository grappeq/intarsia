// A small cross on a slant's own page at each place the check against the part found there, its words on hover.

import { slantMarks } from "../model/slantMarks";
import { useApp } from "../state/store";
import "./slantMarks.css";

/** `depthMm` is the page's (Y is drawn down), `across` the longer side of the picture, which sets the mark's size on the screen. */
export function SlantMarks({ angle, depthMm, across }: { angle: number; depthMm: number; across: number }) {
  const { project, timeline } = useApp();
  const arm = across * 0.006;
  return slantMarks(timeline, project, angle).map((mark) => {
    const [x, y] = [mark.x, depthMm - mark.y];
    // A cross, not a ring, which would be taken for a drilled hole. Only its strokes take the pointer (slantMarks.css).
    return (
      <path key={`${mark.x} ${mark.y}`} className={`slant-mark ${mark.tone}`} d={`M${x - arm} ${y - arm}L${x + arm} ${y + arm}M${x + arm} ${y - arm}L${x - arm} ${y + arm}`} role="img" aria-label={mark.text}>
        <title>{mark.text}</title>
      </path>
    );
  });
}
