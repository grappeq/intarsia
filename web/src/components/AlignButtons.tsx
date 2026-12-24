// The buttons of the Move mode's row that put the selection somewhere in the material: centred across it along X or Y, and for parts
// centred in its height, flush with its top or on its bottom.

import type { Design } from "../core/types";
import { ALREADY, alignHolds, centreInHeight, centreSelection, flushWithTop, sitOnBottom, tallerThanMaterial } from "../state/arrangeParts";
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
    <span className="tool-group" role="group" aria-label="Line up with the material">
      <ToolButton icon="centreX" label="Centre X across the material" onClick={() => edit((d) => centreSelection(d, selection, parts, "x"))} off={nothing} />
      <ToolButton icon="centreY" label="Centre Y across the material" onClick={() => edit((d) => centreSelection(d, selection, parts, "y"))} off={nothing} />
      {/* Actions, not states: greyed where what they do holds already, as flush and sit both do for a part as tall as the material. */}
      {withParts && <ToolButton icon="centreZ" label="Centre Z across the material" onClick={() => edit((d) => centreInHeight(d, parts, thickness))} off={nothing} why={grey.align ?? tallerThanMaterial(design, parts, thickness) ?? (holds.centre ? ALREADY : null)} />}
      {withParts && <ToolButton icon="flushTop" label="Flush with the material's top" onClick={() => edit((d) => flushWithTop(d, parts, thickness))} off={nothing} why={grey.align ?? (holds.flush ? ALREADY : null)} />}
      {withParts && <ToolButton icon="sitBottom" label="Sit on the material's bottom" onClick={() => edit((d) => sitOnBottom(d, parts))} off={nothing} why={grey.align ?? (holds.sit ? ALREADY : null)} />}
    </span>
  );
}
