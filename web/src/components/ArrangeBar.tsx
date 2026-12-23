import { useEffect, useRef, useState } from "react";
import type { Design } from "../core/types";
import { stretchOnBoard } from "../state/arrange";
import { mirrorProject } from "../state/tabPlaces";
import {
  ALREADY,
  alignHolds,
  greyedName,
  centreSelection,
  flushWithTop,
  moveSelection,
  selectionBox,
  selectionTall,
  selectionZ,
  sitOnBottom,
  withSelectionZ,
  type ZRef,
} from "../state/arrangeParts";
import { usePartTurns } from "./partTurns";
import { ANCHORS } from "../state/anchors";
import { turnLabel } from "../model/turnRings";
import { PartFileMenu } from "./PartFileMenu";
import { hasPart } from "../model/choices";
import { DRAW_LIMITS, type DrawTool } from "../state/shapes";
import { useApp, useDispatch } from "../state/store";
import { ToolIcon, type ToolIconName } from "./icons";
import { NumberField } from "./NumberField";
import { useImportSvg } from "./DesignPanel";
import { MoveToLayerButton, focusSoon, useDismiss } from "./Layers";
import { OFFSET_DEFAULT, OFFSET_MOST, OFFSET_WAY_DEFAULT, signedDistance, type OffsetWay } from "../state/offset";
import { useShapeActions } from "./shapeActions";
import { usePickView } from "../state/pickingNow";
import { isEdgeFace } from "../model/shapeFaces";
import { editGreyed, slantGreyed } from "../model/edgeView";

const mm = (v: number) => Math.round(v * 100) / 100;

/** The drawing tools, in the order of their buttons, with how each is used, in few words: the line must not wrap. */
const DRAW_TOOLS: { tool: DrawTool; label: string; how: string }[] = [
  { tool: "rectangle", label: "Rectangle", how: "Drag on the stock. Shift: a square. Ctrl: from the middle." },
  { tool: "ellipse", label: "Ellipse or circle", how: "Drag on the stock. Shift: a circle. Ctrl: from the middle." },
  { tool: "polygon", label: "Polygon", how: "Drag from the middle to a corner. Shift: steps of 15°." },
  { tool: "line", label: "Line", how: "Click point after point. Enter or a double click ends it. Shift: steps of 15°, onto points. Ctrl: no snapping." },
];

/**
 * The bar above the drawing: what a click on the drawing does (pick shapes
 * for inlays and operations, or edit the drawing), and bringing in drawings.
 */
export function StageBar() {
  const { arranging, project } = useApp();
  const dispatch = useDispatch();
  const addDrawing = useImportSvg();
  // With an edge's page shown nothing is drawn or edited: its Edit is greyed, with why.
  const view = usePickView(false);
  const onEdge = !arranging && (view.angle !== undefined || isEdgeFace(view.face));
  return (
    <div className="stage-bar">
      <div className="tabs" role="group" aria-label="What a click on the drawing does">
        <button aria-pressed={!arranging} onClick={() => arranging && dispatch({ type: "setArranging", on: false })} title="Click shapes to make inlays and operations from them">
          <ToolIcon name="pick" />
          Pick shapes
        </button>
        <button aria-pressed={arranging} disabled={onEdge} onClick={() => !arranging && dispatch({ type: "setArranging", on: true })} title={onEdge ? (view.angle !== undefined ? slantGreyed(view.angle) : editGreyed(project.base.held === "axis")) : "Draw shapes, and move, resize, turn, copy or delete them"}>
          <ToolIcon name="edit" />
          Edit
        </button>
      </div>
      <button onClick={addDrawing} title="SVG or DXF drawings, or STEP parts. Files can also be dropped on the window.">
        <ToolIcon name="add" />
        Add drawing or part…
      </button>
    </div>
  );
}

/** The points of the parts' height that Z can be read at: their top, middle or bottom, read from the top. */
const Z_REFS: { ref: ZRef; label: string }[] = [
  { ref: "top", label: "the top" },
  { ref: "middle", label: "the middle" },
  { ref: "bottom", label: "the bottom" },
];

/**
 * The tools for editing the drawing, above it: the shapes that can be
 * drawn, what can be done to the selected shapes and parts, and their
 * position and size as numbers. Also the keys that work while editing.
 *
 * A part is moved, centred and raised here as a whole; what it cannot have
 * done, as a change of size, is greyed with why. Z, Tall and the two buttons
 * that set a part's height in the stock are there only when the drawing has a
 * part: a drawing without one has the bar as it ever had.
 *
 * The bar is as tall with a selection as without one, and with a drawing
 * tool as without: the drawing under it must not move when a shape is
 * clicked.
 */
export function ArrangeBar({ design }: { design: Design }) {
  const { project, selection, undo, redo, drawTool, drawOptions } = useApp();
  const dispatch = useDispatch();
  const [angle, setAngle] = useState(45);
  const [percent, setPercent] = useState(50);
  // A Z typed that the part cannot take is put back to what holds: the field is made anew.
  const [zTyped, setZTyped] = useState(0);
  const [proportional, setProportional] = useState(true);
  // Where the bar is narrow, turning by an angle and scaling by a percentage wait behind a button.
  const [more, setMore] = useState(false);

  // What turns a part is shared with the rings in 3D; the reference point of the box and the point of the height are theirs too.
  const { parts, alone, grey, anchor, zRef, setAnchor, setZRef, edit, turnAbout, turnZ } = usePartTurns(design);
  const withParts = hasPart(design);
  const thickness = project.base.thickness;
  const nothing = selection.length === 0 && parts.length === 0;
  const holds = alignHolds(design, parts, thickness);

  const box = selectionBox(design, selection, parts);
  const at = ANCHORS[anchor].at;
  /** Resizes the selection about the chosen point. Not with a part in it, which keeps its size. */
  const resize = (fx: number, fy: number) => {
    if (box && parts.length === 0) edit((d) => stretchOnBoard(d, selection, fx, fy, at));
  };
  const { count, everything, refused, remove, duplicate, keep, offset, offsetRefused } = useShapeActions(design);
  const none = selection.length === 0;
  const z = selectionZ(design, parts, thickness, zRef);
  const tall = selectionTall(design, parts);

  // The keyboard works wherever the focus is, except while typing in a field.
  const actions = useRef({ remove, duplicate });
  actions.current = { remove, duplicate };
  const drawing = useRef(drawTool);
  drawing.current = drawTool;
  const selectionNow = useRef({ shapes: selection, parts });
  selectionNow.current = { shapes: selection, parts };
  const designNow = useRef(design);
  designNow.current = design;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      // A tick box or a button with the focus does not take the keys away; the grip of a list does.
      const typing =
        target !== null &&
        ((target.tagName === "INPUT" && (target as HTMLInputElement).type !== "checkbox") ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.classList.contains("grip"));
      const command = e.ctrlKey || e.metaKey;
      const key = e.key.toLowerCase();
      if (command && key === "z") {
        e.preventDefault();
        dispatch({ type: e.shiftKey ? "redoDrawing" : "undoDrawing" });
        return;
      }
      if (command && key === "y") {
        e.preventDefault();
        dispatch({ type: "redoDrawing" });
        return;
      }
      // A menu that is open takes the arrows and the other keys for itself.
      if (typing || document.querySelector("dialog[open]") || target?.closest('[role="menu"]')) return;
      const step = e.shiftKey ? 0.1 : 1;
      const moves: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, step], ArrowDown: [0, -step] };
      if (moves[e.key]) {
        e.preventDefault();
        const [dx, dy] = moves[e.key];
        const { shapes, parts: chosen } = selectionNow.current;
        dispatch({
          type: "editDrawing",
          tag: "nudge",
          at: Date.now(),
          update: (p) => (p.design ? { ...p, design: moveSelection(p.design, shapes, chosen, dx, dy) } : p),
        });
      } else if (e.key === "Delete" || e.key === "Backspace") {
        e.preventDefault();
        actions.current.remove();
      } else if (e.key === "Escape") {
        // Escape puts a drawing tool away; without one it clears the selection.
        if (drawing.current) dispatch({ type: "setDrawTool", tool: null });
        else dispatch({ type: "setSelection", ids: [] });
      } else if (command && key === "a") {
        e.preventDefault();
        // Those that can be picked: the store leaves out hidden and locked layers, and takes each part as a whole.
        const all = designNow.current;
        dispatch({ type: "setSelection", ids: all.regions.map((r) => r.id), parts: (all.models ?? []).map((m) => m.id) });
      } else if (command && key === "d") {
        e.preventDefault();
        actions.current.duplicate();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [dispatch]);

  /** A button of the bar. Greyed for `why`, it says why on hover in place of what it does. */
  const tool = (icon: ToolIconName, label: string, onClick: () => void, off = none, extra = "", why?: string | null) => (
    <button type="button" className={`tool${extra}`} disabled={off || !!why} onClick={onClick} aria-label={greyedName(label, why)} title={why ?? label}>
      <ToolIcon name={icon} />
    </button>
  );

  const active = DRAW_TOOLS.find((t) => t.tool === drawTool);
  const option = (change: Partial<typeof drawOptions>) => dispatch({ type: "setDrawOptions", options: { ...drawOptions, ...change } });

  return (
    <div className={`arrange-tools${more ? " more" : ""}`} role="toolbar" aria-label="Draw shapes and change the selected ones">
      <div className="tool-row">
        <span className="tool-group">
          {tool("undo", "Undo (Ctrl+Z)", () => dispatch({ type: "undoDrawing" }), undo.length === 0)}
          {tool("redo", "Redo (Ctrl+Y)", () => dispatch({ type: "redoDrawing" }), redo.length === 0)}
        </span>
        <span className="tool-group" role="group" aria-label="Draw">
          {DRAW_TOOLS.map(({ tool: name, label }) => (
            <button
              key={name}
              type="button"
              className="tool"
              aria-pressed={drawTool === name}
              aria-label={`Draw: ${label}`}
              title={`Draw: ${label}`}
              onClick={() => dispatch({ type: "setDrawTool", tool: drawTool === name ? null : name })}
            >
              <ToolIcon name={name} />
            </button>
          ))}
        </span>
        <span className="tool-group" aria-label="Turn">
          {withParts && (
            <>
              <span className="axis-name" aria-hidden="true">X</span>
              {tool("turnLeft", turnLabel("x", 1), () => turnAbout("x", 1), nothing, "", grey.turnXY)}
              {tool("turnRight", turnLabel("x", -1), () => turnAbout("x", -1), nothing, "", grey.turnXY)}
              <span className="axis-name" aria-hidden="true">Y</span>
              {tool("turnLeft", turnLabel("y", 1), () => turnAbout("y", 1), nothing, "", grey.turnXY)}
              {tool("turnRight", turnLabel("y", -1), () => turnAbout("y", -1), nothing, "", grey.turnXY)}
              <span className="axis-name" aria-hidden="true">Z</span>
            </>
          )}
          {tool("turnLeft", withParts ? turnLabel("z", 1) : "Turn left by 90°", () => turnZ(90), nothing)}
          {tool("turnRight", withParts ? turnLabel("z", -1) : "Turn right by 90°", () => turnZ(-90), nothing)}
          <span className="tool-number">
            <NumberField label="Turn left by" unit="°" min={-360} max={360} value={angle} onChange={(v) => v !== undefined && setAngle(v)} />
            <button type="button" disabled={nothing || angle % 360 === 0} onClick={() => turnZ(angle)}>
              Turn
            </button>
          </span>
        </span>
        <span className="tool-group" aria-label="Mirror">
          {tool("mirrorX", "Mirror left to right", () => dispatch({ type: "editDrawing", update: (p) => mirrorProject(p, selection, "x") }), none, "", grey.mirror)}
          {tool("mirrorY", "Mirror top to bottom", () => dispatch({ type: "editDrawing", update: (p) => mirrorProject(p, selection, "y") }), none, "", grey.mirror)}
        </span>
        <span className="tool-group" aria-label="Centre on the stock">
          {tool("centreX", "Centre across the stock", () => edit((d) => centreSelection(d, selection, parts, "x")), nothing)}
          {tool("centreY", "Centre up and down the stock", () => edit((d) => centreSelection(d, selection, parts, "y")), nothing)}
          {/* Actions, not states: greyed where what they do holds already, as both do for a part as tall as the stock. */}
          {withParts && tool("flushTop", "Flush with the stock's top", () => edit((d) => flushWithTop(d, parts, thickness)), nothing, "", grey.align ?? (holds.flush ? ALREADY : null))}
          {withParts && tool("sitBottom", "Sit on the stock's bottom", () => edit((d) => sitOnBottom(d, parts)), nothing, "", grey.align ?? (holds.sit ? ALREADY : null))}
        </span>
        <span className="tool-group">
          <MoveToLayerButton design={design} />
          {tool("copy", "Copy beside (Ctrl+D)", duplicate, nothing)}
          {tool("keep", `Keep only ${selection.length === 1 ? "this" : "these"}: delete every other shape and fit the stock to what is left`, keep, none || everything, "", grey.keep)}
          {tool("remove", `Delete ${count} (Delete)`, remove, nothing, " danger", refused)}
          {alone && <PartFileMenu design={design} model={alone} />}
        </span>
        <button type="button" className="tool more-toggle" aria-pressed={more} aria-label="More: turn by an angle, scale by a percentage" title="More: turn by an angle, scale by a percentage" onClick={() => setMore(!more)}>
          <ToolIcon name="more" />
        </button>
      </div>

      <div className="tool-stack">
        {active && (
          <div className="tool-row numbers draw-options">
            {active.tool === "rectangle" && (
              <NumberField label="Corner radius" unit="mm" value={drawOptions.corner} onChange={(v) => v !== undefined && option({ corner: v })} />
            )}
            {active.tool === "polygon" && (
              <NumberField label="Sides" whole min={DRAW_LIMITS.sides[0]} max={DRAW_LIMITS.sides[1]} value={drawOptions.sides} onChange={(v) => v !== undefined && option({ sides: v })} />
            )}
            <span className="muted" role="status">
              {active.how} Esc: done.
            </span>
          </div>
        )}
        {/* Always there, so that the bar keeps its height: empty without a selection, and out of sight under a drawing tool's options. */}
        <div className={`tool-row numbers${active ? " unseen" : ""}`} inert={active !== undefined} title={box ? undefined : withParts ? "Select a shape or a part to see and type its place and size" : "Select a shape to see and type its place and size"}>
          <span className="anchor" role="radiogroup" aria-label="Reference point" title="The point of the selection that X and Y are of, and that stays put when it is resized">
            {ANCHORS.map((point, i) => (
              <button key={i} type="button" role="radio" aria-checked={anchor === i} aria-label={`Measure and resize from ${point.label}`} title={`X and Y are of ${point.label}; resizing keeps it in place`} onClick={() => setAnchor(i)} />
            ))}
          </span>
          <span className="number-pair" title={box ? `Where ${ANCHORS[anchor].label} of the selection is, from the stock's bottom-left corner` : undefined}>
            <NumberField
              deferred
              disabled={!box}
              label="X"
              unit="mm"
              min={-Infinity}
              value={box ? mm(box.x + at[0] * box.width) : undefined}
              onChange={(v) => v !== undefined && box && edit((d) => moveSelection(d, selection, parts, v - (box.x + at[0] * box.width), 0))}
            />
            <NumberField
              deferred
              disabled={!box}
              label="Y"
              unit="mm"
              min={-Infinity}
              value={box ? mm(box.y + at[1] * box.height) : undefined}
              onChange={(v) => v !== undefined && box && edit((d) => moveSelection(d, selection, parts, 0, v - (box.y + at[1] * box.height)))}
            />
          </span>
          {withParts && (
            <span className="number-pair" title={z !== null ? `Where ${Z_REFS.find((r) => r.ref === zRef)!.label} of the part is: 0 at the stock's top, less below it` : "Z is of a part: select one"}>
              <span className="anchor z-anchor" role="radiogroup" aria-label="Z reference point" title="The point of the part's height that Z is of">
                {Z_REFS.map(({ ref, label }) => (
                  <button key={ref} type="button" role="radio" aria-checked={zRef === ref} aria-label={`Z of ${label}`} title={`Z is of ${label} of the part`} onClick={() => setZRef(ref)} />
                ))}
              </span>
              <NumberField
                key={zTyped}
                deferred
                disabled={z === null}
                label="Z"
                unit="mm"
                min={-Infinity}
                value={z ?? undefined}
                onChange={(v) => {
                  if (v === undefined) return;
                  edit((d) => withSelectionZ(d, parts, thickness, zRef, v));
                  // What holds after it, shown in place of what was typed where the two are not one.
                  if (selectionZ(withSelectionZ(design, parts, thickness, zRef, v), parts, thickness, zRef) !== v) setZTyped((n) => n + 1);
                }}
              />
            </span>
          )}
          <span className="number-pair" title={grey.size ?? undefined}>
            <NumberField
              deferred
              disabled={!box}
              readOnly={!!grey.size}
              label="W"
              unit="mm"
              min={0.01}
              value={box ? mm(box.width) : undefined}
              onChange={(v) => v !== undefined && box && box.width > 0 && resize(v / box.width, proportional ? v / box.width : 1)}
            />
            <NumberField
              deferred
              disabled={!box}
              readOnly={!!grey.size}
              label="H"
              unit="mm"
              min={0.01}
              value={box ? mm(box.height) : undefined}
              onChange={(v) => v !== undefined && box && box.height > 0 && resize(proportional ? v / box.height : 1, v / box.height)}
            />
            {withParts && <NumberField disabled={tall === null} readOnly label="Tall" unit="mm" value={tall === null ? undefined : mm(tall)} onChange={() => undefined} />}
            <button type="button" className="ratio" aria-pressed={proportional} disabled={!!grey.size} title={grey.size ?? "Keep proportions: when the width or the height is typed, the other follows"} onClick={() => setProportional(!proportional)}>
              {proportional ? "W:H kept" : "W:H free"}
            </button>
          </span>
          <span className="tool-number" title={grey.size ?? undefined}>
            <NumberField label="Scale by" unit="%" min={0.1} value={percent} onChange={(v) => v !== undefined && setPercent(v)} />
            <button type="button" disabled={!box || percent === 100 || !!grey.size} onClick={() => resize(percent / 100, percent / 100)}>
              Scale
            </button>
          </span>
          <OffsetButton offset={offset} off={none} why={offsetRefused} />
        </div>
      </div>
    </div>
  );
}

/**
 * Offset, beside Scale: a button that opens a small form, the distance and which way, for new shapes outside or inside the
 * selected ones. The originals stay. Greyed with why for a selection that holds a line.
 */
function OffsetButton({ offset, off, why }: { offset: (distance: number) => void; off: boolean; why: string | null }) {
  const [open, setOpen] = useState(false);
  const [distance, setDistance] = useState(OFFSET_DEFAULT);
  const [way, setWay] = useState<OffsetWay>(OFFSET_WAY_DEFAULT);
  const inwards = way === "inwards";
  const wrap = useRef<HTMLSpanElement>(null);
  const back = () => focusSoon(() => wrap.current?.querySelector("button"));
  useDismiss(wrap, open, (byKey) => {
    setOpen(false);
    if (byKey) back();
  });
  const shut = off || !!why;
  return (
    <span className="tool-menu" ref={wrap}>
      <button
        type="button"
        className="tool"
        disabled={shut}
        aria-haspopup="dialog"
        aria-expanded={open && !shut}
        aria-label={greyedName("Offset", why)}
        title={why ?? "Offset: new shapes a distance outside or inside the selected ones. The originals stay."}
        onClick={() => setOpen(!open)}
      >
        <ToolIcon name="offset" />
      </button>
      {open && !shut && (
        <div className="offset-pop" role="dialog" aria-label="Offset">
          <NumberField label="Offset by" unit="mm" min={0.001} max={OFFSET_MOST} value={distance} help="offset" onChange={(v) => v !== undefined && setDistance(v)} />
          <div className="tabs" role="group" aria-label="Which way">
            <button type="button" aria-pressed={!inwards} title="The outline grows, holes shrink" onClick={() => setWay("outwards")}>
              Outwards
            </button>
            <button type="button" aria-pressed={inwards} title="The outline shrinks, holes grow" onClick={() => setWay("inwards")}>
              Inwards
            </button>
          </div>
          <button
            type="button"
            className="primary"
            title={`New shapes ${distance} mm ${inwards ? "inside" : "outside"} the selected ones, on the layer drawn on. The originals stay.`}
            onClick={() => {
              setOpen(false);
              back();
              offset(signedDistance(distance, way));
            }}
          >
            Offset
          </button>
        </div>
      )}
    </span>
  );
}
