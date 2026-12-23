// Where the picture of a facing at a slant has its levels: the bar's section as the step stands (`sectionOf`), and a level line for
// each of the facing's numbers, measured as the core measures them there, from 0 at the highest the uncut bar reaches. A drawing,
// not what is cut. Free of the window.

import { SECTION, sectionOf, type Section, type SectionSizes } from "../state/axisTurnPanel";

/** How near the picture's top and bottom a level is still drawn: one deeper than the bar is held there. */
const EDGE = 12;

export interface FacingSlantDrawing {
  section: Section;
  /** The highest the bar reaches, where 0 is, in the picture's units. */
  surface: number;
  /** Where the cut ends. */
  cut: number;
  /** Where a cut starting below the surface starts; null else. */
  from: number | null;
  /** Where one starting on material above the surface starts; null else. */
  above: number | null;
  /** The band of the bar the cut takes; null where it takes nothing of the bar. */
  band: { top: number; height: number } | null;
}

export function facingSlantDrawing(sizes: SectionSizes, angle: number, above: number, start: number, depth: number): FacingSlantDrawing {
  const section = sectionOf(sizes, angle);
  const surface = section.corners ? Math.min(...section.corners.map((p) => p[1])) : SECTION.cy - section.round!.r;
  // The circle swept is drawn `section.swept` round, and is `sizes.swept` across.
  const k = section.swept / Math.max(sizes.swept / 2, 1e-9);
  const level = (below: number) => Math.min(Math.max(surface + below * k, EDGE), SECTION.height - EDGE);
  const cut = level(depth);
  const from = start > 0 ? level(start) : null;
  const top = from ?? surface;
  return {
    section,
    surface,
    cut,
    from,
    above: above > 0 ? level(-above) : null,
    band: cut > top ? { top, height: cut - top } : null,
  };
}
