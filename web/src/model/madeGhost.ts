// What the page says and draws of a shape before it is added: where it would go (addMade.ts) and what is to be said of that.
// Free of the window.

import type { PlacedModel, Project } from "../core/types";
import { placeMade } from "./addMade";
import { madeFault, type MadeShape } from "./madeShape";

export interface Ghost {
  /** The part as it would be, but for its fingerprint. */
  placed: PlacedModel;
  /** There is room for it beside the others. */
  room: boolean;
  /** A cylinder lying along the bar, its axis along the stock's X. */
  lying: boolean;
  /** A cylinder, standing or lying. */
  round: boolean;
}

/** Where `shape` would be added now; null for sizes that are none. */
export function ghostOf(shape: MadeShape, project: Pick<Project, "design" | "base">): Ghost | null {
  if (madeFault(shape)) return null;
  const { placed, room } = placeMade(shape, project);
  return { placed, room, lying: shape.kind === "cylinder" && placed.up !== "+z", round: shape.kind === "cylinder" };
}

const mm = (v: number) => Math.round(v * 100) / 100;

/** What the row says of the place: short lines, none where all is well. */
export function ghostSays(ghost: Ghost | null, thickness: number): string[] {
  if (!ghost) return [];
  const said: string[] = [];
  if (!ghost.room) said.push("No room beside the others: it comes in the middle, over what is there.");
  const tall = ghost.placed.size[2];
  // A lying cylinder stands as high as it is across.
  if (tall > thickness + 1e-6) said.push(`${mm(tall)} mm ${ghost.lying ? "across" : "tall"}, the stock is ${mm(thickness)} mm thick: it does not fit.`);
  return said;
}

/** All a picture of the ghost depends on, in one line. */
export const ghostLooks = (ghost: Ghost | null): string => (ghost ? `${ghost.round}|${ghost.lying}|${ghost.placed.at}|${ghost.placed.lift ?? 0}|${ghost.placed.size}` : "none");
