import { useEffect, useRef } from "react";
import { flushSync } from "react-dom";
import type { Design } from "../../core/types";
import type { Pair } from "../../model/scaleSums";
import { ANCHORS } from "../../state/anchors";
import { selectionBox, selectionTall } from "../../state/arrangeParts";
import { useEditMode } from "../../state/editMode";
import { stillHeld, type ScaleHost, type ScaleNow } from "../../state/scaleDrags";
import { baseFor, forgetBase, useScaleState } from "../../state/scaleMode";
import { useApp, useDispatch } from "../../state/store";
import { usePartTurns } from "../partTurns";

/** Why the mode cannot be turned on. */
export const NOTHING_TO_SCALE = "Select a shape first";

export function useScale(design: Design) {
  const latest = useRef<{ now: ScaleNow; host: ScaleHost } | null>(null);
  const { selection, project } = useApp();
  const dispatch = useDispatch();
  const state = useScaleState();
  const on = useEditMode() === "scale";
  const { parts, grey, anchor, setAnchor } = usePartTurns(design);
  const shapes = selection.filter((id) => design.regions.some((region) => region.id === id));
  const box = selectionBox(design, shapes, parts);
  const size: Pair = box ? [box.width, box.height] : [0, 0];
  let base: Pair = size;
  // A part keeps its size: with one selected there is nothing to count from.
  if (on && box && parts.length === 0) {
    const ids = new Set(shapes);
    base = baseFor(`${project.id}|${[...ids].sort((a, b) => a - b).join(",")}`, size, design.regions.filter((region) => ids.has(region.id)));
  }
  else if (on) forgetBase();
  const now: ScaleNow = { project: project.id, design, shapes, parts, box, anchor: ANCHORS[anchor].at, linked: state.linked, base };
  // What a held handle scales was changed, taken away or selected no longer: the drag is put back.
  useEffect(() => stillHeld(now));
  const host: ScaleHost = { edit: (update) => dispatch({ type: "editDrawing", update }) };
  latest.current = { now, host };
  return {
    ...state,
    /** What is scaled once a number still being typed, which the press on a handle has just taken, is made. */
    settled: () => {
      flushSync(() => undefined);
      return latest.current!;
    },
    on,
    now,
    host,
    anchorIndex: anchor,
    setAnchor,
    tall: selectionTall(design, parts),
    keeps: grey.size,
    why: shapes.length + parts.length === 0 ? NOTHING_TO_SCALE : null,
  };
}

export type Scale = ReturnType<typeof useScale>;
