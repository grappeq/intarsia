// Texts of the tool sheet that depend on the kind of tool, kept free of the window so that they can be tested.
import type { ToolKind } from "../core/types";
import type { HelpTopic } from "./help";

/** The help card of the Stepover column: a V-bit's stepover spaces the passes of its tip over a flat floor, which is another thing than an end mill's. */
export function stepoverTopic(kind: ToolKind): HelpTopic {
  return kind === "v_bit" ? "stepoverV" : "stepover";
}

/**
 * Under a new tool's empty name, while no name is suggested: what a suggestion needs. It says what one needs, and not
 * that this is what is missing: there is also none while the core is asked, and when the name it would give is taken.
 */
export function nameNeeds(kind: ToolKind): string {
  const beside =
    kind === "ball_end" ? "" : kind === "thread_mill" ? " (the thread, the pitch and the flute length)" : kind === "v_bit" ? " (the angle, or the tip under the rounding)" : kind === "corner_round" ? " (the tip under the rounding too)" : " (the flute length too)";
  return `No suggested name yet. One needs the sizes${beside}.`;
}

/** Under a kind's name in the Add a tool menu: what a tool that is not cut with everywhere is for, or that it is only kept. */
export function addHint(kind: ToolKind): string | undefined {
  return kind === "ball_end" ? "For a contour's groove." : kind === "thread_mill" ? "Kept, not cut with here." : undefined;
}
