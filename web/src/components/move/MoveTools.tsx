// The second row of the drawing's toolbar while the Move mode is on: the place of the selection, in the same fields as without the
// mode, and the buttons that line it up with the material.

import type { Design } from "../../core/types";
import { AlignButtons } from "../AlignButtons";
import { usePartTurns } from "../partTurns";
import { PlaceFields } from "../PlaceFields";
import "./move.css";

export function MoveRow({ design }: { design: Design }) {
  const turns = usePartTurns(design);
  return (
    <div className="tool-row numbers mode-row move-row">
      <PlaceFields design={design} turns={turns} />
      <AlignButtons design={design} turns={turns} />
    </div>
  );
}
