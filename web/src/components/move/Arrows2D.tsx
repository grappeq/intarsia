// The Move mode in the flat drawing: the handles along X and Y from the reference point with its dot, and while a drag is held, the
// box where the selection was, what it caught on and how far it has gone.

import { useRef } from "react";
import { ANCHORS } from "../../state/anchors";
import { moveHandles } from "../../model/moveHandles";
import { AXES, boxMoved, caughtLines, moveLabel, pointIn, shares } from "../../model/moveSums";
import type { V3 } from "../../model/turnRings";
import { flatSight, PivotDot, RoundHandle, tagBox, useHandleDrag, useRoom } from "../modes/Handle2D";
import type { FlatProps } from "../modes/mode";
import type { Move } from "./useMove";
import "./move.css";

/** The drawing is seen from above. */
const EYE: V3 = [0, 0, 1];

export function Arrows2D({ move, pixel, height, toPicture }: FlatProps & { move: Move }) {
  const group = useRef<SVGGElement>(null);
  const room = useRoom(group, toPicture);
  const listen = useHandleDrag(toPicture);
  const { box, preview, design } = move;
  if (!move.on || !box || !(pixel > 0)) return <g className="move-arrows" ref={group} />;

  const share = shares(ANCHORS[move.anchor].at, move.zRef);
  const now = preview ? boxMoved(preview.was, preview.by) : box;
  const ref = pointIn(now, share);
  const sight = flatSight(height);
  const [px, py] = sight.project(ref);
  const handles =
    preview?.kind === "body"
      ? []
      : moveHandles({
          ref,
          size: [now.hi[0] - now.lo[0], now.hi[1] - now.lo[1], now.hi[2] - now.lo[2]],
          share,
          tall: move.parts.length > 0,
          toEye: EYE,
          project: sight.project,
          scale: 1,
          unit: pixel,
          inside: room.inside,
          blocked: room.blocked,
          ...(preview && preview.side ? { held: { axis: preview.kind as (typeof AXES)[number], ...preview.side } } : {}),
        });
  const text = preview?.moved ? moveLabel(preview.kind, preview.by) : null;
  const material: V3 = [design.width * design.scale, design.height * design.scale, move.thickness];
  const tag = tagBox((text?.length ?? 0) * 7);

  return (
    <g className="move-arrows" ref={group}>
      {preview?.moved && (
        <>
          <rect className="move-was" x={preview.was.lo[0]} y={height - preview.was.hi[1]} width={preview.was.hi[0] - preview.was.lo[0]} height={preview.was.hi[1] - preview.was.lo[1]} />
          {caughtLines(preview.caught, now, material, 8 * pixel).map(([a, b], i) => (
            <line key={i} className="move-caught" x1={a[0]} y1={height - a[1]} x2={b[0]} y2={height - b[1]} />
          ))}
        </>
      )}
      {handles.map(({ axis, spot }) => (
        <line key={axis} className={`move-line ${axis}${preview ? " hot" : ""}`} x1={px} y1={py} x2={spot[0]} y2={spot[1]} />
      ))}
      <PivotDot x={px} y={py} pixel={pixel} />
      {handles.map(({ axis, spot, way, d, out }) => (
        <g key={axis} className={axis}>
          <RoundHandle
            name={`Move along ${axis.toUpperCase()}`}
            x={spot[0]}
            y={spot[1]}
            way={way}
            color={`var(--axis-${axis})`}
            hot={!!preview}
            pixel={pixel}
            axis={axis}
            listen={listen((pointer, ended) => move.drag({ sight, pointer, unit: pixel, how: { axis, d, out }, ended }))}
            label={text}
            inside={room.inside}
          />
        </g>
      ))}
      {/* Dragged itself, there is no handle: the label stands by the reference point. */}
      {preview?.kind === "body" && text && (
        <g className="mode-tag" transform={`translate(${px + (px + (tag.width + 16) * pixel > room.inside[2] ? -tag.aside : tag.aside) * pixel} ${py + (py - 34 * pixel < room.inside[1] ? 22 : -22) * pixel})`} aria-hidden="true">
          <rect x={(-tag.width / 2) * pixel} y={-11 * pixel} width={tag.width * pixel} height={22 * pixel} rx={5 * pixel} />
          <text style={{ fontSize: 13 * pixel }}>{text}</text>
        </g>
      )}
    </g>
  );
}
