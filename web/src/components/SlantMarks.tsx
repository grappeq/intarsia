// A small mark on a slant's own page at each place the check against the part found there, its words on hover.

import { slantMarks } from "../model/slantMarks";
import { useApp } from "../state/store";
import "./slantMarks.css";

/** `depthMm` is the page's (Y is drawn down), `across` the longer side of the picture, which sets the mark's size on the screen. */
export function SlantMarks({ angle, depthMm, across }: { angle: number; depthMm: number; across: number }) {
  const { project, timeline } = useApp();
  return slantMarks(timeline, project, angle).map((mark) => (
    <circle key={`${mark.x} ${mark.y}`} className={`slant-mark ${mark.tone}`} cx={mark.x} cy={depthMm - mark.y} r={across * 0.006} role="img" aria-label={mark.text}>
      <title>{mark.text}</title>
    </circle>
  ));
}
