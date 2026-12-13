// The second measure of a tool in the lists that pick one, after its diameter. Kept free of the window so that it can be tested.
import type { Tool, ToolKind } from "../core/types";
import { fmt } from "../state/model";

/** The measure that tells tools of a kind apart, after the diameter: a V-bit's angle, a corner-rounding bit's radius, a ball's radius where only balls are listed, else the flute length. */
export function secondMeasure(tool: Tool, kinds: ToolKind[] = []): string {
  if (tool.kind === "v_bit") return `${fmt(tool.tipAngle ?? 0)}°`;
  if (tool.kind === "corner_round") return `R${fmt(tool.cornerRadius ?? 0)}`;
  if (tool.kind === "ball_end" && kinds.length > 0 && kinds.every((k) => k === "ball_end")) return `R${fmt(tool.diameter / 2)}`;
  return tool.fluteLength === undefined ? "–" : fmt(tool.fluteLength);
}

export function secondHeading(kinds: ToolKind[]): { text: string; title: string } {
  if (kinds.every((k) => k === "v_bit")) return { text: "Angle", title: "Included angle" };
  if (kinds.every((k) => k === "corner_round")) return { text: "Radius", title: "Radius of the rounded edge, mm" };
  if (kinds.every((k) => k === "ball_end")) return { text: "Radius", title: "Radius of the ball, mm" };
  if (kinds.every((k) => k === "v_bit" || k === "corner_round")) return { text: "Angle / R", title: "Included angle, or radius of the rounded edge in mm" };
  return { text: "Flute", title: "Flute length, mm" };
}
