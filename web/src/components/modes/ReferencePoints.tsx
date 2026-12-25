// The two small grids of the toolbar's second row: the point of the selection's box, and the point of the parts' height. Shown with
// the place and the size, and in the Rotate mode with the angles, where they say what things turn about; in the Scale
// mode, what stays put.

import { ANCHORS } from "../../state/anchors";
import type { ZRef } from "../../state/arrangeParts";

/** The points of the parts' height that Z can be read at: their top, middle or bottom, read from the top. */
export const Z_REFS: { ref: ZRef; label: string }[] = [
  { ref: "top", label: "the top" },
  { ref: "middle", label: "the middle" },
  { ref: "bottom", label: "the bottom" },
];

export function AnchorGrid({ anchor, setAnchor, turns = false }: { anchor: number; setAnchor: (anchor: number) => void; turns?: boolean }) {
  return (
    <span className="anchor" role="radiogroup" aria-label="Reference point" title={turns ? "The point of the selection that stays put when it is turned" : "The point of the selection that X and Y are of, and that stays put when it is resized"}>
      {ANCHORS.map((point, i) => (
        <button
          key={i}
          type="button"
          role="radio"
          aria-checked={anchor === i}
          aria-label={`${turns ? "Turn about" : "Measure and resize from"} ${point.label}`}
          title={turns ? `Turns about ${point.label}` : `X and Y are of ${point.label}; resizing keeps it in place`}
          onClick={() => setAnchor(i)}
        />
      ))}
    </span>
  );
}

export function ZRefGrid({ zRef, setZRef, turns = false, scales = false, disabled = false }: { zRef: ZRef; setZRef: (zRef: ZRef) => void; turns?: boolean; scales?: boolean; disabled?: boolean }) {
  const whole = turns || scales ? `The point of the part's height that stays put when it is ${turns ? "turned" : "scaled"}` : "The point of the part's height that Z is of";
  const named = (label: string) => (turns ? `Turn about ${label} of its height` : scales ? `Scale from ${label} of its height` : `Z of ${label}`);
  const titled = (label: string) => (turns ? `Turns about ${label} of its height` : scales ? `Scales from ${label} of its height` : `Z is of ${label} of the part`);
  return (
    <span className="anchor z-anchor" role="radiogroup" aria-label="Z reference point" title={whole}>
      {Z_REFS.map(({ ref, label }) => (
        <button
          key={ref}
          type="button"
          role="radio"
          aria-checked={zRef === ref}
          aria-label={named(label)}
          title={titled(label)}
          disabled={disabled}
          onClick={() => setZRef(ref)}
        />
      ))}
    </span>
  );
}
