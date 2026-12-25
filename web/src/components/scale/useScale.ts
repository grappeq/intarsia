import { useEffect, useRef } from "react";
import { flushSync } from "react-dom";
import { host as pageHost } from "../../agent/host";
import type { Design } from "../../core/types";
import { scalePartIn } from "../../model/live";
import { scaleOf } from "../../model/scaledPart";
import type { Pair } from "../../model/scaleSums";
import { ANCHORS } from "../../state/anchors";
import { selectionBox, selectionTall } from "../../state/arrangeParts";
import { useEditMode } from "../../state/editMode";
import { stillHeld, type ScaleHost, type ScaleNow } from "../../state/scaleDrags";
import { baseFor, forgetBase, previewNow, useScaleState } from "../../state/scaleMode";
import { askedFactor, partNow, type PartHost } from "../../state/scaleParts";
import { useApp, useDispatch } from "../../state/store";
import { usePartTurns } from "../partTurns";

/** Why the mode cannot be turned on. */
export const NOTHING_TO_SCALE = "Select a shape or a part first";

export function useScale(design: Design) {
  const latest = useRef<{ now: ScaleNow; host: ScaleHost } | null>(null);
  const { selection, project } = useApp();
  const dispatch = useDispatch();
  const state = useScaleState();
  const on = useEditMode() === "scale";
  const { parts, alone, grey, anchor, zRef, setAnchor, setZRef } = usePartTurns(design);
  const shapes = selection.filter((id) => design.regions.some((region) => region.id === id));
  const box = selectionBox(design, shapes, parts);
  const size: Pair = box ? [box.width, box.height] : [0, 0];
  // What the drawing shows as being scaled, and the same where it is what is selected now.
  const shown = previewNow(design.models);
  const preview = shown?.part && shown.part.id !== alone?.id ? null : shown;
  const turned = alone ? partNow({ ...project, design }, { project: project.id, shapes, parts, anchor, zRef }) : null;
  const factor = alone && turned ? askedFactor(turned.key, scaleOf(alone)) : null;
  // While a size typed or let go of is being made the shapes are being written: the fields then take what is typed next.
  const busy = !!preview?.part || factor !== null;
  const off = busy ? null : grey.size;

  let base: Pair = size;
  if (on && box && parts.length === 0) {
    const ids = new Set(shapes);
    base = baseFor(`${project.id}|${[...ids].sort((a, b) => a - b).join(",")}`, size, design.regions.filter((region) => ids.has(region.id)));
  } else {
    if (on) forgetBase();
    // A part's 100 % is the size in its file.
    if (alone) base = [size[0] / scaleOf(alone), size[1] / scaleOf(alone)];
  }
  const now: ScaleNow = {
    project: project.id,
    design,
    shapes,
    parts,
    part: off ? null : turned,
    box,
    anchor: ANCHORS[anchor].at,
    // A part scales evenly only.
    linked: state.linked || parts.length > 0,
    base,
  };
  // What a held handle scales was changed, taken away or selected no longer: the drag is put back.
  useEffect(() => stillHeld(now));
  const app = pageHost();
  const partHost: PartHost | undefined = app
    ? {
        turned: (target) => partNow(app.state().project, target),
        scalePart: (id, scale, about) => scalePartIn(app, id, scale, about),
        say: (notice) => dispatch({ type: "notice", notice }),
      }
    : undefined;
  const host: ScaleHost = { edit: (update) => dispatch({ type: "editDrawing", update }), parts: partHost };
  latest.current = { now, host };
  return {
    ...state,
    linked: now.linked,
    preview,
    shown,
    /** What is scaled once a number still being typed, which the press on a handle has just taken, is made. */
    settled: () => {
      flushSync(() => undefined);
      return latest.current!;
    },
    /** How many times each field's typed number has been taken or refused. */
    taken: state.settled,
    on,
    now,
    host,
    /** How many times its size the part is shown while a typed size waits, or null. */
    factor,
    anchorIndex: anchor,
    setAnchor,
    zRef,
    setZRef,
    tall: selectionTall(design, parts),
    /** Why a part selected cannot be scaled, or the last scaling was not made; null for neither. */
    keeps: off ?? (state.fault && state.fault.key === turned?.key ? state.fault.text : null),
    why: shapes.length + parts.length === 0 ? NOTHING_TO_SCALE : null,
  };
}

export type Scale = ReturnType<typeof useScale>;
