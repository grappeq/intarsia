// The squares on the selection's frame in the flat drawing, which resize it: where they lie, what a drag of one makes of the box,
// and the change it ends in. A part keeps its size, so a selection that holds one has none.

import type { Design } from "../core/types";
import { stretchOnBoard, type Placed } from "../state/arrange";
import type { Action } from "../state/store";

/** The handles of the selection's box, as fractions of the box from its left and bottom. */
const HANDLES: [number, number][] = [
  [0, 0],
  [0.5, 0],
  [1, 0],
  [1, 0.5],
  [1, 1],
  [0.5, 1],
  [0, 1],
  [0, 0.5],
];
/** Side of a handle on the screen, px. */
const HANDLE = 9;
/** The smallest a selection can be dragged to, mm. */
const SMALLEST = 0.5;

/** A handle of the selection's box pressed: `hx`, `hy` say which, as fractions of the box from its left and bottom. */
export type SquarePress = { kind: "handle"; x: number; y: number; hx: number; hy: number; box: Placed; moved: boolean };

/** Stretching by `fx`, `fy` about the point `anchor` of the box, counted from its left and bottom. */
export type ResizeGesture = { kind: "resize"; fx: number; fy: number; anchor: [number, number]; box: Placed };

export function squarePress(handle: number, box: Placed, x: number, y: number): SquarePress {
  const [hx, hy] = HANDLES[handle];
  return { kind: "handle", x, y, hx, hy, box, moved: false };
}

/** The stretch of a drag by `dx`, `dy` mm of the board: `middle` about the middle, `apart` width and height their own ways. */
export function squareGesture({ hx, hy, box }: SquarePress, dx: number, dy: number, { middle, apart }: { middle: boolean; apart: boolean }): ResizeGesture {
  // Otherwise the opposite corner or side stays put.
  const anchor: [number, number] = middle ? [0.5, 0.5] : [1 - hx, 1 - hy];
  const factor = (h: number, a: number, d: number, size: number) => (h === 0.5 || size <= 0 ? 1 : Math.max(SMALLEST / size, 1 + d / ((h - a) * size)));
  let fx = factor(hx, anchor[0], dx, box.width);
  let fy = factor(hy, anchor[1], dy, box.height);
  // A corner keeps the proportions unless they go apart.
  if (hx !== 0.5 && hy !== 0.5 && !apart) fx = fy = Math.max(fx, fy);
  return { kind: "resize", fx, fy, anchor, box };
}

/** The box as it is while it is stretched. */
export const stretchedBox = (box: Placed, { anchor, fx, fy }: ResizeGesture): Placed => ({
  x: box.x + anchor[0] * box.width * (1 - fx),
  y: box.y + anchor[1] * box.height * (1 - fy),
  width: box.width * fx,
  height: box.height * fy,
});

/** The `transform` of what is stretched, in the picture of a stock `height` mm high. */
export function stretchTransform(box: Placed, { anchor, fx, fy }: ResizeGesture, height: number): string {
  // The picture's Y axis points down; the board's points up.
  const ax = box.x + anchor[0] * box.width;
  const ay = height - (box.y + anchor[1] * box.height);
  return `translate(${ax} ${ay}) scale(${fx} ${fy}) translate(${-ax} ${-ay})`;
}

export const stretched = (selection: number[], done: ResizeGesture): Action => ({
  type: "editDrawing",
  update: (p) => (p.design ? { ...p, design: stretchOnBoard(p.design as Design, selection, done.fx, done.fy, done.anchor) } : p),
});

function handleCursor(hx: number, hy: number): string {
  if (hx === 0.5) return "ns-resize";
  if (hy === 0.5) return "ew-resize";
  return hx === hy ? "nesw-resize" : "nwse-resize";
}

function handleName(hx: number, hy: number): string {
  const side = [hy === 0 ? "bottom" : hy === 1 ? "top" : "", hx === 0 ? "left" : hx === 1 ? "right" : ""].filter(Boolean).join("-");
  return `Resize from the ${side}${hx !== 0.5 && hy !== 0.5 ? " corner" : " side"}`;
}

export function ResizeSquares({ box, pixel, height }: { box: Placed; pixel: number; height: number }) {
  return HANDLES.map(([hx, hy], i) => {
    const side = HANDLE * pixel;
    // Side handles only where the box is long enough to tell them from the corners.
    if ((hx === 0.5 && box.width < 3 * side) || (hy === 0.5 && box.height < 3 * side)) return null;
    return (
      <rect key={i} data-handle={i} className="handle" x={box.x + hx * box.width - side / 2} y={height - (box.y + hy * box.height) - side / 2} width={side} height={side} style={{ cursor: handleCursor(hx, hy) }}>
        <title>{handleName(hx, hy)}</title>
      </rect>
    );
  });
}
