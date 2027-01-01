// Texts of the tool sheet that depend on the kind of tool, kept free of the window so that they can be tested.
import type { Tool, ToolKind } from "../core/types";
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
  return kind === "ball_end" ? "For grooves, slopes and curves." : kind === "thread_mill" ? "For a screw thread." : undefined;
}

/** The three measures only a thread mill has: rows of teeth, the flat on a tooth's tip, and the neck's width. Empty means not given. */
export const THREAD_TEETH_FIELDS = ["teethRows", "tipFlat", "neckDiameter"] as const;

/** What a tool's kind change leaves of them: a thread mill keeps them, every other kind has none. */
export function threadTeethAfterKind(kind: ToolKind, saved: Tool): Partial<Tool> {
  if (kind === "thread_mill") return kind === saved.kind ? { teethRows: saved.teethRows, tipFlat: saved.tipFlat, neckDiameter: saved.neckDiameter } : {};
  return { teethRows: undefined, tipFlat: undefined, neckDiameter: undefined };
}

/** The widest flat a tooth can have for the tool's own pitch, an eighth of it; none where the tool gives no pitch. */
export function tipFlatMax(tool: Pick<Tool, "pitch">): number | undefined {
  return tool.pitch !== undefined && tool.pitch > 0 ? tool.pitch / 8 : undefined;
}

/** The widest neck a thread mill can have: strictly under its diameter, as the core holds it, so a thousandth less. */
export function neckMax(tool: Pick<Tool, "diameter">): number {
  return Math.round((tool.diameter - 0.001) * 1000) / 1000;
}

/** A tool with a change made to it, where a field cleared (undefined) leaves its key out, as an optional field absent from the saved tool. */
export function withChange<T extends object>(tool: T, change: Partial<T>): T {
  const out: Record<string, unknown> = { ...tool, ...change };
  for (const key of Object.keys(change)) if ((change as Record<string, unknown>)[key] === undefined) delete out[key];
  return out as T;
}

/** The three as the sheet's facts show them, in words: rows 1 where not given, the others a dash. */
export function threadTeethShown(tool: Pick<Tool, "teethRows" | "tipFlat" | "neckDiameter">, fmt: (v: number) => string): { rows: string; flat: string; neck: string } {
  return {
    rows: String(tool.teethRows ?? 1),
    flat: tool.tipFlat !== undefined ? `${fmt(tool.tipFlat)} mm` : "–",
    neck: tool.neckDiameter !== undefined ? `Ø${fmt(tool.neckDiameter)} mm` : "–",
  };
}
