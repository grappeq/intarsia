// The Rotate mode in the drawing's toolbar: its button, and the second row while it is on, with the point things turn about, the X,
// Y and Z angles and "Sit on a face".

import { fieldAngles } from "../../model/rotateSums";
import type { Axis } from "../../model/turnRings";
import { greyedName } from "../../state/arrangeParts";
import { setRotating, setSitting } from "../../state/rotateMode";
import { typeAngle } from "../../state/rotateTurns";
import { ToolIcon } from "../icons";
import { NumberField } from "../NumberField";
import { AnchorGrid, ZRefGrid } from "./ReferencePoints";
import type { Rotate } from "./useRotate";
import "./rotate.css";

export function RotateButton({ rotate }: { rotate: Rotate }) {
  // Greyed with why where nothing can be turned; on, it can always be put away.
  const why = rotate.on ? null : rotate.off;
  return (
    <button type="button" className="tool" aria-pressed={rotate.on} disabled={!!why} aria-label={greyedName("Rotate (R)", why)} title={why ?? "Rotate (R)"} onClick={() => setRotating(!rotate.on)}>
      <ToolIcon name="rotate" />
    </button>
  );
}

const AXES: Axis[] = ["x", "y", "z"];

export function RotateRow({ rotate, withParts }: { rotate: Rotate; withParts: boolean }) {
  const { turned, off, xyOff, preview, asked, settled } = rotate;
  const angles = fieldAngles(turned, preview, asked);
  // While a turn is shown and made, the fields show where it goes, take what is typed next, and no reason comes and goes.
  const busy = preview !== null || asked.length > 0;
  return (
    <div className="tool-row numbers rotate-row">
      <AnchorGrid anchor={rotate.anchor} setAnchor={rotate.setAnchor} turns />
      {withParts && <ZRefGrid zRef={rotate.zRef} setZRef={rotate.setZRef} turns disabled={rotate.parts.length === 0} />}
      <span className="number-pair rotate-angles">
        {AXES.map((axis, i) => {
          const why = axis === "z" ? off : xyOff;
          return (
            <span key={axis} className={`rotate-angle ${axis}`} title={why ?? `The angle about ${axis.toUpperCase()}`}>
              <NumberField
                deferred
                disabled={(!!why && !busy) || !angles}
                revision={settled[axis]}
                label={axis.toUpperCase()}
                unit="°"
                min={-Infinity}
                value={angles && (busy || !(why && axis !== "z")) ? angles[i] : undefined}
                onChange={(v) => {
                  const host = rotate.turnHost();
                  if (v === undefined || !host || !turned) return;
                  typeAngle(host, turned, axis, v);
                }}
              />
            </span>
          );
        })}
      </span>
      <button type="button" className="sit" aria-pressed={rotate.sitting} disabled={!!xyOff} title={xyOff ?? "Click a flat face: the part is turned to sit on it"} onClick={() => setSitting(!rotate.sitting)}>
        Sit on a face
      </button>
      {/* Why X, Y and the button are greyed, in few words. */}
      {xyOff && !busy && <span className="muted rotate-why">{xyOff}</span>}
      {rotate.sitting && (
        <span className="muted rotate-why" role="status">
          Click a flat face in 3D. Esc: back.
        </span>
      )}
    </div>
  );
}
