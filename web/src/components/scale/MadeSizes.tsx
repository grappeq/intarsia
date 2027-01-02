// The sizes of a cuboid or a cylinder made here, in the Scale mode's row: each typed by itself, in mm.

import { MADE_SIZES, type MadeSize } from "../../model/madeShape";
import { round2 } from "../../model/scaleSums";
import { SIZE_LABELS } from "../made/MadeRow";
import { NumberField } from "../NumberField";
import type { Scale } from "./useScale";

const CLASSES: Partial<Record<MadeSize, string>> = { width: "scale-w", diameter: "scale-w", height: "scale-h" };

export function MadeSizes({ made, revision }: { made: NonNullable<Scale["made"]>; revision: number }) {
  return (
    <span className="number-pair">
      {MADE_SIZES[made.kind].map((name) => {
        const value = made.values[name];
        return (
          <span key={name} className={CLASSES[name]}>
            <NumberField
              deferred
              label={SIZE_LABELS[name]}
              unit="mm"
              value={value === undefined ? undefined : round2(value)}
              disabled={made.off}
              revision={revision + made.settled[name]}
              onChange={(v) => v !== undefined && made.type(name, v)}
            />
          </span>
        );
      })}
    </span>
  );
}
