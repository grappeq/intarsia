// The place of the selection as numbers, in the toolbar's second row: the point of its box they are of, X and Y, and for a part the
// point of its height and Z.

import { useState } from "react";
import type { Design } from "../core/types";
import { ANCHORS } from "../state/anchors";
import { moveSelection, selectionBox, selectionZ, withSelectionZ } from "../state/arrangeParts";
import { hasPart } from "../model/choices";
import { useMovePreview } from "../state/moveMode";
import { useApp } from "../state/store";
import { AnchorGrid, Z_REFS, ZRefGrid } from "./modes/ReferencePoints";
import { NumberField } from "./NumberField";
import type { usePartTurns } from "./partTurns";

const mm = (v: number) => Math.round(v * 100) / 100;

export function PlaceFields({ design, turns }: { design: Design; turns: ReturnType<typeof usePartTurns> }) {
  const { project, selection } = useApp();
  const { parts, anchor, zRef, setAnchor, setZRef, edit } = turns;
  // A Z typed that the part cannot take is put back to what holds: the field is made anew.
  const [zTyped, setZTyped] = useState(0);
  const withParts = hasPart(design);
  const thickness = project.base.thickness;
  // While the selection is dragged the fields show the place as it is.
  const moving = useMovePreview()?.by ?? [0, 0, 0];
  const at = ANCHORS[anchor].at;
  const lies = selectionBox(design, selection, parts);
  const box = lies && { ...lies, x: lies.x + moving[0], y: lies.y + moving[1] };
  const height = selectionZ(design, parts, thickness, zRef);
  const z = height === null || !moving[2] ? height : mm(height + moving[2]);
  return (
    <>
      <AnchorGrid anchor={anchor} setAnchor={setAnchor} />
      <span className="number-pair" title={box ? `Where ${ANCHORS[anchor].label} of the selection is, from the material's bottom-left corner` : undefined}>
        <span className="place-axis x">
          <NumberField
            deferred
            disabled={!box}
            label="X"
            unit="mm"
            min={-Infinity}
            value={box ? mm(box.x + at[0] * box.width) : undefined}
            onChange={(v) => v !== undefined && box && edit((d) => moveSelection(d, selection, parts, v - (box.x + at[0] * box.width), 0))}
          />
        </span>
        <span className="place-axis y">
          <NumberField
            deferred
            disabled={!box}
            label="Y"
            unit="mm"
            min={-Infinity}
            value={box ? mm(box.y + at[1] * box.height) : undefined}
            onChange={(v) => v !== undefined && box && edit((d) => moveSelection(d, selection, parts, 0, v - (box.y + at[1] * box.height)))}
          />
        </span>
      </span>
      {withParts && (
        <span className="number-pair" title={z !== null ? `Where ${Z_REFS.find((r) => r.ref === zRef)!.label} of the part is: 0 at the material's top, less below it` : "Z is of a part: select one"}>
          <ZRefGrid zRef={zRef} setZRef={setZRef} />
          <span className="place-axis z">
            <NumberField
              key={zTyped}
              deferred
              disabled={z === null}
              label="Z"
              unit="mm"
              min={-Infinity}
              value={z ?? undefined}
              onChange={(v) => {
                if (v === undefined) return;
                edit((d) => withSelectionZ(d, parts, thickness, zRef, v));
                // What holds after it, shown in place of what was typed where the two are not one.
                if (selectionZ(withSelectionZ(design, parts, thickness, zRef, v), parts, thickness, zRef) !== v) setZTyped((n) => n + 1);
              }}
            />
          </span>
        </span>
      )}
    </>
  );
}
