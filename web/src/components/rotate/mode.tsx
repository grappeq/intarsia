// The Rotate mode's entry in the list of modes (`modes/index.ts`).

import { useRef } from "react";
import type { Design } from "../../core/types";
import { resetSlid, rotateState, setSitting } from "../../state/rotateMode";
import type { Mode, ModeNow } from "../modes/mode";
import { Rings2D } from "./Rings2D";
import { RotateRow } from "./RotateTools";
import { rotateScene } from "./scene3d";
import { useRotate } from "./useRotate";
import { useShadow } from "./useShadow";

function useRotateMode(design: Design): ModeNow {
  const rotate = useRotate(design);
  const latest = useRef(rotate);
  latest.current = rotate;
  return {
    why: rotate.off,
    wants3d: rotate.sitting,
    looks: `${rotate.parts.join(",")}|${rotate.shapes.join(",")}|${rotate.off}|${rotate.turned?.pivot.join(",")}|${rotate.turned?.stamp}`,
    row: (withParts) => <RotateRow rotate={rotate} withParts={withParts} />,
    flat: (view) => <Rings2D design={design} rotate={rotate} {...view} />,
    useMeanwhile: () => useShadow(design, rotate),
    scene: (parts) => rotateScene(parts, () => latest.current),
  };
}

export const rotate: Mode = {
  name: "rotate",
  key: "r",
  title: "Rotate",
  group: "Turn",
  icon: "rotate",
  keys: [
    { keys: [["Drag a handle"]], what: "Turns, in whole degrees" },
    { keys: [["Shift", "Drag a handle"]], what: "In steps of 15°" },
    { keys: [["Ctrl", "Drag a handle"]], what: "Free" },
    { keys: [["R"], ["Esc"]], what: "Done" },
  ],
  escape() {
    if (!rotateState().sitting) return false;
    setSitting(false);
    return true;
  },
  viewed(solid) {
    // The handles lie where they first do in a view looked at anew; a face to sit on is picked in 3D alone.
    resetSlid();
    if (!solid) setSitting(false);
  },
  use: useRotateMode,
};
