// The layers of the drawing on the screen: their list beside the drawing,
// with the parts of the 3D models among them, the menu a right click on a
// shape opens, and the toolbar's "Move to layer".

import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type RefObject } from "react";
import type { Design, Layer, PlacedModel } from "../core/types";
import { emptiedSteps, partsLayer } from "../state/arrange";
import { LAYER_COLORS, LAYER_COLOR_NAMES, activeLayerOf, addLayer, changeLayer, layerColor, layerOf, layersOf, removeLayer, reorderLayers, shapesOn } from "../state/layers";
import { useApp, useDispatch } from "../state/store";
import { SyncIcon, ToolIcon } from "./icons";
import { useShapeActions } from "./shapeActions";
import { layerRowActions, selectPartActions } from "../model/partCard";
import { countedIds } from "../model/features";
import { aloneSelected, menuButtonKey, nameDoes, openKept, openOnSelect, partAsk, partCount, scrollWithin, toggled, unlayeredParts, unwrittenTitle, warningWords } from "../model/partRow";
import type { PartSaid } from "../model/partRow";
import { ADD_PART_TITLE, PartDetail, PartsFoot, useAddPart, usePartsSaid } from "./PartRow";
import { PartChecking } from "./PartLoading";
import { greyedName, partGreyed, partsIn } from "../state/arrangeParts";
import { Grip, useSortable } from "./sortable";

/**
 * Closes something that lies over the page: on a press outside it, and on
 * Escape before anything else hears of it. `close` is told whether a key did
 * it, after which the focus is put back where it came from. A press on an
 * element that matches `also` counts as inside.
 */
export function useDismiss(inside: RefObject<HTMLElement | null>, open: boolean, close: (byKey: boolean) => void, also?: string, keepOnBlur?: boolean) {
  const closeNow = useRef(close);
  closeNow.current = close;
  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      if (inside.current?.contains(e.target as Node) || (also && (e.target as Element).closest?.(also))) return;
      closeNow.current(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopImmediatePropagation();
      closeNow.current(true);
    };
    const away = () => closeNow.current(false);
    window.addEventListener("pointerdown", onDown, true);
    window.addEventListener("keydown", onKey, true);
    if (!keepOnBlur) window.addEventListener("blur", away);
    window.addEventListener("resize", away);
    return () => {
      window.removeEventListener("pointerdown", onDown, true);
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("blur", away);
      window.removeEventListener("resize", away);
    };
  }, [inside, open, also, keepOnBlur]);
}

/** Puts the keyboard's focus on an element once the page has been drawn again. */
export function focusSoon(find: () => HTMLElement | SVGElement | null | undefined) {
  requestAnimationFrame(() => find()?.focus());
}

/** The up and down arrows walk the entries of a menu. */
export function walkMenu(e: React.KeyboardEvent<HTMLElement>) {
  if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
  e.preventDefault();
  const items = [...e.currentTarget.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];
  const at = items.indexOf(document.activeElement as HTMLButtonElement);
  items[(at + (e.key === "ArrowDown" ? 1 : items.length - 1)) % items.length]?.focus();
}

/** A layer's colour, as the line its shapes are drawn with. */
function Swatch({ layer }: { layer: Layer }) {
  return <span className="layer-swatch" style={{ "--lc": layerColor(layer) } as CSSProperties} aria-hidden="true" />;
}

/** The entries that put the selected shapes on a layer: one per layer, and one for a new layer. */
function MoveToLayerItems({ design, done }: { design: Design; done: () => void }) {
  const { moveTo, moveToNew, selectedOn } = useShapeActions(design);
  return (
    <>
      <span className="menu-heading" id="move-to-layer">
        Move to layer
      </span>
      <div className="menu-group" role="group" aria-labelledby="move-to-layer">
        {/* A part's layer holds its part's shapes and nothing else. */}
        {layersOf(design).filter((layer) => !partsLayer(design, layer.id)).map((layer) => {
          const here = selectedOn.size === 1 && selectedOn.has(layer.id);
          const off = layer.hidden ? "hidden" : layer.locked ? "locked" : "";
          return (
            <button
              key={layer.id}
              type="button"
              role="menuitemradio"
              aria-checked={here}
              disabled={here || off !== ""}
              title={off ? `This layer is ${off}` : undefined}
              onClick={() => {
                moveTo(layer.id);
                done();
              }}
            >
              <Swatch layer={layer} />
              <span className="name">{layer.name}</span>
              {off && <ToolIcon name={layer.hidden ? "eyeOff" : "lock"} />}
            </button>
          );
        })}
      </div>
      <button
        type="button"
        role="menuitem"
        onClick={() => {
          moveToNew();
          done();
        }}
      >
        <ToolIcon name="plus" />
        New layer
      </button>
    </>
  );
}

/** The toolbar's button that puts the selected shapes on another layer. */
export function MoveToLayerButton({ design }: { design: Design }) {
  const { selection, selectedParts } = useApp();
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLSpanElement>(null);
  const back = () => focusSoon(() => wrap.current?.querySelector("button"));
  useDismiss(wrap, open, (byKey) => {
    setOpen(false);
    if (byKey) back();
  });
  const none = selection.length === 0;
  // With parts alone selected there is nothing to move: a part stays on its own layer. With drawn shapes beside them, those move.
  const title = (none && partsIn(design, selectedParts).length > 0 && partGreyed(0, selectedParts.length).toLayer) || "Move to layer";
  return (
    <span className="tool-menu" ref={wrap}>
      <button type="button" className="tool" disabled={none} aria-haspopup="menu" aria-expanded={open} aria-label="Move to layer" title={title} onClick={() => setOpen(!open)}>
        <ToolIcon name="toLayer" />
      </button>
      {open && !none && (
        <div className="menu-items layer-menu" role="menu" onKeyDown={walkMenu}>
          <MoveToLayerItems
            design={design}
            done={() => {
              setOpen(false);
              back();
            }}
          />
        </div>
      )}
    </span>
  );
}

/**
 * The menu a right click on the drawing opens, at `x`, `y` of the window.
 * While the drawing is edited it acts on the selection; otherwise it only
 * selects the shapes of the layer of the shape `region` that was clicked.
 */
export function ShapeMenu({ design, x, y, region, close }: { design: Design; x: number; y: number; region: number; close: () => void }) {
  const { arranging } = useApp();
  const { none, count, refused, remove, duplicate, selectLayer } = useShapeActions(design);
  const menu = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState({ x, y });
  // Closed by a key or by choosing, the focus goes to the shape the menu was opened on.
  const done = () => {
    close();
    focusSoon(() => document.querySelector<SVGElement>(`.on-stock [data-region="${region}"]`));
  };
  useDismiss(menu, true, (byKey) => (byKey ? done() : close()));

  // Kept inside the window, and the keyboard starts on its first entry.
  useLayoutEffect(() => {
    const box = menu.current?.getBoundingClientRect();
    if (!box) return;
    setAt({ x: Math.max(4, Math.min(x, window.innerWidth - box.width - 4)), y: Math.max(4, Math.min(y, window.innerHeight - box.height - 4)) });
    menu.current?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
  }, [x, y]);

  const shape = design.regions.find((r) => r.id === region);
  const layer = layersOf(design).find((l) => l.id === (shape ? layerOf(shape) : -1));
  const then = (act: () => void) => () => {
    done();
    act();
  };
  return (
    <div ref={menu} className="menu-items context-menu layer-menu" role="menu" aria-label={arranging ? `What to do with ${count}` : "Layer"} style={{ left: at.x, top: at.y }} onKeyDown={walkMenu} onContextMenu={(e) => e.preventDefault()}>
      {/* A part stays on its own layer: drawn shapes alone are put on another. */}
      {arranging && !none && <MoveToLayerItems design={design} done={done} />}
      {arranging && !none && <hr />}
      {layer && (
        <button type="button" role="menuitem" onClick={then(() => selectLayer(layer.id))}>
          Select all on “{layer.name}”
        </button>
      )}
      {arranging && (
        <>
          <button type="button" role="menuitem" onClick={then(duplicate)}>
            Copy beside
          </button>
          <button type="button" role="menuitem" className="danger" disabled={refused !== null} title={refused ?? undefined} aria-label={greyedName("Delete", refused)} onClick={then(remove)}>
            Delete
          </button>
        </>
      )}
    </div>
  );
}

const OPEN_KEY = "inlay.layersOpen";
const PLACE_KEY = "inlay.layersAt";

/** Where the list was dragged to, from the top left of the drawing's area, px. */
function readPlace(): { x: number; y: number } | null {
  try {
    const kept = JSON.parse(localStorage.getItem(PLACE_KEY) ?? "null");
    return kept && Number.isFinite(kept.x) && Number.isFinite(kept.y) ? { x: kept.x, y: kept.y } : null;
  } catch {
    return null;
  }
}

/** The colours a layer's lines can take. Escape and a press elsewhere put them away. */
function ColorChoices({ layer, pick, close }: { layer: Layer; pick: (color: string) => void; close: (byKey: boolean) => void }) {
  const choices = useRef<HTMLDivElement>(null);
  useDismiss(choices, true, close, ".swatch-button");
  return (
    <div ref={choices} className="layer-colors" role="radiogroup" aria-label={`Colour of ${layer.name}`}>
      {LAYER_COLORS.map((color, k) => (
        <button key={color} type="button" role="radio" aria-checked={layerColor(layer) === color} aria-label={LAYER_COLOR_NAMES[k]} title={LAYER_COLOR_NAMES[k]} style={{ "--lc": color } as CSSProperties} onClick={() => pick(color)} />
      ))}
    </div>
  );
}

/**
 * The heading's "+": a part is added whenever, and while the drawing is edited a new layer too, from a small menu. A new layer is
 * named at once, where the focus goes.
 */
function AddButton({ arranging, newLayer }: { arranging: boolean; newLayer: () => void }) {
  const addPart = useAddPart();
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLSpanElement>(null);
  const back = () => focusSoon(() => wrap.current?.querySelector("button"));
  useDismiss(wrap, open && arranging, (byKey) => {
    setOpen(false);
    if (byKey) back();
  });
  // Editing ended with the menu open: it is closed when editing comes again.
  if (!arranging && open) setOpen(false);
  // The keyboard is in the menu as it opens, before anything else can take a key: not a frame later.
  useLayoutEffect(() => {
    if (open) wrap.current?.querySelector<HTMLElement>("[role=menuitem]")?.focus();
  }, [open]);
  const items = () => [...(wrap.current?.querySelectorAll<HTMLElement>("[role=menuitem]") ?? [])];
  if (!arranging) {
    return (
      <button type="button" className="tool" onClick={addPart} aria-label="Add a part" title={`Add a part: ${ADD_PART_TITLE}`}>
        <ToolIcon name="plus" />
      </button>
    );
  }
  return (
    <span className="tool-menu layers-add" ref={wrap}>
      <button
        type="button"
        className="tool"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label="Add"
        title="New layer, or a part"
        onClick={() => setOpen(!open)}
        // While the menu is open, the arrows go into it or stay here: never to the drawing, which would nudge the selection.
        onKeyDown={(e) => {
          const does = menuButtonKey(e.key, open);
          if (!does) return;
          e.preventDefault();
          e.stopPropagation();
          if (does === "first") items()[0]?.focus();
          else if (does === "last") items().at(-1)?.focus();
        }}
      >
        <ToolIcon name="plus" />
      </button>
      {open && (
        // Not the heading's: a press here does not drag the list.
        <div
          className="menu-items"
          role="menu"
          aria-label="Add"
          onKeyDown={(e) => {
            walkMenu(e);
            if (e.key.startsWith("Arrow")) e.stopPropagation();
          }}
          onPointerDown={(e) => e.stopPropagation()}
        >
          <button
            type="button"
            role="menuitem"
            title="New layer, above the one that is drawn on"
            onClick={() => {
              setOpen(false);
              newLayer();
            }}
          >
            New layer
          </button>
          <button
            type="button"
            role="menuitem"
            title={ADD_PART_TITLE}
            onClick={() => {
              setOpen(false);
              back();
              void addPart();
            }}
          >
            Add a part…
          </button>
        </div>
      )}
    </span>
  );
}

/** A small dot of the warning colour, where a part has something to say: a closed row's, and the folded list's. */
function WarnDot({ count, words, hint }: { count: number; words: string; hint: string }) {
  if (count === 0) return null;
  return <span className="warn-dot" role="img" aria-label={words} title={`${words}: ${hint}`} />;
}

/** The chevron before a part's row, which opens what is said of the part under it, or closes it. */
function PartOpener({ model, open, toggle }: { model: PlacedModel; open: boolean; toggle: () => void }) {
  return (
    <button type="button" className="tool part-opener" aria-expanded={open} aria-controls={`part-detail-${model.id}`} aria-label={`${open ? "Fold" : "Show"} what is said of ${model.name}`} title={open ? "Fold what is said of the part" : "Show what is said of the part"} onClick={toggle}>
      <SyncIcon name={open ? "open" : "closed"} />
    </button>
  );
}

function readOpen(): boolean | null {
  try {
    const kept = localStorage.getItem(OPEN_KEY);
    return kept === null ? null : kept === "1";
  } catch {
    return null;
  }
}

/**
 * The list of layers, over a corner of the drawing: which are shown, which
 * are locked, which is drawn on, and what the selection is on. While the
 * drawing is edited they are also added, named, coloured, put in another
 * order and deleted here. Folded away it is one button. It is dragged by
 * its heading to where it is not in the way; a double click on the heading
 * puts it back in the corner.
 *
 * A part's row opens on what is said of the part: by its chevron, and by
 * itself when the part comes to be the one selected. The state of the stock
 * is said once, at the foot, where the drawing has parts.
 */
export function LayersPanel({ design }: { design: Design }) {
  const { project, arranging, activeLayer, activeStepId, selection, selectedParts } = useApp();
  const dispatch = useDispatch();
  const { moveTo, selectLayer, selectedOn } = useShapeActions(design);
  const layers = layersOf(design);
  // Open by itself once there is more than one layer; after that as it was left.
  const [chosen, setChosen] = useState<boolean | null>(readOpen);
  const open = chosen ?? layers.length > 1;
  const [renaming, setRenaming] = useState<number | null>(null);
  const [colouring, setColouring] = useState<number | null>(null);
  const [place, setPlace] = useState(readPlace);
  const panel = useRef<HTMLElement>(null);
  const drag = useRef<{ x: number; y: number; left: number; top: number } | null>(null);
  // The name of a layer's line, for the focus to come back to; and whether a rename ended by a key.
  const nameOf = (id: number) => panel.current?.querySelector<HTMLElement>(`li[data-layer="${id}"] .layer-name`);
  const byKey = useRef(false);

  // What is said of the parts, and which parts' rows are open: those opened by hand, and the part selected alone once it is.
  const parts = usePartsSaid(design);
  const [openParts, setOpenParts] = useState<ReadonlySet<number>>(() => new Set());
  const alone = aloneSelected(arranging, selectedParts);
  const [wasAlone, setWasAlone] = useState<number | null>(null);
  // The row of a part that has just come to be the one selected opens, and is brought into view.
  const [showing, setShowing] = useState<number | null>(null);
  if (alone !== wasAlone) {
    setWasAlone(alone);
    setOpenParts(openOnSelect(openParts, alone, wasAlone));
    if (alone !== null) setShowing(alone);
  }
  const opened = openKept(openParts, design.models ?? []);
  // A part another view asks to be shown: the list unfolds, and its row opens and is brought into view.
  // It opens the list for now: the owner's choice of folded or not, kept for next time, is left as it is.
  const asked = useSyncExternalStore(partAsk.hear, partAsk.looks);
  const models = design.models ?? [];
  useEffect(() => {
    const id = partAsk.take((one) => models.some((model) => model.id === one));
    if (id === null) return;
    setChosen(true);
    setOpenParts((now) => (now.has(id) ? now : new Set([...now, id])));
    setShowing(id);
    // Taken as it is asked for, or as the list is first drawn; the parts are read then.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [asked]);
  // Brought into view within the list, which scrolls; the page does not.
  useEffect(() => {
    if (showing === null) return;
    const list = panel.current?.querySelector("ul");
    const row = list?.querySelector(`li[data-part="${showing}"]`);
    if (list && row) {
      const to = scrollWithin(row.getBoundingClientRect(), list.getBoundingClientRect(), list.scrollTop);
      if (to !== null) list.scrollTop = to;
    }
    setShowing(null);
  }, [showing, open]);

  const keepPlace = (to: { x: number; y: number } | null) => {
    setPlace(to);
    try {
      if (to) localStorage.setItem(PLACE_KEY, JSON.stringify(to));
      else localStorage.removeItem(PLACE_KEY);
    } catch {
      // Not kept: it is back in the corner next time.
    }
  };
  const onGrab = (e: React.PointerEvent<HTMLElement>) => {
    if (e.button !== 0 || (e.target as Element).closest("button") || !panel.current) return;
    drag.current = { x: e.clientX, y: e.clientY, left: panel.current.offsetLeft, top: panel.current.offsetTop };
    e.currentTarget.setPointerCapture(e.pointerId);
  };
  const onDrag = (e: React.PointerEvent<HTMLElement>) => {
    const from = drag.current;
    const area = panel.current?.offsetParent;
    if (!from || !panel.current || !area) return;
    // Kept within the drawing's area.
    const x = Math.max(0, Math.min(from.left + e.clientX - from.x, area.clientWidth - panel.current.offsetWidth));
    const y = Math.max(0, Math.min(from.top + e.clientY - from.y, area.clientHeight - 36));
    setPlace({ x, y });
  };
  const onDrop = () => {
    if (drag.current && place) keepPlace(place);
    drag.current = null;
  };

  const setOpen = (to: boolean) => {
    setChosen(to);
    try {
      localStorage.setItem(OPEN_KEY, to ? "1" : "0");
    } catch {
      // Not kept: it opens as it does by itself next time.
    }
  };
  // A change that changes nothing is no step to undo.
  const edit = (update: (d: Design) => Design, layer?: number) =>
    dispatch({
      type: "editDrawing",
      layer,
      update: (p) => {
        const design = p.design && update(p.design);
        return design && design !== p.design ? { ...p, design } : p;
      },
    });
  const sortable = useSortable(layers.length, (from, to) => edit((d) => reorderLayers(d, from, to)));
  const active = activeLayerOf(design, activeLayer);

  if (!open) {
    return (
      <button type="button" className="layers-fold" onClick={() => setOpen(true)} title="Show the drawing's layers">
        <ToolIcon name="layers" />
        Layers
        <span className="count">{layers.length}</span>
        <WarnDot count={parts.fold.count} words={parts.fold.words} hint="show the layers to see them" />
      </button>
    );
  }

  const add = () => {
    const made = addLayer(design, active.id);
    edit((d) => addLayer(d, active.id).design, made.id);
    setRenaming(made.id);
  };
  // A part's layer goes only with its part, and the last layer of drawn shapes stays.
  const drawnLayers = layers.filter((layer) => !partsLayer(design, layer.id)).length;
  const remove = (layer: Layer) => {
    if (partsLayer(design, layer.id)) return;
    const ids = shapesOn(design, layer.id);
    if (ids.length > 0) {
      const emptied = emptiedSteps(project, ids);
      const gone = emptied.length > 0 ? ` ${emptied.map((n) => `"${n}"`).join(" and ")} will be removed with them.` : "";
      if (!confirm(`Delete the layer "${layer.name}" with its ${ids.length} shape${ids.length === 1 ? "" : "s"}?${gone}`)) return;
    }
    dispatch({ type: "editDrawing", update: (p) => removeLayer(p, layer.id) });
  };

  // A part whose shapes were never written has no layer: it has a row of its own, under the layers.
  const unlayered = unlayeredParts(design);
  const does = nameDoes(arranging, activeStepId);
  const saidOf = (model: PlacedModel): PartSaid | undefined => parts.said.get(model.id);
  const toggle = (model: PlacedModel) => setOpenParts(toggled(opened, model.id));
  /**
   * A part's name. While the drawing is edited a click selects the part, and Shift adds it; otherwise, with no step open, a click
   * edits the drawing with the part selected. With a step open it is only its name.
   */
  const partName = (model: PlacedModel, hidden: boolean) =>
    does === "select" ? (
      <button
        type="button"
        className="layer-name part-name"
        aria-pressed={selectedParts.includes(model.id)}
        title={hidden ? `${model.name}: hidden. Click to show and select it.` : `${model.name}: click to select the part; Shift-click adds it; double-click selects it alone`}
        onClick={(e) => selectPartActions(design, model.id, { edit: false, add: e.shiftKey }).forEach(dispatch)}
      >
        <ToolIcon name="part" />
        {model.name}
      </button>
    ) : does === "edit" ? (
      <button
        type="button"
        className="layer-name part-name"
        title={hidden ? `${model.name}: hidden. Click to show it, and edit the drawing with it selected.` : `${model.name}: click to edit the drawing with the part selected`}
        onClick={() => selectPartActions(design, model.id).forEach(dispatch)}
      >
        <ToolIcon name="part" />
        {model.name}
      </button>
    ) : (
      <span className="layer-name part-name" title={`${model.name}: a part, its shapes written from its STEP file`}>
        <ToolIcon name="part" />
        {model.name}
      </span>
    );
  /** What is said of a part under its row, while the row is open. */
  const detail = (model: PlacedModel) => {
    const said = saidOf(model);
    return said && opened.has(model.id) ? <PartDetail model={model} said={said} /> : null;
  };
  /** The dot of a closed row whose part has warnings. */
  const dot = (model: PlacedModel) => {
    const count = saidOf(model)?.warnings ?? 0;
    return opened.has(model.id) ? null : <WarnDot count={count} words={warningWords(count)} hint="open the row to see them" />;
  };

  return (
    <section
      ref={panel}
      className={`layers${layers.length < 2 ? " single" : ""}`}
      aria-label="Layers"
      // Where it was dragged to, but never out of sight when the window has got smaller since.
      style={place ? { left: `min(${place.x}px, 100% - 80px)`, top: `min(${place.y}px, 100% - 40px)`, maxHeight: `calc(100% - min(${place.y}px, 100% - 40px))` } : undefined}
    >
      <header onPointerDown={onGrab} onPointerMove={onDrag} onPointerUp={onDrop} onPointerCancel={onDrop} onDoubleClick={(e) => !(e.target as Element).closest("button") && keepPlace(null)} title="Drag to move the list; double-click to put it back in the corner">
        <ToolIcon name="layers" />
        <h3>Layers</h3>
        <AddButton arranging={arranging} newLayer={add} />
        <button type="button" className="tool" onClick={() => setOpen(false)} aria-label="Fold the layers away" title="Fold away">
          <ToolIcon name="close" />
        </button>
      </header>
      <ul>
        {layers.map((layer, i) => {
          // A part's plain edges are not listed or counted: they show only while a chamfer is open.
          const ids = countedIds(design, shapesOn(design, layer.id));
          const holds = selectedOn.has(layer.id);
          // The selection can come here when some of it is elsewhere and the layer takes shapes.
          const part = partsLayer(design, layer.id);
          const takes = arranging && !part && selection.length > 0 && !layer.hidden && !layer.locked && !(holds && selectedOn.size === 1);
          // A part's row selects the part while the drawing is edited, and its shapes while shapes are picked.
          const canSelect = ids.length > 0 && !layer.hidden && !(arranging && layer.locked && !part) && activeStepId === null;
          const model = part ? design.models?.find((one) => one.id === layer.model) : undefined;
          // While a part's shapes are being written its count says so, in its place.
          const count = partCount(ids.length, model ? (saidOf(model)?.writing ?? false) : false);
          const shapes = `${ids.length} shape${ids.length === 1 ? "" : "s"}`;
          return (
            <li key={layer.id} data-layer={layer.id} data-part={model?.id} className={`${arranging && layer.id === active.id ? "active" : ""}${layer.hidden ? " hidden" : ""}`} {...(arranging ? sortable.row(i) : {})}>
              <div
                className="layer-row"
                // Two clicks on a row select what it holds; not on its buttons, whose clicks are their own, but for the name's.
                onDoubleClick={(e) => {
                  if ((e.target as Element).closest("button:not(.layer-name), input")) return;
                  layerRowActions(design, layer.id, { arranging, activeStepId }).forEach(dispatch);
                }}
              >
                {arranging && <Grip {...sortable.grip(i, layer.name)} />}
                {model ? <PartOpener model={model} open={opened.has(model.id)} toggle={() => toggle(model)} /> : models.length > 0 && <span className="part-opener-gap" aria-hidden="true" />}
                {arranging && layers.length > 1 ? (
                  <button type="button" className="swatch-button" aria-expanded={colouring === layer.id} aria-label={`Colour of ${layer.name}`} title="Line colour" onClick={() => setColouring(colouring === layer.id ? null : layer.id)}>
                    <Swatch layer={layer} />
                  </button>
                ) : (
                  <Swatch layer={layer} />
                )}
                {renaming === layer.id ? (
                  <input
                    className="layer-name"
                    aria-label="Layer name"
                    defaultValue={layer.name}
                    autoFocus
                    onFocus={(e) => e.currentTarget.select()}
                    onBlur={(e) => {
                      const name = e.currentTarget.value;
                      setRenaming(null);
                      edit((d) => changeLayer(d, layer.id, { name }));
                      // Ended by a key, the focus stays on the layer's name.
                      if (byKey.current) focusSoon(() => nameOf(layer.id));
                      byKey.current = false;
                    }}
                    onKeyDown={(e) => {
                      if (e.key !== "Enter" && e.key !== "Escape") return;
                      e.stopPropagation();
                      if (e.key === "Escape") e.currentTarget.value = layer.name;
                      byKey.current = true;
                      e.currentTarget.blur();
                    }}
                  />
                ) : arranging && !part ? (
                  <button
                    type="button"
                    className="layer-name"
                    aria-pressed={layer.id === active.id}
                    title={`${layer.name}: ${layer.id === active.id ? "new shapes go on this layer" : "click to draw on this layer"}; double-click to select its shapes; F2 renames it`}
                    onClick={() => dispatch({ type: "setActiveLayer", id: layer.id })}
                    onKeyDown={(e) => e.key === "F2" && setRenaming(layer.id)}
                  >
                    {layer.name}
                  </button>
                ) : model ? (
                  partName(model, !!layer.hidden)
                ) : (
                  <span className="layer-name" title={canSelect ? `${layer.name}: double-click to select its shapes` : layer.name}>
                    {layer.name}
                  </span>
                )}
                {model && dot(model)}
                {takes && (
                  <button
                    type="button"
                    className="tool"
                    onClick={() => {
                      moveTo(layer.id);
                      // The button goes with the move; the focus stays on the line.
                      focusSoon(() => nameOf(layer.id));
                    }}
                    aria-label={`Move the selection to ${layer.name}`} title="Move the selection to this layer">
                    <ToolIcon name="toLayer" />
                  </button>
                )}
                {arranging && model ? (
                  <span className="layer-count" title={count.text === "…" ? count.words : `The part's ${shapes}`}>{count.text}</span>
                ) : (
                  <button type="button" className={`layer-count${holds ? " holds" : ""}`} disabled={!canSelect} onClick={() => selectLayer(layer.id)} aria-label={`${count.text === "…" ? `${count.words} ` : ""}${shapes} on ${model ? model.name : layer.name}${holds ? ", some selected" : ""}. Select them.`} title={count.text === "…" ? count.words : canSelect ? `Select the ${shapes} on this layer` : shapes}>
                    {count.text}
                  </button>
                )}
                {arranging && !part && renaming !== layer.id && (
                  <button type="button" className="tool" onClick={() => setRenaming(layer.id)} aria-label={`Rename ${layer.name}`} title="Rename (F2)">
                    <ToolIcon name="rename" />
                  </button>
                )}
                {arranging && !part && (
                  <button type="button" className="tool" aria-pressed={!!layer.locked} onClick={() => edit((d) => changeLayer(d, layer.id, { locked: !layer.locked }))} aria-label={`${layer.locked ? "Unlock" : "Lock"} ${layer.name}`} title={layer.locked ? "Locked: its shapes cannot be changed. Click to unlock." : "Lock, so that its shapes cannot be changed"}>
                    <ToolIcon name={layer.locked ? "lock" : "unlock"} />
                  </button>
                )}
                <button type="button" className="tool" aria-pressed={!layer.hidden} onClick={() => edit((d) => changeLayer(d, layer.id, { hidden: !layer.hidden }))} aria-label={`${layer.hidden ? "Show" : "Hide"} ${layer.name}`} title={layer.hidden ? "Hidden. Click to show." : "Hide"}>
                  <ToolIcon name={layer.hidden ? "eyeOff" : "eye"} />
                </button>
                {arranging && !part && drawnLayers > 1 && (
                  <button type="button" className="tool danger quiet" onClick={() => remove(layer)} aria-label={`Delete ${layer.name}`} title="Delete the layer and its shapes">
                    <ToolIcon name="remove" />
                  </button>
                )}
              </div>
              {arranging && colouring === layer.id && (
                <ColorChoices
                  layer={layer}
                  pick={(color) => {
                    edit((d) => changeLayer(d, layer.id, { color }));
                    setColouring(null);
                    focusSoon(() => panel.current?.querySelector<HTMLElement>(`li[data-layer="${layer.id}"] .swatch-button`));
                  }}
                  close={(key) => {
                    setColouring(null);
                    if (key) focusSoon(() => panel.current?.querySelector<HTMLElement>(`li[data-layer="${layer.id}"] .swatch-button`));
                  }}
                />
              )}
              {model && <PartChecking model={model} />}
              {model && detail(model)}
            </li>
          );
        })}
        {unlayered.map((model) => (
          <li key={`part-${model.id}`} data-part={model.id}>
            <div className="layer-row">
              <PartOpener model={model} open={opened.has(model.id)} toggle={() => toggle(model)} />
              <span className="part-opener-gap" aria-hidden="true" />
              {partName(model, false)}
              {dot(model)}
              <span className="layer-count" title={saidOf(model)?.writing ? "Writing shapes…" : unwrittenTitle(does)}>
                {partCount(0, saidOf(model)?.writing ?? false).text}
              </span>
            </div>
            <PartChecking model={model} />
            {detail(model)}
          </li>
        ))}
      </ul>
      {models.length > 0 && <PartsFoot stock={parts.stock} busy={parts.busy} workOut={() => void parts.workOut()} />}
    </section>
  );
}
