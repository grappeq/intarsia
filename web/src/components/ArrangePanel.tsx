import { useState } from "react";
import type { Design } from "../core/types";
import { heldByPart } from "../state/arrange";
import { sized } from "../state/axis";
import { barStale } from "../state/barStale";
import { pickable } from "../state/layers";
import { partsIn, partsKept, selectionWords } from "../state/arrangeParts";
import { useApp, useDispatch } from "../state/store";
import { useEditMode } from "../state/editMode";
import { useAxisEdit } from "../state/useMaterialHeld";
import { keysFor } from "./editKeys";
import { KeysHelp } from "./KeysHelp";
import { NumberField } from "./NumberField";
import { NOT_TAKEN } from "./numberEntry";
import { howToDrag } from "./shapeDrag";
import { StaleLine } from "./JawFaces";
import { useLengthField } from "./LengthField";
import { useFit } from "./useFit";

const mm = (v: number) => Math.round(v * 100) / 100;

/**
 * The panel beside the drawing while it is edited: what is selected, how
 * selecting works, and the stock. The tools themselves are above the drawing.
 */
export function ArrangePanel({ design }: { design: Design }) {
  const mode = useEditMode();
  const moving = mode === "move";
  const { project, selection, selectedParts, drawTool } = useApp();
  const dispatch = useDispatch();
  const [margin, setMargin] = useState(5);
  const [fitSaid, fit] = useFit();
  const length = useLengthField();
  const axisEdit = useAxisEdit();
  // A size the bar on the axis cannot take is said here, by its field, and not handed on.
  const [refused, setRefused] = useState<{ line: string; of: typeof project } | null>(null);
  const axis = project.base.held === "axis";
  const round = axis && project.base.bar === "round";
  const resize = (size: { width?: number; height?: number }) => {
    const made = axis ? sized(project, size) : null;
    setRefused(made && "refused" in made ? { line: made.refused, of: project } : null);
    if (made && "refused" in made) return NOT_TAKEN;
    edit((d) => ({ ...d, ...size }));
  };

  const edit = (update: (d: Design) => Design) => dispatch({ type: "editDrawing", update: (p) => (p.design ? { ...p, design: update(p.design) } : p) });
  // The parts selected are counted with the shapes, each as one.
  const parts = partsIn(design, selectedParts).length;
  const none = selection.length === 0 && parts === 0;
  const count = selectionWords(design, selection, selectedParts);
  // The drawn shapes: a part's are written from its model, and are not edited here.
  const held = heldByPart(design);
  const shapes = design.regions.filter((r) => !held(r)).length;
  const can = pickable(design, true);
  const everything = selection.length === design.regions.filter((r) => can(r.id)).length && parts === partsKept(design, (design.models ?? []).map((m) => m.id)).length;

  return (
    <aside className="panel arrange-panel" aria-label="Edit the drawing">
      <div className="panel-scroll">
        <section>
          <h2>Editing the drawing</h2>
          <p className="status-line" role="status">
            {mode === "cuboid" || mode === "cylinder"
              ? `Type the ${mode}'s sizes above the drawing and press Add. The dashed shape shows where it will go.`
              : drawTool === "line"
              ? "Drawing a line."
              : drawTool
              ? "Drag on the stock to draw the shape. It comes in selected, so that its size and place can be typed."
              : !none
                // A part may be selected on a stock with no drawn shapes.
                ? `${count} selected. ${howToDrag(moving, selection.length + parts === 1 ? "it" : "them")}, or use the tools above the drawing.`
                : shapes === 0
                  ? "The stock has no shapes yet. Choose a shape under Draw, above the drawing, and drag it out on the stock."
                  : `Click a shape to select it. The drawing has ${shapes} shape${shapes === 1 ? "" : "s"}.`}
          </p>
          <p className="hint">
            A click selects one outline; to take a shape with everything inside it, drag a box around it.
          </p>
          <div className="row links">
            <button className="link" disabled={everything} onClick={() => dispatch({ type: "setSelection", ids: design.regions.map((r) => r.id), parts: (design.models ?? []).map((m) => m.id) })}>
              Select everything
            </button>
            {!none && (
              <button className="link" onClick={() => dispatch({ type: "setSelection", ids: [] })}>
                Clear selection
              </button>
            )}
          </div>
        </section>

        <section>
          <h3>Stock</h3>
          <div className="row">
            {axis ? (
              length.field
            ) : (
              <NumberField deferred label="Width (X)" unit="mm" min={1} value={mm(design.width * design.scale)} onChange={(v) => (v === undefined ? undefined : resize({ width: v / design.scale }))} />
            )}
            {round ? (
              <NumberField readOnly label="Diameter" unit="mm" value={project.base.thickness} onChange={() => undefined} />
            ) : (
              <NumberField deferred label={axis ? "Width (Y)" : "Height (Y)"} unit="mm" min={1} value={mm(design.height * design.scale)} onChange={(v) => (v === undefined ? undefined : resize({ height: v / design.scale }))} />
            )}
          </div>
          {(length.refused ?? (refused?.of === project ? refused.line : null)) && (
            <p className="hint warn" role="alert">
              {length.refused ?? refused?.line}
            </p>
          )}
          {/* The length stands under a name it may not have been measured by: said here as in the bar's panel. */}
          <StaleLine
            stale={barStale(project)}
            put={(change) => {
              const line = axisEdit(change);
              setRefused(line === null ? null : { line, of: project });
            }}
          />
          <p className="hint">Shapes may lie beside it or run over its edges.{!axis && " The work origin stays where it is set under Stock."}</p>
          <div className="row tools">
            <NumberField label="Margin" unit="mm" value={margin} onChange={(v) => v !== undefined && setMargin(v)} />
            <button onClick={() => fit(margin)}>Fit stock to shapes</button>
          </div>
          {fitSaid && (
            <p className={fitSaid.refused ? "hint warn" : "hint"} role={fitSaid.refused ? "alert" : "status"}>
              {fitSaid.line}
            </p>
          )}
        </section>

        <section>
          <h3>Mouse and keys</h3>
          <KeysHelp only={keysFor(drawTool, selection.length + parts, mode)} />
        </section>
      </div>
      <div className="generate-bar arrange-bar">
        <button className="primary" onClick={() => dispatch({ type: "setArranging", on: false })}>
          Done editing
        </button>
      </div>
    </aside>
  );
}
