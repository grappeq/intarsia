// The second row of the drawing's toolbar while the Scale mode is on: the point that stays put, W and H, the chain that keeps the
// proportions, and the percentage of the starting size. With a part selected, its size is only shown.

import { percentOf, has, round2, type Field } from "../../model/scaleSums";
import { typeSize } from "../../state/scaleDrags";
import { setLinked } from "../../state/scaleMode";
import { ToolIcon } from "../icons";
import { AnchorGrid } from "../modes/ReferencePoints";
import { NumberField } from "../NumberField";
import type { Scale } from "./useScale";
import "./scale.css";

export function ScaleRow({ scale }: { scale: Scale }) {
  const { now, preview, linked, revision } = scale;
  const { box, parts, base } = now;
  const size: [number, number] | null = box ? [box.width * (preview?.fx ?? 1), box.height * (preview?.fy ?? 1)] : null;
  const percent = size ? percentOf(size, base) : null;
  const part = parts.length > 0;

  const field = (of: Field, label: string, unit: string, value: number | undefined, off: boolean) => (
    <NumberField
      deferred
      label={label}
      unit={unit}
      min={Number.MIN_VALUE}
      value={value}
      disabled={off}
      readOnly={part}
      revision={revision}
      placeholder={of === "percent" ? "–" : undefined}
      onChange={(v) => v !== undefined && typeSize(scale.host, now, of, v)}
    />
  );

  return (
    <div className="tool-row numbers mode-row scale-row">
      <AnchorGrid anchor={scale.anchorIndex} setAnchor={scale.setAnchor} />
      <span className="number-pair">
        <span className="scale-w">{field("w", "W", "mm", size ? round2(size[0]) : undefined, !size || (!part && !has(size[0])))}</span>
        <span className="scale-h">{field("h", "H", "mm", size ? round2(size[1]) : undefined, !size || (!part && !has(size[1])))}</span>
        {part ? (
          <NumberField readOnly label="Tall" unit="mm" value={scale.tall === null ? undefined : round2(scale.tall)} onChange={() => undefined} />
        ) : (
          <>
            <button type="button" className="tool" aria-pressed={linked} aria-label="Keep the proportions" title={linked ? "Proportions kept" : "Width and height apart"} onClick={() => setLinked(!linked)}>
              <ToolIcon name={linked ? "chain" : "chainOpen"} />
            </button>
            <span title={percent === null && size ? "Width and height were scaled apart" : "Of the size when it was selected"}>{field("percent", "Scale", "%", percent ?? undefined, !size)}</span>
          </>
        )}
      </span>
      {part && <span className="muted scale-why">{scale.keeps}</span>}
    </div>
  );
}
