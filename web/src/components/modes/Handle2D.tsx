// A mode's handles in the flat drawing: the round handle with its area to hit, its double arrow and its label, the pointer that
// holds it, the dot of the reference point, and the room the drawing has for them.

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Rect } from "../../model/rect";
import type { HandleDrag, Sight } from "../../state/editMode";
import { dragHolder, keysOf } from "./drag";
import { blockersOf, clearReadout, watchRoom } from "./room";
import "./modes.css";

/** The label's least width, and the room at each side of its words, in pixels of the screen. */
const TAG = 52;
const PAD = 8;
/** How far the middle of a label of the least width stands from the handle's, across. */
const ASIDE = 36;

/** How wide a label of `words` pixels of text is, and how far its middle stands from the handle's across, so that its near edge
 * stays where that of a short one is. */
export function tagBox(words: number): { width: number; aside: number } {
  const width = Math.max(TAG, words + 2 * PAD);
  return { width, aside: ASIDE + (width - TAG) / 2 };
}

/** The handle's disc and the reach of the pointer round it, in pixels of the screen. */
const DISC = 10;
export const REACH = 15;
/** Before the page has been measured, as on a server, there is room everywhere. */
const OPEN: { inside: Rect; blocked: Rect[] } = { inside: [-1e9, -1e9, 1e9, 1e9], blocked: [] };

export type ToPicture = (clientX: number, clientY: number) => [number, number] | null;

/** What is seen of the drawing and what floats over it, in the picture's own millimetres. `group` is where the handles are drawn. */
export function useRoom(group: React.RefObject<SVGGElement | null>, toPicture: ToPicture) {
  const [room, setRoom] = useState(OPEN);
  const [, again] = useState(0);
  useLayoutEffect(() => {
    const svg = group.current?.ownerSVGElement;
    if (!svg) return;
    const rect = ([x0, y0, x1, y1]: Rect): Rect | null => {
      const [a, b] = [toPicture(x0, y0), toPicture(x1, y1)];
      return a && b ? [a[0], a[1], b[0], b[1]] : null;
    };
    const r = svg.getBoundingClientRect();
    const inside = rect([r.left, r.top, r.right, r.bottom]);
    if (!inside || r.width === 0) return;
    const next = { inside, blocked: blockersOf(svg.parentElement).map(rect).filter((one): one is Rect => one !== null) };
    if (JSON.stringify(next) !== JSON.stringify(room)) setRoom(next);
  });
  useEffect(() => watchRoom(group.current?.ownerSVGElement?.parentElement, () => again((n) => n + 1)), [group]);
  useLayoutEffect(() => {
    const handles = group.current;
    clearReadout(handles);
    return () => handles?.ownerSVGElement?.parentElement?.querySelector(".canvas-readout")?.classList.remove("under-handle");
  });
  return room;
}

/** The flat drawing's sums: the stock seen from above, its picture `height` mm high with Y running down. */
export const flatSight = (height: number): Sight => ({
  project: (p) => [p[0], height - p[1]],
  ray: ([x, y]) => ({ origin: [x, height - y, 1e6], direction: [0, 0, -1] }),
});

/** The pointer kit of the flat drawing, one drag at a time (`drag.ts`). Gone from the page with a drag held, which gets no
 * release then, it puts the drag back. */
export function useDragHolder() {
  const [holder] = useState(() => dragHolder());
  useEffect(() => () => void holder.cancel(), [holder]);
  return holder;
}

/** Makes the drag of a handle taken hold of at `pointer`, which calls `ended` if it ends by itself; null for none. */
export type StartDrag = (pointer: [number, number], ended: () => void) => HandleDrag | null;

/** The pointer on the handles of a mode: one drag at a time, held by the pointer that began it. */
export function useHandleDrag(toPicture: ToPicture) {
  const holder = useDragHolder();

  const take = (e: React.PointerEvent<SVGGElement>, start: StartDrag) => {
    e.stopPropagation();
    e.preventDefault();
    // A number still being typed is taken first, as by any press elsewhere; its own change then goes before this one.
    (document.activeElement as HTMLElement | null)?.blur?.();
    const pointer = toPicture(e.clientX, e.clientY);
    if (e.button !== 0 || !pointer) return;
    if (holder.take(e.pointerId, null, (ended) => start(pointer, ended))) e.currentTarget.setPointerCapture(e.pointerId);
  };
  const end = (e: React.PointerEvent, how: "release" | "cancel") => {
    e.stopPropagation();
    holder[how](e.pointerId);
  };

  /** What a handle listens with: `start` is what taking hold of it does. */
  return (start: StartDrag) => ({
    onPointerDown: (e: React.PointerEvent<SVGGElement>) => take(e, start),
    onPointerMove: (e: React.PointerEvent<SVGGElement>) => {
      e.stopPropagation();
      const pointer = toPicture(e.clientX, e.clientY);
      if (pointer) holder.move(e.pointerId, pointer, keysOf(e));
    },
    onPointerUp: (e: React.PointerEvent) => end(e, "release"),
    onPointerCancel: (e: React.PointerEvent) => end(e, "cancel"),
    onLostPointerCapture: (e: React.PointerEvent) => end(e, "cancel"),
    onClick: (e: React.MouseEvent) => e.stopPropagation(),
    onDoubleClick: (e: React.MouseEvent) => e.stopPropagation(),
    onContextMenu: (e: React.MouseEvent) => {
      e.preventDefault();
      e.stopPropagation();
    },
  });
}

interface HandleProps {
  name: string;
  /** Where its middle is, in the picture. */
  x: number;
  y: number;
  /** The way its two arrow heads point, in the picture. */
  way: readonly [number, number] | number[];
  /** A CSS colour. */
  color: string;
  hot: boolean;
  pixel: number;
  /** Told apart by this in the page. */
  axis: string;
  /** What it listens with (`useHandleDrag`). */
  listen: React.SVGProps<SVGGElement>;
  /** What the drag says beside the handle, up and to the right or on the side `inside` has room for; none for no label. */
  label?: string | null;
  inside: Rect;
}

export function RoundHandle({ name, x, y, way, color, hot, pixel, axis, listen, label, inside }: HandleProps) {
  // The words are measured once they are drawn; before that, and in a render to text, a guess by their length.
  const words = useRef<SVGTextElement>(null);
  const [measured, setMeasured] = useState<{ label: string; width: number } | null>(null);
  useLayoutEffect(() => {
    const long = words.current?.getComputedTextLength?.();
    if (!label || !long || !(pixel > 0)) return;
    const width = Math.ceil(long / pixel);
    if (measured?.label !== label || measured.width !== width) setMeasured({ label, width });
  });
  const box = tagBox(measured && measured.label === label ? measured.width : (label?.length ?? 0) * 7);
  // How far the label reaches from the handle's middle, and a little more.
  const reach = box.aside + box.width / 2 + 4;
  const [tx, ty] = [x + reach * pixel > inside[2] ? -box.aside : box.aside, y - 34 * pixel < inside[1] ? 22 : -22];
  const turn = (Math.atan2(way[1], way[0]) * 180) / Math.PI;
  const r = DISC * pixel;
  const style = { "--ring": color } as React.CSSProperties;
  return (
    <>
      <g className={`mode-handle${hot ? " hot" : ""}`} role="button" aria-label={name} data-axis={axis} transform={`translate(${x} ${y})`} style={style} {...listen}>
        <title>{name}</title>
        <circle className="hit" r={REACH * pixel} />
        <circle className="disc" r={r} />
        <path className="arrow" transform={`rotate(${turn})`} d={`M${0.15 * r} ${-0.45 * r}L${0.75 * r} 0L${0.15 * r} ${0.45 * r}ZM${-0.15 * r} ${-0.45 * r}L${-0.75 * r} 0L${-0.15 * r} ${0.45 * r}Z`} />
      </g>
      {label && (
        <g className="mode-tag" transform={`translate(${x + tx * pixel} ${y + ty * pixel})`} aria-hidden="true">
          <rect x={(-box.width / 2) * pixel} y={-11 * pixel} width={box.width * pixel} height={22 * pixel} rx={5 * pixel} />
          <text ref={words} style={{ fontSize: 13 * pixel }}>
            {label}
          </text>
        </g>
      )}
    </>
  );
}

/** The reference point's dot. */
export const PivotDot = ({ x, y, pixel }: { x: number; y: number; pixel: number }) => <circle className="mode-dot" cx={x} cy={y} r={3.5 * pixel} />;
