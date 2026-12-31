// What the panel of a thread in a hole and of a thread on the bar share: the size, from a table or typed, the hand, and "Last pass
// twice".

import { useState } from "react";
import type { Hand, ThreadStandard } from "../core/types";
import { lineNear, STANDARDS, tableLines, THREAD_LIMITS, threadLine } from "../model/threads";
import type { HelpTopic } from "./help";
import { HelpTip } from "./HelpTip";
import { NumberField } from "./NumberField";

/** A pair of buttons, one pressed. */
export function Pair<T extends string>({ label, value, options, onChange }: { label: string; value: T; options: { value: T; label: string }[]; onChange: (value: T) => void }) {
  return (
    <div className="seg" role="group" aria-label={label}>
      {options.map((option) => (
        <button key={option.value} type="button" aria-pressed={option.value === value} onClick={() => onChange(option.value)}>
          {option.label}
        </button>
      ))}
    </div>
  );
}

/** The table's line of a size, and whether it is typed: chosen so by hand, or no line of a table. */
export function useThreadTyped(diameter: number, pitch: number) {
  const found = threadLine(diameter, pitch);
  const [typed, setTyped] = useState(found === null);
  return { found, byHand: typed || found === null, setTyped };
}

/** The thread's size and hand. `pick` is told of a new size, from the table or typed. */
export function ThreadSize({ diameter, pitch, hand, typing, pick, onHand }: { diameter: number; pitch: number; hand: Hand; typing: ReturnType<typeof useThreadTyped>; pick: (diameter: number, pitch: number) => void; onHand: (hand: Hand) => void }) {
  const { found, byHand, setTyped } = typing;
  const standard: ThreadStandard = found?.standard ?? STANDARDS[0].standard;
  const choose = (next: ThreadStandard) => {
    const line = lineNear(next, diameter);
    if (line) pick(line.diameter, line.pitch);
  };
  return (
    <>
      <Pair
        label="Where the thread comes from"
        value={byHand ? "typed" : "table"}
        options={[
          { value: "table", label: "From the table" },
          { value: "typed", label: "Typed" },
        ]}
        onChange={(way) => {
          setTyped(way === "typed");
          if (way === "table" && found === null) {
            const line = lineNear("metricCoarse", diameter);
            if (line) pick(line.diameter, line.pitch);
          }
        }}
      />
      {byHand ? (
        <div className="row">
          <NumberField label="Diameter" unit="mm" min={THREAD_LIMITS.diameter[0]} max={THREAD_LIMITS.diameter[1]} value={diameter} onChange={(v) => v !== undefined && pick(v, pitch)} />
          <NumberField label="Pitch" unit="mm" min={THREAD_LIMITS.pitch[0]} max={THREAD_LIMITS.pitch[1]} value={pitch} onChange={(v) => v !== undefined && pick(diameter, v)} />
        </div>
      ) : (
        <div className="row">
          <label className="field">
            <span className="field-label">Standard</span>
            <select value={standard} onChange={(e) => choose(e.target.value as ThreadStandard)}>
              {STANDARDS.map((s) => (
                <option key={s.standard} value={s.standard}>
                  {s.label}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span className="field-label">Size</span>
            <select
              value={found?.line.name ?? ""}
              onChange={(e) => {
                const line = tableLines(standard).find((l) => l.name === e.target.value);
                if (line) pick(line.diameter, line.pitch);
              }}
            >
              {tableLines(standard).map((l) => (
                <option key={l.name} value={l.name}>
                  {l.name}
                </option>
              ))}
            </select>
          </label>
        </div>
      )}
      {byHand && pitch >= diameter / 2 && <p className="hint warn">The pitch has to be under half the diameter.</p>}
      <span className="field-label">Hand</span>
      <Pair<Hand>
        label="Hand"
        value={hand}
        options={[
          { value: "right", label: "Right" },
          { value: "left", label: "Left" },
        ]}
        onChange={onHand}
      />
    </>
  );
}

export function LastPassTwice({ checked, help, onChange }: { checked: boolean; help: HelpTopic; onChange: (checked: boolean) => void }) {
  return (
    <div className="check-row">
      <label className="check">
        <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />
        Last pass twice
      </label>
      <HelpTip topic={help} />
    </div>
  );
}
