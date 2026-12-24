// The size of the selection as numbers, in the toolbar's second row: W, H, for a part how tall it is, whether the proportions are
// kept, and scaling by a percentage.

import { useState } from "react";
import type { Design } from "../core/types";
import { stretchOnBoard } from "../state/arrange";
import { ANCHORS } from "../state/anchors";
import { selectionBox, selectionTall } from "../state/arrangeParts";
import { hasPart } from "../model/choices";
import { useApp } from "../state/store";
import { NumberField } from "./NumberField";
import type { usePartTurns } from "./partTurns";

const mm = (v: number) => Math.round(v * 100) / 100;

export function SizeFields({ design, turns }: { design: Design; turns: ReturnType<typeof usePartTurns> }) {
  const { selection } = useApp();
  const { parts, grey, anchor, edit } = turns;
  const [percent, setPercent] = useState(50);
  const [proportional, setProportional] = useState(true);
  const withParts = hasPart(design);
  const box = selectionBox(design, selection, parts);
  const at = ANCHORS[anchor].at;
  /** Resizes the selection about the chosen point. Not with a part in it, which keeps its size. */
  const resize = (fx: number, fy: number) => {
    if (box && parts.length === 0) edit((d) => stretchOnBoard(d, selection, fx, fy, at));
  };
  const tall = selectionTall(design, parts);
  return (
    <>
      <span className="number-pair" title={grey.size ?? undefined}>
        <NumberField
          deferred
          disabled={!box}
          readOnly={!!grey.size}
          label="W"
          unit="mm"
          min={0.01}
          value={box ? mm(box.width) : undefined}
          onChange={(v) => v !== undefined && box && box.width > 0 && resize(v / box.width, proportional ? v / box.width : 1)}
        />
        <NumberField
          deferred
          disabled={!box}
          readOnly={!!grey.size}
          label="H"
          unit="mm"
          min={0.01}
          value={box ? mm(box.height) : undefined}
          onChange={(v) => v !== undefined && box && box.height > 0 && resize(proportional ? v / box.height : 1, v / box.height)}
        />
        {withParts && <NumberField disabled={tall === null} readOnly label="Tall" unit="mm" value={tall === null ? undefined : mm(tall)} onChange={() => undefined} />}
        <button type="button" className="ratio" aria-pressed={proportional} disabled={!!grey.size} title={grey.size ?? "Keep proportions: when the width or the height is typed, the other follows"} onClick={() => setProportional(!proportional)}>
          {proportional ? "W:H kept" : "W:H free"}
        </button>
      </span>
      <span className="tool-number" title={grey.size ?? undefined}>
        <NumberField label="Scale by" unit="%" min={0.1} value={percent} onChange={(v) => v !== undefined && setPercent(v)} />
        <button type="button" disabled={!box || percent === 100 || !!grey.size} onClick={() => resize(percent / 100, percent / 100)}>
          Scale
        </button>
      </span>
    </>
  );
}
