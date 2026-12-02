import { useState } from "react";
import type { Design } from "../core/types";
import { heldByPart, trimBoard } from "../state/arrange";
import { pickable } from "../state/layers";
import { partsIn, partsKept, selectionWords } from "../state/arrangeParts";
import { useApp, useDispatch } from "../state/store";
import { keysFor } from "./editKeys";
import { KeysHelp } from "./KeysHelp";
import { NumberField } from "./NumberField";
import { ModelsSection } from "./ModelsPanel";

const mm = (v: number) => Math.round(v * 100) / 100;

/**
 * The panel beside the drawing while it is edited: what is selected, how
 * selecting works, and the stock. The tools themselves are above the drawing.
 */
export function ArrangePanel({ design }: { design: Design }) {
  const { selection, selectedParts, drawTool } = useApp();
  const dispatch = useDispatch();
  const [margin, setMargin] = useState(5);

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
            {drawTool === "line"
              ? "Drawing a line."
              : drawTool
              ? "Drag on the stock to draw the shape. It comes in selected, so that its size and place can be typed."
              : !none
                // A part may be selected on a stock with no drawn shapes.
                ? `${count} selected. Drag ${selection.length + parts === 1 ? "it" : "them"}, or use the tools above the drawing.`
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
            <NumberField deferred label="Width (X)" unit="mm" min={1} value={mm(design.width * design.scale)} onChange={(v) => v !== undefined && edit((d) => ({ ...d, width: v / d.scale }))} />
            <NumberField deferred label="Height (Y)" unit="mm" min={1} value={mm(design.height * design.scale)} onChange={(v) => v !== undefined && edit((d) => ({ ...d, height: v / d.scale }))} />
          </div>
          <p className="hint">Shapes may lie beside it or run over its edges. The work origin stays where it is set under Stock.</p>
          <div className="row tools">
            <NumberField label="Margin" unit="mm" value={margin} onChange={(v) => v !== undefined && setMargin(v)} />
            <button onClick={() => edit((d) => trimBoard(d, margin / d.scale))}>Fit stock to shapes</button>
          </div>
        </section>

        <ModelsSection design={design} heading="h3" />

        <section>
          <h3>Mouse and keys</h3>
          <KeysHelp only={keysFor(drawTool, selection.length + parts)} />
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
