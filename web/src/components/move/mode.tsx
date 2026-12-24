// The Move mode's entry in the list of modes (`modes/index.ts`).

import { useRef } from "react";
import type { Design } from "../../core/types";
import type { BodyDrag } from "../../state/editMode";
import type { Mode, ModeNow } from "../modes/mode";
import { Arrows2D } from "./Arrows2D";
import { moveMeanwhile } from "./meanwhile";
import { MoveRow } from "./MoveTools";
import { moveScene, type Press3D } from "./scene3d";
import { useMove } from "./useMove";

function useMoveMode(design: Design): ModeNow {
  const move = useMove(design);
  const latest = useRef(move);
  latest.current = move;
  // One pixel of the screen in this view's measure: the flat drawing says its own with its handles, and 3D measures in pixels.
  const unit = useRef(1);
  // What the 3D view says of a press there; null in the flat drawing.
  const press = useRef<Press3D | null>(null);
  const { box } = move;
  return {
    why: move.why,
    wants3d: false,
    looks: move.on ? `on|${move.shapes.join(",")}|${move.parts.join(",")}|${move.anchor}|${move.zRef}|${box?.lo.join(",")}|${box?.hi.join(",")}` : "off",
    row: () => <MoveRow design={design} />,
    flat: (view) => {
      unit.current = view.pixel;
      return <Arrows2D move={move} {...view} />;
    },
    useMeanwhile: () => moveMeanwhile(move.preview),
    scene: (parts) => moveScene(parts, () => latest.current, press),
    // Pressed with Shift in 3D there is none, as in the flat drawing (`shapeDrag.ts`): Shift adds to the selection or takes away.
    get drag() {
      if (press.current?.shift) return undefined;
      return ({ pointer, sight }: BodyDrag, ended: () => void) => latest.current.drag({ pointer, sight, unit: press.current ? 1 : unit.current, how: { axis: "body", z: press.current?.height(pointer) ?? null }, ended });
    },
    keepsFrame: true,
  };
}

export const move: Mode = {
  name: "move",
  key: "m",
  title: "Move",
  group: "Move",
  icon: "move",
  keys: [
    { keys: [["Drag a handle"]], what: "Along its axis, whole mm" },
    { keys: [["Drag"]], what: "Across the material" },
    { keys: [["Shift", "Drag a handle"]], what: "In steps of 10" },
    { keys: [["Ctrl", "Drag"]], what: "Free" },
    { keys: [["M"], ["Esc"]], what: "Done" },
  ],
  use: useMoveMode,
};
