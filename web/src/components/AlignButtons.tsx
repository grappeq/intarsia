// The buttons of the toolbar's first row that put the selection somewhere in the stock: centred across it or up and down, and for
// parts flush with its top or on its bottom.

import type { Design } from "../core/types";
import { ALREADY, alignHolds, centreSelection, flushWithTop, sitOnBottom } from "../state/arrangeParts";
import { hasPart } from "../model/choices";
import { useApp } from "../state/store";
import type { usePartTurns } from "./partTurns";
import { ToolButton } from "./ToolButton";

export function AlignButtons({ design, turns }: { design: Design; turns: ReturnType<typeof usePartTurns> }) {
  const { project, selection } = useApp();
  const { parts, grey, edit } = turns;
  const withParts = hasPart(design);
  const thickness = project.base.thickness;
  const nothing = selection.length === 0 && parts.length === 0;
  const holds = alignHolds(design, parts, thickness);
  return (
    <span className="tool-group" aria-label="Centre on the stock">
      <ToolButton icon="centreX" label="Centre across the stock" onClick={() => edit((d) => centreSelection(d, selection, parts, "x"))} off={nothing} />
      <ToolButton icon="centreY" label="Centre up and down the stock" onClick={() => edit((d) => centreSelection(d, selection, parts, "y"))} off={nothing} />
      {/* Actions, not states: greyed where what they do holds already, as both do for a part as tall as the stock. */}
      {withParts && <ToolButton icon="flushTop" label="Flush with the stock's top" onClick={() => edit((d) => flushWithTop(d, parts, thickness))} off={nothing} why={grey.align ?? (holds.flush ? ALREADY : null)} />}
      {withParts && <ToolButton icon="sitBottom" label="Sit on the stock's bottom" onClick={() => edit((d) => sitOnBottom(d, parts))} off={nothing} why={grey.align ?? (holds.sit ? ALREADY : null)} />}
    </span>
  );
}
