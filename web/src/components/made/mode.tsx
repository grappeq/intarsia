// The entries in the list of modes (`modes/index.ts`) that add a cuboid and a cylinder of typed size.

import { useRef } from "react";
import type { Design } from "../../core/types";
import { ghostLooks } from "../../model/madeGhost";
import { MADE_NAMES, type MadeKind } from "../../model/madeShape";
import type { Mode, ModeNow } from "../modes/mode";
import { Ghost2D } from "./Ghost2D";
import { MadeRow } from "./MadeRow";
import { madeScene } from "./scene3d";
import { useMade, type Made } from "./useMade";

/** What the 3D view is drawn anew for. */
export const looksOf = ({ on, ghost }: Pick<Made, "on" | "ghost">): string => (on ? `on|${ghostLooks(ghost)}` : "off");

function useMadeMode(design: Design, kind: MadeKind): ModeNow {
  const made = useMade(design, kind);
  const latest = useRef(made);
  latest.current = made;
  return {
    why: null,
    wants3d: false,
    looks: looksOf(made),
    row: () => <MadeRow made={made} />,
    flat: ({ height }) => <Ghost2D ghost={made.ghost} height={height} />,
    useMeanwhile: () => ({ hides: () => false, stands: () => null, transform: () => undefined }),
    scene: (parts) => madeScene(parts, () => latest.current),
  };
}

const modeOf = (kind: MadeKind): Mode => ({
  name: kind,
  title: `Add: ${MADE_NAMES[kind]}`,
  group: "Add",
  icon: kind,
  keys: [
    { keys: [["Enter"]], what: "In a size: adds it" },
    { keys: [["Esc"]], what: "Done" },
  ],
  // The new shape is what is worked on now: nothing is drawn, and nothing else stays selected for the arrows to move unseen.
  chosen: ({ putToolAway, clearSelection }) => {
    putToolAway();
    clearSelection();
  },
  use: (design) => useMadeMode(design, kind),
});

export const cuboid = modeOf("cuboid");
export const cylinder = modeOf("cylinder");
