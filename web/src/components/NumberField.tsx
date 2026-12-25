import { useCallback, useEffect, useId, useRef, useState } from "react";
import { fmt } from "../state/model";
import { HelpTip } from "./HelpTip";
import type { HelpTopic } from "./help";
import { commitNumber, entryKind, parseNumber as parse } from "./numberEntry";

interface Props {
  label: string;
  value: number | undefined;
  /** A deferred field may give back `NOT_TAKEN` (`numberEntry.ts`): the number is then put back when the field is left. */
  onChange: (value: number | undefined) => unknown;
  unit?: string;
  min?: number;
  max?: number;
  /** Take whole numbers only. */
  whole?: boolean;
  /** Allow the field to be left empty (the value is then undefined). */
  optional?: boolean;
  hint?: string;
  /** Shown in an empty field. */
  placeholder?: string;
  /** What the number is, for a "?" beside the label. For what explains; `hint` is for what the number gives. */
  help?: HelpTopic;
  /**
   * Report the number only when the user is done with it (Enter, or leaving
   * the field) instead of at every keystroke. Escape puts the old value back.
   */
  deferred?: boolean;
  /** Shown, and not to be typed in: there is nothing for the number to be of. */
  disabled?: boolean;
  /** Shown and to be read, and not to be typed in: the number is what it is, as a part's size is. */
  readOnly?: boolean;
  /** Told when the field gets and loses the cursor, for a drawing that marks what the number moves. */
  onFocusChange?: (focused: boolean) => void;
  /** Another, and the field shows `value` again, whatever was typed: what was typed has been taken or refused. */
  revision?: number;
  /** Told when a deferred field puts back or refuses what was typed as no number it takes, for a line by the field. */
  onUnusable?: () => void;
  /** A deferred field: a number the user typed is handed over although it is the one shown. */
  retake?: boolean;
}

/**
 * A number input that only reports complete, in-range numbers. While the text
 * is not a usable number the field is marked invalid and the last good value stays.
 */
export function NumberField({ label, value, onChange, unit, min = 0, max = Infinity, whole, optional, hint, placeholder, help, deferred, disabled, readOnly, onFocusChange, onUnusable, revision, retake }: Props) {
  const id = useId();
  const unusable = (n: number) => Number.isNaN(n) || n < min || n > max || (whole === true && !Number.isInteger(n));
  const [text, setText] = useState(value === undefined ? "" : fmt(value));
  const [invalid, setInvalid] = useState(false);
  // Typed in since it was last taken: a field left untouched hands nothing over, `retake` or not.
  const dirty = useRef(false);
  // The browser's own event: React's `onChange` is not called where the same number is put over itself, which is typed all the same.
  const typedIn = useCallback((input: HTMLInputElement | null) => input?.addEventListener("input", () => (dirty.current = true)), []);

  // Follow outside changes (another project opened, a reset) unless the user is mid-edit.
  useEffect(() => {
    const parsed = parse(text);
    if (parsed !== value) {
      setText(value === undefined ? "" : fmt(value));
      setInvalid(false);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [value, revision]);

  function change(raw: string) {
    dirty.current = true;
    setText(raw);
    const parsed = parse(raw);
    if (parsed === undefined) {
      setInvalid(!optional);
      if (optional && !deferred) onChange(undefined);
    } else if (unusable(parsed)) {
      setInvalid(true);
    } else {
      setInvalid(false);
      if (!deferred) onChange(parsed);
    }
  }

  function revert() {
    dirty.current = false;
    setText(value === undefined ? "" : fmt(value));
    setInvalid(false);
  }

  /** Deferred fields: hands over what was typed, if it is a usable number and a new one. */
  function commit(leaving: boolean) {
    const rules = { min, max, whole, optional, retake: retake && dirty.current };
    dirty.current = false;
    if (onUnusable && entryKind(text, value, rules, (v) => (v === undefined ? "" : fmt(v))) === "unusable") onUnusable();
    const entry = commitNumber(text, value, rules, (v) => (v === undefined ? "" : fmt(v)), onChange, leaving);
    setText(entry.text);
    setInvalid(entry.invalid);
  }

  return (
    <div className="field">
      <span className="field-label">
        <label htmlFor={id}>{label}</label>
        {help && <HelpTip topic={help} />}
      </span>
      <span className="field-input">
        <input
          id={id}
          type="text"
          inputMode="decimal"
          value={text}
          placeholder={placeholder}
          aria-invalid={invalid}
          disabled={disabled}
          readOnly={readOnly}
          onChange={(e) => change(e.target.value)}
          ref={typedIn}
          onFocus={onFocusChange && (() => onFocusChange(true))}
          onBlur={() => {
            onFocusChange?.(false);
            if (deferred) commit(true);
            else if (invalid) revert();
          }}
          onKeyDown={
            deferred
              ? (e) => {
                  if (e.key === "Enter") commit(false);
                  else if (e.key === "Escape") {
                    revert();
                    e.stopPropagation();
                  } else if ((e.ctrlKey || e.metaKey) && (e.key === "z" || e.key === "y" || e.key === "Z")) {
                    // With something typed and not yet handed over, undo takes that back. Otherwise it belongs to the drawing.
                    e.preventDefault();
                    if (text !== (value === undefined ? "" : fmt(value))) e.stopPropagation();
                    revert();
                  }
                }
              : undefined
          }
        />
        {unit && <span className="unit">{unit}</span>}
      </span>
      {hint && <span className="hint">{hint}</span>}
    </div>
  );
}
