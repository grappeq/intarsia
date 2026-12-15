// The bounds of a facing's fields, held to what the core keeps (project.rs,
// Task::validate): the cut may not end higher than the material above the surface
// it starts on, unless that height comes from the list. And how far beyond
// the area the cut reaches, by where the tool stops.

import type { FacingStop } from "../core/types";
import { fmt } from "../state/model";

/**
 * The least "Depth below the surface" may be typed. `above` is the material above
 * the surface as typed or as the list gives it, `height` the latter alone
 * (null until known), and `start` the depth below the surface the cut starts at.
 */
export function facingDepthMin(listed: boolean, height: number | null, start: number, above: number): number {
  // From the list the core takes any depth; what cannot be cut is said when the file is made.
  if (listed && (height === null || start > 0)) return -Infinity;
  return 0 - above;
}

/**
 * How far beyond the area a facing cuts, mm, as the core cuts it (build/facing.rs,
 * `facing`): nothing with the tool inside, its radius with its centre on the
 * edge, and that and how far its centre goes past with it past the edge. Null
 * while the tool, and so its radius, is not known and it counts.
 */
export function facingBeyond(stop: FacingStop | undefined, past: number | undefined, radius: number | null): number | null {
  if (stop === "inside") return 0;
  if (radius === null) return null;
  return stop === "past" ? (past ?? 0) + radius : radius;
}

/** The choices of where a facing's tool stops, each with its tooltip: what it does and what it is for. */
export function facingStops(whole: boolean): { value: FacingStop; label: string; tip: string }[] {
  const what = whole ? "the stock" : "the area";
  return [
    {
      value: "inside",
      label: "Inside",
      tip: whole
        ? "The tool stays on the stock: nothing beyond its edges is touched, such as clamps, and its corners are left uncut, round."
        : "The tool's edge stays on the edge of the area: nothing beyond it is touched, and its corners are left round. For an area with something beside it to keep.",
    },
    {
      value: "edge",
      label: "On the edge",
      tip: `The tool's centre runs to the edge of ${what}: all of it is flat to its corners, and the tool cuts its radius beyond.`,
    },
    {
      value: "past",
      label: "Past the edge",
      tip: `The tool's centre runs past the edge of ${what} by the distance given: for a clean edge all round, where the material beyond may be cut.`,
    },
  ];
}

/** The line under the choice of where the tool stops: how far beyond the area, or the stock, it cuts. */
export function facingReachLine(stop: FacingStop | undefined, past: number | undefined, radius: number | null, whole: boolean): string {
  const what = whole ? "the stock" : "the area";
  const beyond = facingBeyond(stop, past, radius);
  if (beyond === 0) return `Cuts nothing beyond ${what}.`;
  if (beyond !== null) return `Cuts up to ${fmt(beyond)} mm beyond ${what}.`;
  return stop === "past" ? `Cuts ${fmt(past ?? 0)} mm and the tool's radius beyond ${what}.` : `Cuts the tool's radius beyond ${what}.`;
}

/**
 * The height and depth a facing keeps when it stops taking its start from the
 * list: the depth is held to the height as it is rounded, not as it was.
 */
export function byHandFacing(height: number, depth: number): { above: number; depth: number } {
  const above = Math.round(height * 100) / 100;
  return { above, depth: Math.max(depth, 0 - above) };
}
