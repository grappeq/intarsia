// The pictures of the two turning steps: the part from the side, the chuck to the left. A lathe profile's has two handles for the
// stretch that is turned; a parting off's has the slot at one end of the part and the neck left in it.

import { useRef, useState, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import type { TurnedOutline } from "../core/turnedOutline";
import type { LeftStanding } from "../core/types";
import { caught, frameOf, keyed, partPoints, stretchOf, unreached, VIEW, withEnd, type Frame } from "../model/turningPanel";
import { fmt } from "../state/model";
import type { PartEnd } from "../model/turningNew";

type Stretch = { from?: number; to?: number };

/** How near a corner a dragged handle is caught, in the picture's units. */
const CATCH = 7;

const top = VIEW.middle - VIEW.tall - 4;

/** The chuck, the bar's grey end in its jaws, the bar as it is before it is turned and the axis. */
function Bar({ outline, frame, until }: { outline: TurnedOutline; frame: Frame; until: number }) {
  const jaws = frame.x(0);
  const reaches = frame.out(outline.bar.reaches);
  const held = Math.min(Math.max(0, jaws), frame.x(outline.bar.jawsGrip.chuck ?? 0) - jaws);
  return (
    <>
      <rect className="turning-chuck" x={0} y={top} width={Math.max(0, jaws)} height={2 * (VIEW.tall + 4)} />
      {held > 0 && <rect className="turning-held" x={jaws - held} y={VIEW.middle - reaches} width={held} height={2 * reaches} />}
      <rect className="turning-raw" x={jaws} y={VIEW.middle - reaches} width={Math.max(0, until - jaws)} height={2 * reaches} />
    </>
  );
}

function Axis() {
  return <line className="turning-axis" x1={VIEW.chuck} x2={VIEW.width - 4} y1={VIEW.middle} y2={VIEW.middle} />;
}

/** The part's radius at a place along it, mm from its low end. */
function radiusAt(points: TurnedOutline["points"], place: number): number {
  for (let i = 1; i < points.length; i++) {
    const [a, ra] = points[i - 1];
    const [b, rb] = points[i];
    if (place >= a && place <= b && b > a) return ra + ((place - a) / (b - a)) * (rb - ra);
  }
  return 0;
}

/** `put` is where a dragged or keyed end goes, `over` is drawn over the outline, and `noHandles` leaves the stretch as it is. */
export function ProfilePicture(props: { outline: TurnedOutline; task: Stretch; left: readonly LeftStanding[] | undefined; onChange: (next: Stretch) => void; put?: (task: Stretch, which: "from" | "to", value: number, length: number) => Stretch; over?: (frame: Frame) => ReactNode; noHandles?: boolean }) {
  const put = props.put ?? withEnd;
  const { outline, task } = props;
  const frame = frameOf(outline);
  const svg = useRef<SVGSVGElement>(null);
  // While a handle is held the stretch is shown here, and taken once when it is let go: a drag is one step to undo.
  const [drag, setDrag] = useState<{ which: "from" | "to"; task: Stretch } | null>(null);
  const shown = drag?.task ?? task;
  const [from, to] = stretchOf(shown, outline.length);
  const x = (place: number) => frame.x(outline.low + place);

  const placeAt = (e: PointerEvent): number => {
    const box = svg.current!.getBoundingClientRect();
    return frame.along(((e.clientX - box.left) / box.width) * VIEW.width) - outline.low;
  };
  const moved = (which: "from" | "to", base: Stretch, e: PointerEvent): Stretch => {
    const reach = frame.along(CATCH) - frame.along(0);
    return put(base, which, caught(placeAt(e), outline.corners, reach), outline.length);
  };
  const down = (e: PointerEvent) => {
    if (!(e.target as Element).closest(".turning-handle")) return;
    // Of two handles on one another, the one on the side the pointer is.
    const at = placeAt(e);
    const which = Math.abs(at - from) < Math.abs(at - to) || (from === to && at < from) ? "from" : "to";
    svg.current!.setPointerCapture(e.pointerId);
    setDrag({ which, task });
  };
  const end = (keep: boolean) => {
    if (drag && keep) props.onChange(drag.task);
    setDrag(null);
  };
  const key = (which: "from" | "to") => (e: KeyboardEvent) => {
    const value = which === "from" ? from : to;
    const next = keyed(e.key, e.shiftKey, value, outline.corners, outline.length);
    if (next === null) return;
    e.preventDefault();
    props.onChange(put(task, which, next, outline.length));
  };
  const handle = (which: "from" | "to", value: number) => (
    <g
      className="turning-handle"
      role="slider"
      tabIndex={0}
      aria-label={which === "from" ? "Where the cut begins" : "Where the cut ends"}
      aria-valuemin={0}
      aria-valuemax={outline.length}
      aria-valuenow={value}
      aria-valuetext={`${fmt(value)} mm`}
      onKeyDown={key(which)}
    >
      <rect className="turning-hit" x={x(value) - 16} y={10} width={32} height={142} />
      <line x1={x(value)} x2={x(value)} y1={20} y2={136} />
      <circle cx={x(value)} cy={142} r={9} />
    </g>
  );
  const points = partPoints(outline, frame);
  return (
    <div className="turning-pic">
      <svg ref={svg} viewBox={`0 0 ${VIEW.width} ${VIEW.height}`} role="group" aria-label={props.noHandles ? "The part's outline along the bar, with the stretch that is cut" : "The part's outline along the bar, with two handles for the stretch that is cut"} onPointerDown={down} onPointerMove={(e) => drag && setDrag({ which: drag.which, task: moved(drag.which, drag.task, e) })} onPointerUp={() => end(true)} onPointerCancel={() => end(false)}>
        <Bar outline={outline} frame={frame} until={frame.x(frame.to)} />
        <polygon className="turning-part faded" points={points} />
        <clipPath id="turning-stretch">
          <rect x={x(from)} y={0} width={Math.max(0, x(to) - x(from))} height={VIEW.height} />
        </clipPath>
        <polygon className="turning-part" points={points} clipPath="url(#turning-stretch)" />
        {unreached(props.left).map((place) => {
          const radius = radiusAt(outline.points, (place.from + place.to) / 2);
          const width = Math.max(2, x(place.to) - x(place.from));
          const high = Math.max(2, frame.out(place.deep));
          return (
            <g key={`${place.from} ${place.to}`} className="turning-left">
              <rect x={x(place.from)} y={VIEW.middle - frame.out(radius) - high} width={width} height={high} />
              <rect x={x(place.from)} y={VIEW.middle + frame.out(radius)} width={width} height={high} />
            </g>
          );
        })}
        <Axis />
        {props.over?.(frame)}
        {!props.noHandles && handle("from", from)}
        {!props.noHandles && handle("to", to)}
        <text x={0} y={164}>
          Chuck
        </text>
      </svg>
    </div>
  );
}

/** The bar in a chuck at each end with the slot at one end of the part, 56 by 40, for the choice of the end. */
function partEndPicture(end: PartEnd) {
  const x = end === "far" ? 39.8 : 10;
  return (
    <svg viewBox="0 0 56 40" aria-hidden="true">
      <rect className="pic-area" x="0" y="6" width="6" height="28" />
      <rect className="pic-area" x="50" y="6" width="6" height="28" />
      <rect className="pic-stock pic-raw" x="6" y="11" width="44" height="18" />
      <rect className="pic-stock" x="17" y="11" width="22" height="18" />
      <rect className="pic-cut solid" x={x} y="11" width="6.2" height="7" />
      <rect className="pic-cut solid" x={x} y="22" width="6.2" height="7" />
      <rect className="pic-tool" x={x + 0.6} y="1" width="5" height="15" />
    </svg>
  );
}

export const PART_END_PICTURES = { chuck: partEndPicture("chuck"), far: partEndPicture("far") };

export function PartingPicture({ outline, end = "chuck", neck, slot, held }: { outline: TurnedOutline; end?: PartEnd; neck: number; slot: number; held: boolean }) {
  const far = end === "far";
  const [first, last] = [outline.low, outline.low + outline.length];
  // The slot, in mm along the bar.
  const [from, to] = far ? [last, last + slot] : [first - slot, first];
  const frame = frameOf(outline, Math.min(first, from), far ? to + slot : last);
  const reaches = frame.out(outline.bar.reaches);
  const [left, right] = [frame.x(from), frame.x(to)];
  // Below 0 the tip goes past the axis by as much, and nothing is left there.
  const thick = frame.out(Math.max(0, Math.min(neck / 2, outline.bar.reaches)));
  const tip = neck < 0 ? VIEW.middle + frame.out(-neck) : VIEW.middle - thick;
  // Where the second chuck begins: by the chuck's end it holds what is beyond the part, at the far end what is beyond the slot.
  const chuck = far ? Math.min(frame.x(Math.max(outline.bar.length, to)), VIEW.width - 8) : frame.x(last);
  const where = far ? "far end" : "end by the chuck";
  return (
    <div className="turning-pic">
      <svg viewBox={`0 0 ${VIEW.width} ${VIEW.height}`} role="img" aria-label={neck > 0 ? `The slot at the part's ${where}, with a neck of ${fmt(neck)} mm left in it` : `The slot at the part's ${where}, cut right through`}>
        <Bar outline={outline} frame={frame} until={far ? frame.x(first) : left} />
        {far && <rect className="turning-raw" x={right} y={VIEW.middle - reaches} width={Math.max(0, chuck - right)} height={2 * reaches} />}
        <rect className="turning-raw" x={left} y={VIEW.middle - thick} width={Math.max(0, right - left)} height={2 * thick} />
        <polygon className="turning-part" points={partPoints(outline, frame)} />
        {held && <rect className="turning-chuck" x={chuck} y={VIEW.middle - reaches} width={Math.max(8, VIEW.width - chuck)} height={2 * reaches} />}
        <rect className="turning-mill" x={left} y={0} width={Math.max(2, right - left)} height={tip} />
        <Axis />
        <text x={0} y={164}>
          Chuck
        </text>
        {/* Clear of "Chuck" where the slot lies near the jaws. */}
        <text x={Math.max((left + right) / 2, 62)} y={164} textAnchor="middle">
          Slot
        </text>
        <text x={(frame.x(first) + frame.x(last)) / 2} y={164} textAnchor="middle">
          Part
        </text>
      </svg>
    </div>
  );
}
