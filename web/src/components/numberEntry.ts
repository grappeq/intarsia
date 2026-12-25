// What becomes of a number typed in a field that takes it once, when the field is left or Enter is pressed: taken, or refused and put
// back. Free of the window.

/** What `onChange` of such a field gives back when the value is not kept: the field then says so, and is put back when left. */
export const NOT_TAKEN = "not-taken";

export interface NumberRules {
  min?: number;
  max?: number;
  whole?: boolean;
  /** An emptied field is taken, as no value. */
  optional?: boolean;
  /** The user typed it, and it says something even where it is the number shown: a default shown becomes one's own, a stale bar is put right. */
  retake?: boolean;
}

export interface Entry {
  /** What the field then holds. */
  text: string;
  /** Marked as not kept. */
  invalid: boolean;
}

/** A number as typed, with a comma or a point: undefined for an empty field, NaN for what is no number. */
export function parseNumber(raw: string): number | undefined {
  const trimmed = raw.trim().replace(",", ".");
  if (trimmed === "") return undefined;
  const n = Number(trimmed);
  return Number.isFinite(n) ? n : NaN;
}

/**
 * What a typed text comes to, for whoever says a line by the field: "unusable" (no number, or one the field does not take, put back
 * without `onChange` being called), "kept" (the value the field holds already) or "new" (handed to `onChange`).
 */
export function entryKind(typed: string, value: number | undefined, rules: NumberRules, show: (value: number | undefined) => string): "unusable" | "kept" | "new" {
  const n = parseNumber(typed);
  if (n === undefined ? !rules.optional : Number.isNaN(n) || n < (rules.min ?? 0) || n > (rules.max ?? Infinity) || (rules.whole === true && !Number.isInteger(n))) return "unusable";
  return !rules.retake && (n === value || show(n) === show(value)) ? "kept" : "new";
}

/**
 * Takes what is typed, on Enter or on leaving the field (`leaving`). `onChange` is called only with a whole, usable number that is not
 * the one kept, or with `retake` any such number. What is not taken is put back when the field is left; on Enter a refused number stays, marked, to be mended.
 */
export function commitNumber(
  typed: string,
  value: number | undefined,
  rules: NumberRules,
  show: (value: number | undefined) => string,
  onChange: (value: number | undefined) => unknown,
  leaving: boolean,
): Entry {
  const kept: Entry = { text: show(value), invalid: false };
  const n = parseNumber(typed);
  const empty = n === undefined;
  if (empty ? !rules.optional : Number.isNaN(n) || n < (rules.min ?? 0) || n > (rules.max ?? Infinity) || (rules.whole === true && !Number.isInteger(n))) return kept;
  if (!rules.retake && (n === value || show(n) === show(value))) return kept;
  if (onChange(n) !== NOT_TAKEN) return { text: show(n), invalid: false };
  return leaving ? kept : { text: typed, invalid: true };
}
