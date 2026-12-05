import { useRef } from "react";
import { core } from "../core/client";
import type { Design, Project } from "../core/types";
import { emptiedSteps, heldByPart, keepOnly, moveToLayer } from "../state/arrange";
import { addLayer, layerOf, shapesOn } from "../state/layers";
import { copySelection, deleteRefused, partsIn, planDelete, selectionWords } from "../state/arrangeParts";
import { clearsOffsetLine, offsetAreas, offsetSelection } from "../state/offset";
import { useApp, useDispatch } from "../state/store";

/** Board left around the shapes that are kept by "Keep only", mm. */
const KEEP_MARGIN = 5;

/**
 * What can be done to the selected shapes besides moving and resizing them:
 * the same from the toolbar above the drawing, from the keyboard, from the
 * menu a right click opens and from the list of layers.
 */
export function useShapeActions(design: Design) {
  const { project, selection, selectedParts, activeStepId, activeLayer, notice } = useApp();
  const dispatch = useDispatch();
  // The drawing as it is now, for an offset to hold what the core made against once it is done; and the line the last one said.
  const latest = useRef(project.design);
  latest.current = project.design;
  const offsetSaid = useRef<string | null>(null);

  const editProject = (update: (p: Project) => Project, select?: number[], layer?: number, selectParts?: number[]) => dispatch({ type: "editDrawing", update, select, layer, selectParts });
  const say = (text: string) => dispatch({ type: "notice", notice: { kind: "info", text } });

  // The parts selected beside the shapes, as a whole each: copied and deleted with them. Keep only is for drawn shapes.
  const partIds = partsIn(design, selectedParts).map((model) => model.id);
  const parts = partIds.length;
  const none = selection.length === 0;
  const nothing = none && parts === 0;
  const count = selectionWords(design, selection, partIds);
  // The drawn shapes: a part's go only with their part, and are neither deleted nor counted here.
  const held = heldByPart(design);
  const drawn = design.regions.filter((r) => !held(r));
  const everything = selection.length === drawn.length && !(none && parts > 0);

  // Delete is refused only where nothing would be left on the stock, and then says why.
  const refused = project.design ? deleteRefused(project.design, selection, partIds) : null;
  const remove = () => {
    const plan = planDelete(project, selection, partIds);
    if (!plan) return;
    if ("refused" in plan) return say(plan.refused);
    // One question for all of it, where a step uses what goes.
    if (plan.ask && !confirm(plan.ask)) return;
    editProject(plan.update);
  };

  /** Copies the selection beside it, the copy then selected: a part's copy is a second placing of its STEP file, with its own shapes. */
  const duplicate = () => {
    if (nothing) return;
    const copy = copySelection(design, selection, partIds);
    editProject((p) => ({ ...p, design: copy.design }), copy.shapes, undefined, copy.parts);
  };

  const keep = () => {
    if (none || everything || parts > 0) return;
    const kept = selection;
    const others = drawn.length - kept.length;
    const emptied = emptiedSteps(
      project,
      drawn.map((r) => r.id).filter((id) => !kept.includes(id)),
    );
    const gone = emptied.length > 0 ? ` ${emptied.map((n) => `"${n}"`).join(" and ")} will be removed with them.` : "";
    if (!confirm(`Delete the other ${others} shape${others === 1 ? "" : "s"} and fit the stock to what is left?${gone}`)) return;
    editProject((p) => keepOnly(p, selection, KEEP_MARGIN / design.scale));
  };

  /** Why the selection cannot be offset, or null: an open line has no inside. */
  const lines = offsetAreas(design, selection).lines;
  const offsetRefused = none ? null : lines.length > 0 ? "An open line has no inside to offset" : null;

  /**
   * New shapes `distance` mm outside the selected ones, or inside them for less than 0, on the layer drawn on, then selected. The
   * originals stay. One step to undo; where nothing comes of any, nothing changes and a line says so, which the next offset that
   * says nothing takes away.
   */
  const offset = async (distance: number): Promise<void> => {
    if (none || offsetRefused) return;
    const done = await offsetSelection({ design, selection, distance, activeLayer, ask: (areas, delta) => core.call("offsetShapes", areas, delta), now: () => latest.current ?? null });
    if (done.edit) editProject(done.edit.update, done.edit.select, done.edit.layer);
    if (done.say) {
      dispatch({ type: "notice", notice: done.say });
      offsetSaid.current = done.say.text;
    } else if (clearsOffsetLine(done, notice?.text, offsetSaid.current)) dispatch({ type: "notice", notice: null });
  };

  /** Puts the selected shapes on a layer, which becomes the one that is drawn on. */
  const moveTo = (layer: number) => {
    if (none) return;
    editProject(
      (p) => {
        const moved = p.design && moveToLayer(p.design, selection, layer);
        return moved && moved !== p.design ? { ...p, design: moved } : p;
      },
      undefined,
      layer,
    );
  };

  /** Puts the selected shapes on a new layer, on top. */
  const moveToNew = () => {
    if (none) return;
    const made = addLayer(design);
    editProject((p) => (p.design ? { ...p, design: moveToLayer(addLayer(p.design).design, selection, made.id) } : p), undefined, made.id);
  };

  /** Selects every shape on a layer. Not while an inlay or operation is open: a click then adds to it. */
  const selectLayer = (layer: number) => {
    if (activeStepId === null) dispatch({ type: "setSelection", ids: shapesOn(design, layer) });
  };

  /** The ids of the layers the selected shapes are on. */
  const chosen = new Set(selection);
  const selectedOn = new Set(design.regions.filter((r) => chosen.has(r.id)).map(layerOf));

  return { none, nothing, count, everything, refused, parts, remove, duplicate, keep, offset, offsetRefused, moveTo, moveToNew, selectLayer, selectedOn };
}
