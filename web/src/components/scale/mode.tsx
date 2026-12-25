// The Scale mode's entry in the list of modes (`modes/index.ts`).

import { useRef } from "react";
import type { Design } from "../../core/types";
import type { Meanwhile, Mode, ModeNow } from "../modes/mode";
import { ScaleHandles2D } from "./Handles2D";
import { ScaleRow } from "./ScaleRow";
import { scaleScene } from "./scene3d";
import { usePartShadow } from "../modes/usePartShadow";
import { useScale, type Scale } from "./useScale";

/** The drawn shapes as they are while they are stretched, in the flat drawing. */
export function meanwhile(design: Design, { preview }: Pick<Scale, "preview">): Meanwhile {
  return {
    hides: () => false,
    stands: () => null,
    transform(shape, of) {
      if (!preview || of !== undefined || !preview.shapes.includes(shape)) return undefined;
      const { box, anchor, fx, fy } = preview;
      // The picture's Y axis points down; the board's points up.
      const x = box.x + anchor[0] * box.width;
      const y = design.height * design.scale - (box.y + anchor[1] * box.height);
      return `translate(${x} ${y}) scale(${fx} ${fy}) translate(${-x} ${-y})`;
    },
  };
}

/** The drawn shapes stretched, or the part as it will be. */
function useMeanwhile(design: Design, scale: Scale): Meanwhile {
  const { shown, on } = scale;
  const shadow = usePartShadow(design, on, shown?.part ? { part: shown.part.id, pivot: shown.part.pivot, scale: shown.fx } : null);
  return { ...meanwhile(design, scale), ...shadow };
}

/** What the 3D view is drawn anew for: the mode turned on or off among it, or its handles would come late and stay. */
export const looksOf = ({ on, linked, now }: Pick<Scale, "on" | "linked" | "now">): string =>
  `${on}|${now.shapes.join(",")}|${now.parts.join(",")}|${now.part?.key}|${now.part?.stamp}|${now.anchor}|${linked}|${now.box && [now.box.x, now.box.y, now.box.width, now.box.height]}`;

function useScaleMode(design: Design): ModeNow {
  const scale = useScale(design);
  const latest = useRef(scale);
  latest.current = scale;
  const { why } = scale;
  return {
    why,
    wants3d: false,
    looks: looksOf(scale),
    row: (withParts) => <ScaleRow scale={scale} withParts={withParts} />,
    flat: (view) => <ScaleHandles2D scale={scale} {...view} />,
    useMeanwhile: () => useMeanwhile(design, scale),
    scene: (parts) => scaleScene(parts, () => latest.current),
  };
}

export const scale: Mode = {
  name: "scale",
  key: "s",
  title: "Scale",
  group: "Size",
  icon: "scale",
  keys: [
    { keys: [["Drag a handle"]], what: "Scales: whole percent or mm" },
    { keys: [["Shift", "Drag a handle"]], what: "In steps of 10" },
    { keys: [["Ctrl", "Drag a handle"]], what: "Free" },
    { keys: [["S"], ["Esc"]], what: "Done" },
  ],
  use: useScaleMode,
};
