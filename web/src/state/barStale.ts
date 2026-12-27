// What a bar on the 4th axis still says of its far end after the machine's settings changed under it. No change of the machine changes
// a project, so the bar's panel says what no longer fits in one line, with a button that puts it right. Free of the window.

import type { Project } from "../core/types";
import { barLength, setFarEnd, type AxisResult } from "./axis";
import { farEndOf } from "./axisFarEnd";
import { fmt } from "./model";

export interface BarStale {
  line: string;
  button: string;
  put: (project: Project) => AxisResult;
}

export function barStale(project: Project): BarStale | null {
  if (project.base.held !== "axis") return null;
  const has = farEndOf(project.machine.axis);
  const set = project.base.farEnd;
  const again = ", and type the length";
  if (set === "chuck" && has === "tailstock")
    return { line: "The bar is set up in a second chuck, and the machine has a tailstock there.", button: `Put it on the tailstock${again}`, put: (p) => setFarEnd(p, true) };
  if (set === "chuck" && has === "none")
    return { line: "The bar is set up in a second chuck, and the machine has nothing there.", button: `Free the far end${again}`, put: (p) => setFarEnd(p, false) };
  if (set === "tailstock" && has === "none") {
    const long = barLength(project);
    const stays = long === null || project.base.lengthNotSaid ? "" : `: the bar stays ${fmt(long)} mm long`;
    return { line: "The far end is said to be held, and the machine has nothing there.", button: `Free it${stays}`, put: (p) => setFarEnd(p, false) };
  }
  if (has === "chuck" && set !== "chuck") {
    const line = set ? "The bar is set up on a tailstock, and the machine has a second chuck there." : "The far end is free, and the machine has a second chuck there.";
    return { line, button: `Hold it in the second chuck${again}`, put: (p) => setFarEnd(p, true) };
  }
  return null;
}
