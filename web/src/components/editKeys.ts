// What the mouse and the keys do while the drawing is edited, as a table:
// the panel shows it as key caps with a few words each, not as sentences.

import { MODES } from "./modes";

/** What is done with the mouse: shown as a gesture, not as a key. */
export const GESTURES = ["Click", "Double click", "Right click", "Drag", "Drag a handle", "Middle drag", "Wheel"] as const;

export interface KeyRow {
  /** The ways to do it, each a list of what is held or done together: keys by their names, the mouse by one of `GESTURES`. */
  keys: string[][];
  /** What it does, in a few words. */
  what: string;
}

export interface KeyGroup {
  title: string;
  rows: KeyRow[];
}

/**
 * The groups that are of use right now, by their titles: those of the tool
 * that is chosen, or of the mode that is on, or of what can be done with the
 * selection, or of picking shapes while nothing is chosen. Not all of them at once.
 */
export function keysFor(drawTool: string | null, selected: number, mode: string | null = null): string[] {
  // Not the view's while a line is drawn: a double click ends the line there, and does not show the whole board.
  if (drawTool === "line") return ["Draw a line"];
  if (drawTool !== null) return ["Draw a shape", "View"];
  const on = MODES.find((one) => one.name === mode);
  if (on) return [on.title, "View"];
  return selected > 0 ? ["Move and resize", "Change", "Select", "View"] : ["Select", "View"];
}

/** Moving the selection with no mode on. */
const MOVE_ROWS: KeyRow[] = [
  { keys: [["Drag"]], what: "Moves the selection" },
  { keys: [["Shift", "Drag"]], what: "Straight across or up" },
  { keys: [["← ↑ ↓ →"]], what: "By 1 mm" },
  { keys: [["Shift", "← ↑ ↓ →"]], what: "By 0.1 mm" },
];

/** Resizing it by the squares of its frame. */
const RESIZE_ROWS: KeyRow[] = [
  { keys: [["Drag a handle"]], what: "Resizes" },
  { keys: [["Shift", "Drag a handle"]], what: "Width and height apart" },
  { keys: [["Ctrl", "Drag a handle"]], what: "About the middle" },
];

export const EDIT_KEYS: KeyGroup[] = [
  {
    title: "Draw a shape",
    rows: [
      { keys: [["Drag"]], what: "Draws it" },
      { keys: [["Shift", "Drag"]], what: "Square, circle, 15° steps" },
      { keys: [["Ctrl", "Drag"]], what: "From its middle" },
      { keys: [["Esc"]], what: "Abandons it, or the tool" },
    ],
  },
  {
    title: "Draw a line",
    rows: [
      { keys: [["Click"]], what: "Next point, snapped" },
      { keys: [["Ctrl", "Click"]], what: "Without snapping" },
      { keys: [["Shift", "Click"]], what: "In steps of 15°, to points" },
      { keys: [["Enter"], ["Double click"]], what: "Ends it" },
      { keys: [["Click"]], what: "On its first point: closes it" },
      { keys: [["Backspace"]], what: "Takes a point back" },
      { keys: [["Esc"]], what: "Drops it, then the tool" },
    ],
  },
  {
    title: "Select",
    rows: [
      { keys: [["Click"]], what: "One shape" },
      { keys: [["Shift", "Click"]], what: "Adds or takes away" },
      { keys: [["Drag"]], what: "On empty stock: a box" },
      { keys: [["Ctrl", "A"]], what: "Everything" },
      { keys: [["Esc"]], what: "Nothing, or no tool" },
    ],
  },
  { title: "Move and resize", rows: [...MOVE_ROWS, ...RESIZE_ROWS] },
  {
    title: "Change",
    rows: [
      { keys: [["Delete"], ["Backspace"]], what: "Removes" },
      { keys: [["Ctrl", "D"]], what: "Copies beside" },
      ...MODES.map((mode) => ({ keys: [[mode.key.toUpperCase()]], what: `${mode.title} mode` })),
      { keys: [["Ctrl", "Z"]], what: "Undoes" },
      { keys: [["Ctrl", "Y"]], what: "Redoes" },
      { keys: [["Right click"]], what: "Layer, copy, delete" },
    ],
  },
  ...MODES.map((mode) => ({ title: mode.title, rows: mode.keys })),
  {
    title: "View",
    rows: [
      { keys: [["Wheel"]], what: "Zooms" },
      { keys: [["Middle drag"]], what: "Moves the view" },
      { keys: [["Double click"]], what: "On empty stock: all of it" },
    ],
  },
];
