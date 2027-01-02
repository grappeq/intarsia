// The dashed shape in the flat drawing where a cuboid or a cylinder would be added. It takes no clicks.

import type { Ghost } from "../../model/madeGhost";
import "./made.css";

/** `height` is the stock's, mm: the picture's Y runs down from it. */
export function Ghost2D({ ghost, height }: { ghost: Ghost | null; height: number }) {
  if (!ghost) return null;
  const {
    at: [x, y],
    size: [w, h],
  } = ghost.placed;
  if (ghost.round && !ghost.lying) return <ellipse className="made-ghost" cx={x + w / 2} cy={height - y - h / 2} rx={w / 2} ry={h / 2} />;
  return (
    <>
      <rect className="made-ghost" x={x} y={height - y - h} width={w} height={h} />
      {/* Lying along the bar: its axis, so that it is not taken for a block. */}
      {ghost.lying && <line className="made-ghost" x1={x} x2={x + w} y1={height - y - h / 2} y2={height - y - h / 2} />}
    </>
  );
}
