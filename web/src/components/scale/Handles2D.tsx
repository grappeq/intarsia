// The Scale mode in the flat drawing: the frame of the selection, its round handles, the reference point's dot, and while a handle is
// dragged, the frame it had at the start and the label.

import { useRef } from "react";
import { handlesOf, placeScaleHandles, spotOf, stretchedBox, type Box, type HandleId, type Place, type ToView } from "../../model/scaleSums";
import { dragHandle } from "../../state/scaleDrags";
import { flatSight, PivotDot, REACH, RoundHandle, useHandleDrag, useRoom } from "../modes/Handle2D";
import type { FlatProps } from "../modes/mode";
import type { Scale } from "./useScale";
import "./scale.css";

export const NAMES: Record<HandleId, (linked: boolean) => string> = {
  x: () => "Width",
  y: () => "Height",
  both: (linked) => (linked ? "Scale" : "Width and height"),
};
export const COLOURS: Record<HandleId, string> = { x: "var(--axis-x)", y: "var(--axis-y)", both: "var(--text)" };

/** The upper pair of heads of the four-way arrow, for a disc of radius 1: the other pair is the round handle's own. */
const CROSS = "M-.45 -.15L0 -.75L.45 -.15ZM-.45 .15L0 .75L.45 .15Z";
/** The disc's radius in pixels of the screen, as the round handle has it. */
const DISC = 10;

export function ScaleHandles2D({ scale, pixel, height, toPicture }: FlatProps & { scale: Scale }) {
  const group = useRef<SVGGElement>(null);
  const room = useRoom(group, toPicture);
  const listen = useHandleDrag(toPicture);
  const { now, preview, on, linked } = scale;
  const { anchor, parts } = now;

  if (!on || !now.box || !(pixel > 0)) return <g ref={group} />;
  const box = preview ? stretchedBox(preview.box, preview.anchor, preview.fx, preview.fy) : now.box;
  const toView: ToView = (x, y) => [x, height - y];
  const rect = (of: Box, className: string) => <rect className={className} x={of.x} y={height - of.y - of.height} width={of.width} height={of.height} />;
  if (parts.length > 0 && !now.part) return <g ref={group}>{rect(box, "selection-box")}</g>;

  const handles = preview ? (preview.handle ? [preview.handle] : []) : handlesOf([box.width, box.height], linked);
  const places: Partial<Record<HandleId, Place>> = preview
    ? preview.handle && preview.place
      ? { [preview.handle]: preview.place }
      : {}
    : placeScaleHandles({ handles, box, anchor, toView, unit: pixel, inside: room.inside, blocked: room.blocked, reach: REACH * pixel });
  const [px, py] = toView(box.x + anchor[0] * box.width, box.y + anchor[1] * box.height);

  return (
    <g className="scale-handles" ref={group}>
      {preview && rect(preview.box, "scale-start")}
      {rect(box, "scale-frame")}
      <PivotDot x={px} y={py} pixel={pixel} />
      {handles.map((id) => {
        const place = places[id]!;
        const [x, y] = spotOf(box, place, toView, pixel);
        const free = id === "both" && !linked;
        const way = id === "y" ? [0, -1] : id === "x" || free ? [1, 0] : [place.out[0] * box.width, -place.out[1] * box.height];
        const hold = listen((pointer, ended) => {
          const { host, now } = scale.settled();
          return dragHandle(host, now, { handle: id, place, pointer, sight: flatSight(height), top: 0, slop: 3 * pixel, ended });
        });
        const press = (e: React.PointerEvent<SVGGElement>) => {
          // A number still being typed is made first, and the drawing fitted to it, so that the press is measured on what is then seen.
          (document.activeElement as HTMLElement | null)?.blur?.();
          scale.settled();
          hold.onPointerDown(e);
        };
        return (
          <g key={id} className={`scale-${free ? "free" : id}${preview ? " hot" : ""}`}>
            <RoundHandle
              name={NAMES[id](linked)}
              x={x}
              y={y}
              way={way}
              color={COLOURS[id]}
              hot={!!preview}
              pixel={pixel}
              axis={id}
              listen={{ ...hold, onPointerDown: press }}
              label={preview?.label}
              inside={room.inside}
            />
            {free && <path className="scale-cross" d={CROSS} transform={`translate(${x} ${y}) scale(${DISC * pixel})`} />}
          </g>
        );
      })}
    </g>
  );
}
