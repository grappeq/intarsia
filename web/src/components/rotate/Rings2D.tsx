// The handles of the Rotate mode in the flat drawing: the ring about Z as a circle, those about X and Y as lines, each with its
// round handle; the reference point's dot; and while a handle is dragged, its sector and label.

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Design } from "../../core/types";
import { placeHandles, type Rect } from "../../model/handlePlaces";
import { degreesLabel, radiusOf } from "../../model/rotateSums";
import { handleAt, ringFrame, type Spot } from "../../model/turnAngles";
import type { Axis, V3 } from "../../model/turnRings";
import { dragKey, dragRing, type RingDrag } from "../../state/rotateTurns";
import { blockersOf, clearReadout, watchRoom } from "./room";
import type { Rotate } from "./useRotate";
import "./rotate.css";

/** The handle's disc, the reach of the pointer round it and the least radius of a ring, in pixels of the screen. */
const DISC = 10;
const REACH = 15;
const LEAST = 56;
const AXES: Axis[] = ["x", "y", "z"];
/** The drawing is seen from above. */
const EYE: V3 = [0, 0, 1];
/** Before the page has been measured, as on a server, there is room everywhere. */
const OPEN: { inside: Rect; blocked: Rect[] } = { inside: [-1e9, -1e9, 1e9, 1e9], blocked: [] };

interface Props {
  design: Design;
  rotate: Rotate;
  /** How many millimetres of the picture one pixel of the screen shows. */
  pixel: number;
  /** The stock's height, mm: the picture's Y runs down from it. */
  height: number;
  toPicture: (clientX: number, clientY: number) => [number, number] | null;
}

export function Rings2D({ design, rotate, pixel, height, toPicture }: Props) {
  const drag = useRef<{ ring: RingDrag; pointer: number; radius: number } | null>(null);
  const group = useRef<SVGGElement>(null);
  const [room, setRoom] = useState(OPEN);
  const [, again] = useState(0);
  const { turned, preview, on, sitting, off } = rotate;
  const shown = on && !sitting && !!turned && !off && pixel > 0 && !(preview && preview.axis === null);

  // What is seen of the drawing and what floats over it, in the picture's own millimetres.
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
  useEffect(() => (on ? watchRoom(group.current?.ownerSVGElement?.parentElement, () => again((n) => n + 1)) : undefined), [on]);
  useLayoutEffect(() => {
    const handles = group.current;
    clearReadout(handles);
    return () => handles?.ownerSVGElement?.parentElement?.querySelector(".canvas-readout")?.classList.remove("under-handle");
  });
  // Gone from the page with a handle held: no release will come.
  useEffect(() => () => drag.current?.ring.cancel(), []);

  if (!shown) return <g ref={group} />;
  const [px, py] = turned.pivot;
  const radius = Math.max(radiusOf(design, turned.shapes, turned.parts), LEAST * pixel);
  const picture = (r: number, x: number, y: number): [number, number] => [px + r * x, height - (py + r * y)];
  const axes: Axis[] = preview ? [preview.axis!] : turned.part ? AXES : ["z"];
  const places = preview
    ? ({ [preview.axis!]: { degrees: preview.from + preview.degrees, radius: drag.current?.radius ?? radius } } as Record<Axis, { degrees: number; radius: number }>)
    : placeHandles({
        axes,
        prefer: rotate.slid,
        radius,
        dot: picture(0, 0, 0),
        spot: (axis, degrees, r) => {
          const { point } = handleAt(ringFrame(axis, EYE), degrees);
          return picture(r, point[0], point[1]);
        },
        inside: room.inside,
        blocked: room.blocked,
        reach: REACH * pixel,
      });

  const take = (axis: Axis, e: React.PointerEvent<SVGGElement>) => {
    e.stopPropagation();
    e.preventDefault();
    // A number still being typed is taken first, as by any press elsewhere; its own turn then goes before this one.
    (document.activeElement as HTMLElement | null)?.blur?.();
    const host = rotate.turnHost();
    const pointer = toPicture(e.clientX, e.clientY);
    if (e.button !== 0 || drag.current || !host || !pointer) return;
    const project = (p: V3): Spot => [p[0], height - p[1]];
    const onKey = dragKey(() => drag.current?.ring.cancel());
    const { degrees, radius: r } = places[axis];
    const ring = dragRing(host, turned, {
      axis,
      frame: ringFrame(axis, EYE),
      radius: r,
      from: degrees,
      toEye: EYE,
      pointer,
      sight: { project, ray: ([x, y]) => ({ origin: [x, height - y, 1e6], direction: [0, 0, -1] }) },
      ended: () => {
        window.removeEventListener("keydown", onKey, true);
        drag.current = null;
      },
    });
    if (!ring) return;
    window.addEventListener("keydown", onKey, true);
    drag.current = { ring, pointer: e.pointerId, radius: r };
    e.currentTarget.setPointerCapture(e.pointerId);
  };
  const end = (e: React.PointerEvent, how: "release" | "cancel") => {
    e.stopPropagation();
    if (drag.current?.pointer === e.pointerId) drag.current.ring[how]();
  };

  return (
    <g className="rotate-rings" ref={group}>
      {preview?.axis === "z" && preview.degrees !== 0 && (() => {
        const frame = ringFrame("z", EYE);
        const [a, b] = [preview.from, preview.from + preview.degrees].map((d) => handleAt(frame, d).point);
        const { radius: r } = places.z;
        const [ax, ay] = picture(r, a[0], a[1]);
        const [bx, by] = picture(r, b[0], b[1]);
        const large = Math.abs(preview.degrees) % 360 > 180 ? 1 : 0;
        // Anticlockwise on the stock is the picture's sweep 0.
        const sweep = preview.degrees > 0 ? 0 : 1;
        return <path className="rotate-sector z" d={`M${px} ${height - py}L${ax} ${ay}A${r} ${r} 0 ${large} ${sweep} ${bx} ${by}Z`} />;
      })()}
      {axes.map((axis) => {
        const { degrees, radius: size } = places[axis];
        const { point, tangent } = handleAt(ringFrame(axis, EYE), degrees);
        const [x, y] = picture(size, point[0], point[1]);
        // The label of the turn lies up and to the right of the handle, or on the side there is room for.
        const [tx, ty] = [x + 66 * pixel > room.inside[2] ? -36 : 36, y - 34 * pixel < room.inside[1] ? 22 : -22];
        const way = Math.hypot(tangent[0], tangent[1]) < 0.05 ? (axis === "x" ? [0, -1] : [1, 0]) : [tangent[0], -tangent[1]];
        const turn = (Math.atan2(way[1], way[0]) * 180) / Math.PI;
        const r = DISC * pixel;
        const name = `Turn about ${axis.toUpperCase()}`;
        return (
          <g key={axis} className={axis}>
            {axis === "z" ? (
              <circle className={`rotate-ring${preview ? " hot" : ""}`} cx={px} cy={height - py} r={size} />
            ) : (
              <line
                className={`rotate-ring${preview ? " hot" : ""}`}
                {...(axis === "x" ? { x1: px, x2: px, y1: height - py - size, y2: height - py + size } : { x1: px - size, x2: px + size, y1: height - py, y2: height - py })}
              />
            )}
            <g
              className={`rotate-handle${preview ? " hot" : ""}`}
              role="button"
              aria-label={name}
              data-axis={axis}
              transform={`translate(${x} ${y})`}
              onPointerDown={(e) => take(axis, e)}
              onPointerMove={(e) => {
                e.stopPropagation();
                const now = drag.current;
                const pointer = toPicture(e.clientX, e.clientY);
                if (now && now.pointer === e.pointerId && pointer) now.ring.move(pointer, { shift: e.shiftKey, ctrl: e.ctrlKey || e.metaKey });
              }}
              onPointerUp={(e) => end(e, "release")}
              onPointerCancel={(e) => end(e, "cancel")}
              onLostPointerCapture={(e) => end(e, "cancel")}
              onClick={(e) => e.stopPropagation()}
              onDoubleClick={(e) => e.stopPropagation()}
              onContextMenu={(e) => {
                e.preventDefault();
                e.stopPropagation();
              }}
            >
              <title>{name}</title>
              <circle className="hit" r={REACH * pixel} />
              <circle className="disc" r={r} />
              <path className="arrow" transform={`rotate(${turn})`} d={`M${0.15 * r} ${-0.45 * r}L${0.75 * r} 0L${0.15 * r} ${0.45 * r}ZM${-0.15 * r} ${-0.45 * r}L${-0.75 * r} 0L${-0.15 * r} ${0.45 * r}Z`} />
            </g>
            {preview && preview.degrees !== 0 && (
              <g className="rotate-tag" transform={`translate(${x + tx * pixel} ${y + ty * pixel})`} aria-hidden="true">
                <rect x={-26 * pixel} y={-11 * pixel} width={52 * pixel} height={22 * pixel} rx={5 * pixel} />
                <text style={{ fontSize: 13 * pixel }}>{degreesLabel(preview.degrees)}</text>
              </g>
            )}
          </g>
        );
      })}
      <circle className="rotate-dot" cx={px} cy={height - py} r={3.5 * pixel} />
    </g>
  );
}
