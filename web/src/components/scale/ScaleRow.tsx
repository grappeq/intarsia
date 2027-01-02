// The second row of the drawing's toolbar while the Scale mode is on: the point that stays put, W and H, the chain that keeps the
// proportions, and the percentage of the starting size. Of a part, the size in its file is 100 %, the chain stays closed and its
// height is shown; with several things and a part among them, the size is only shown.

import { percentOf, has, round2, type Field } from "../../model/scaleSums";
import { typeSize } from "../../state/scaleDrags";
import { setLinked } from "../../state/scaleMode";
import { ToolIcon } from "../icons";
import { AnchorGrid, ZRefGrid } from "../modes/ReferencePoints";
import { NumberField } from "../NumberField";
import { MadeSizes } from "./MadeSizes";
import type { Scale } from "./useScale";
import "./scale.css";

export function ScaleRow({ scale, withParts = false }: { scale: Scale; withParts?: boolean }) {
  const { now, preview, linked, revision } = scale;
  const { box, parts, base } = now;
  const [fx, fy] = scale.factor !== null ? [scale.factor, scale.factor] : [preview?.fx ?? 1, preview?.fy ?? 1];
  const size: [number, number] | null = box ? [box.width * fx, box.height * fy] : null;
  const percent = size ? percentOf(size, base) : null;
  const part = parts.length > 0;
  const fixed = part && !now.part;

  const field = (of: Field, label: string, unit: string, value: number | undefined, off: boolean) => (
    <NumberField
      deferred
      label={label}
      unit={unit}
      min={Number.MIN_VALUE}
      value={value}
      disabled={off}
      readOnly={fixed}
      revision={revision + scale.taken[of]}
      placeholder={of === "percent" ? "–" : undefined}
      onChange={(v) => v !== undefined && typeSize(scale.host, now, of, v)}
    />
  );

  return (
    <div className={`tool-row numbers mode-row scale-row${part ? " of-part" : ""}`}>
      <AnchorGrid anchor={scale.anchorIndex} setAnchor={scale.setAnchor} />
      {withParts && <ZRefGrid zRef={scale.zRef} setZRef={scale.setZRef} scales disabled={!part} />}
      {scale.made ? (
        <MadeSizes made={scale.made} revision={revision} />
      ) : (
        <span className="number-pair">
          <span className="scale-w">{field("w", "W", "mm", size ? round2(size[0]) : undefined, !size || (!part && !has(size[0])))}</span>
          <span className="scale-h">{field("h", "H", "mm", size ? round2(size[1]) : undefined, !size || (!part && !has(size[1])))}</span>
          {part && <NumberField readOnly label="Tall" unit="mm" value={scale.tall === null ? undefined : round2(scale.tall * fx)} onChange={() => undefined} />}
          {!fixed && (
            <>
              <button type="button" className="tool" disabled={part} aria-pressed={linked} aria-label="Keep the proportions" title={part ? "A part scales evenly" : linked ? "Proportions kept" : "Width and height apart"} onClick={() => setLinked(!linked)}>
                <ToolIcon name={linked ? "chain" : "chainOpen"} />
              </button>
              <span title={percent === null && size ? "Width and height were scaled apart" : part ? "Of the size in its file" : "Of the size when it was selected"}>{field("percent", "Scale", "%", percent ?? undefined, !size)}</span>
            </>
          )}
        </span>
      )}
      {part && scale.keeps && (
        <span className="muted scale-why" role="status">
          {scale.keeps}
        </span>
      )}
    </div>
  );
}
