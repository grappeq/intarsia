// What the page says of a bar on the 4th axis where it has words of the bed: a round bar has a length and is so far across, never
// thick, and a turn on the axis is the machine's, in the file. Free of the window.

import type { BarShape, Project } from "../core/types";
import { fmt } from "./model";

/** The shape of the bar of a project on the 4th axis; undefined on the bed. */
export const barOf = (project: Project): BarShape | undefined => (project.base.held === "axis" ? (project.base.bar ?? "rectangular") : undefined);

/** "120 × 40 mm, 40 mm thick" of the stock as it first lay; "120 mm long, 40 mm across" of a round bar. */
export function stockSizeWords(project: Project, thickness: number): string {
  const [width, depth] = [project.design?.width ?? 0, project.design?.height ?? 0];
  return barOf(project) === "round" ? `${fmt(width)} mm long, ${fmt(thickness)} mm across` : `${fmt(width)} × ${fmt(depth)} mm, ${fmt(thickness)} mm thick`;
}

/** What a hole or a cut that goes too deep is measured against: "the stock is 40 mm thick", "the bar is 40 mm across". */
export const stockThrough = (project: Project, thickness: number): string =>
  barOf(project) === "round" ? `the bar is ${fmt(thickness)} mm across` : `the stock is ${fmt(thickness)} mm thick`;

/** The heading over the button that adds a turn, and what the turn is said to be where the page's words for the bed are not true. */
export function turnOffer(project: Project): { group: string; about?: string } {
  if (!barOf(project)) return { group: "By hand" };
  return {
    group: "By the machine, in the file",
    about: "Turn, on the 4th axis: by the machine, in the file. The bar is turned to another quarter angle, and the steps below it are cut from the side that is then up.",
  };
}
