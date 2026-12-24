// The handles of the Rotate mode in the flat drawing: the ring about Z as a circle, those about X and Y as lines, each with its
// round handle; the reference point's dot; and while a handle is dragged, its sector and label.

import { useRef } from "react";
import type { Design } from "../../core/types";
import { placeHandles } from "../../model/handlePlaces";
import { degreesLabel, radiusOf } from "../../model/rotateSums";
import { handleAt, ringFrame } from "../../model/turnAngles";
import type { Axis, V3 } from "../../model/turnRings";
import { dragRing } from "../../state/rotateTurns";
import { flatSight, PivotDot, REACH, RoundHandle, useHandleDrag, useRoom } from "../modes/Handle2D";
import type { FlatProps } from "../modes/mode";
import type { Rotate } from "./useRotate";
import "./rotate.css";

/** The least radius of a ring, in pixels of the screen. */
const LEAST = 56;
const AXES: Axis[] = ["x", "y", "z"];
/** The drawing is seen from above. */
const EYE: V3 = [0, 0, 1];

export function Rings2D({ design, rotate, pixel, height, toPicture }: FlatProps & { design: Design; rotate: Rotate }) {
  const group = useRef<SVGGElement>(null);
  const room = useRoom(group, toPicture);
  const listen = useHandleDrag(toPicture);
  // The radius of the ring whose handle is held, which it keeps meanwhile.
  const held = useRef<number | null>(null);
  const { turned, preview, on, sitting, off } = rotate;
  const shown = on && !sitting && !!turned && !off && pixel > 0 && !(preview && preview.axis === null);

  if (!shown) return <g ref={group} />;
  const [px, py] = turned.pivot;
  const radius = Math.max(radiusOf(design, turned.shapes, turned.parts), LEAST * pixel);
  const picture = (r: number, x: number, y: number): [number, number] => [px + r * x, height - (py + r * y)];
  const axes: Axis[] = preview ? [preview.axis!] : turned.part ? AXES : ["z"];
  const places = preview
    ? ({ [preview.axis!]: { degrees: preview.from + preview.degrees, radius: held.current ?? radius } } as Record<Axis, { degrees: number; radius: number }>)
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

  const take = (axis: Axis) =>
    listen((pointer, ended) => {
      const host = rotate.turnHost();
      if (!host) return null;
      const { degrees, radius: r } = places[axis];
      const ring = dragRing(host, turned, {
        axis,
        frame: ringFrame(axis, EYE),
        radius: r,
        from: degrees,
        toEye: EYE,
        pointer,
        sight: flatSight(height),
        ended: () => {
          held.current = null;
          ended();
        },
      });
      if (ring) held.current = r;
      return ring;
    });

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
        const way = Math.hypot(tangent[0], tangent[1]) < 0.05 ? (axis === "x" ? [0, -1] : [1, 0]) : [tangent[0], -tangent[1]];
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
            <RoundHandle
              name={`Turn about ${axis.toUpperCase()}`}
              x={x}
              y={y}
              way={way}
              color={`var(--axis-${axis})`}
              hot={!!preview}
              pixel={pixel}
              axis={axis}
              listen={take(axis)}
              label={preview && preview.degrees !== 0 ? degreesLabel(preview.degrees) : null}
              inside={room.inside}
            />
          </g>
        );
      })}
      <PivotDot x={px} y={height - py} pixel={pixel} />
    </g>
  );
}
