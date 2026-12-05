// A colour for the stock or an inlay: one line with the colour and its name, that opens the swatches under it.

import { useEffect, useRef, useState } from "react";
import { SWATCH_GROUPS, colourName } from "../state/swatches";
import { focusSoon, useDismiss } from "./Layers";

/** Whether focus moving to `to` closes the open field: it went to something outside. Focus going nowhere is the system's colour picker opening, and that keeps it. */
export function focusLeft(open: boolean, to: unknown, inside: (to: unknown) => boolean): boolean {
  return open && !!to && !inside(to);
}

export function ColorField({ label, value, onChange, hint, startOpen }: { label: string; value: string; onChange: (color: string) => void; hint?: string; startOpen?: boolean }) {
  const current = value.trim().toLowerCase();
  const name = colourName(current);
  const [open, setOpen] = useState(!!startOpen);
  const wrap = useRef<HTMLDivElement>(null);
  const pop = useRef<HTMLDivElement>(null);
  const back = () => focusSoon(() => wrap.current?.querySelector<HTMLElement>(".colour-button"));
  // A click outside closes it, and Escape too, with the focus back on the button. The window losing focus does not: that is
  // the system's colour picker opening, and the colour is being set live in it.
  useDismiss(
    wrap,
    open,
    (byKey) => {
      setOpen(false);
      if (byKey) back();
    },
    undefined,
    true,
  );
  // The side panel scrolls: the opened swatches are brought into view where they would be cut off.
  useEffect(() => {
    if (open) pop.current?.scrollIntoView?.({ block: "nearest" });
  }, [open]);
  return (
    <div className="field" role="group" aria-label={label}>
      <span className="field-label">{label}</span>
      <div
        className="colour-pick"
        ref={wrap}
        onBlur={(e) => {
          const within = e.currentTarget;
          if (focusLeft(open, e.relatedTarget, (to) => within.contains(to as Node))) setOpen(false);
        }}
      >
        <button type="button" className="colour-button" aria-expanded={open} aria-label={`${label}: ${name}`} onClick={() => setOpen(!open)}>
          <span className="colour-chip" style={{ background: current }} aria-hidden="true" />
          <span className="colour-name">{name}</span>
          <span className="colour-caret" aria-hidden="true">
            ▾
          </span>
        </button>
        {open && (
          <div className="colours colour-pop" ref={pop} role="group" aria-label={`${label}: colours`}>
            {SWATCH_GROUPS.map((group) => (
              <div key={group.name} className="colour-row" role="group" aria-label={group.name}>
                <span className="colour-group">{group.name}</span>
                {group.swatches.map((w) => (
                  <button
                    key={w.color}
                    type="button"
                    className="colour"
                    style={{ background: w.color }}
                    aria-pressed={w.color === current}
                    aria-label={w.name}
                    title={w.name}
                    onClick={() => {
                      onChange(w.color);
                      setOpen(false);
                      back();
                    }}
                  />
                ))}
              </div>
            ))}
            <div className="colour-row">
              <span className="colour-group">Other</span>
              <input type="color" className="colour-other" value={current} aria-label={`${label}: another colour`} title="Another colour" onChange={(e) => onChange(e.target.value)} />
            </div>
          </div>
        )}
      </div>
      {hint && <span className="hint">{hint}</span>}
    </div>
  );
}
