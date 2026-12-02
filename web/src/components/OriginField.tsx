// The work origin of the project's files: one of nine points of the board,
// and whether Z0 is its top face or the bed under it.

import { ORIGIN_XS, ORIGIN_YS, originOf, originToKeep, pointTitle, type Origin, type OriginSetting } from "../state/origin";
import { ORIGIN_Z_PICTURES, PictureChoice } from "./PictureChoice";

export function OriginField({ value, onChange }: { value: OriginSetting | undefined; onChange: (next: OriginSetting | undefined) => void }) {
  const origin = originOf(value);
  const set = (change: Partial<Origin>) => onChange(originToKeep({ ...origin, ...change }));
  return (
    <div className="field origin-field">
      <span className="field-label">
        Work origin <span className="muted">{pointTitle(origin)}</span>
      </span>
      <div className="origin-pick-row">
        <div className="origin-pick" role="group" aria-label="Work origin: point of the board in X and Y, seen from above">
          {[...ORIGIN_YS].reverse().flatMap((y) =>
            ORIGIN_XS.map((x) => (
              <button
                key={`${x}-${y}`}
                type="button"
                aria-label={pointTitle({ x, y })}
                title={pointTitle({ x, y })}
                aria-pressed={origin.x === x && origin.y === y}
                onClick={() => set({ x, y })}
              />
            )),
          )}
        </div>
        <span className="hint">Where you zero X and Y, seen from above.</span>
      </div>
      <PictureChoice
        label="Z0"
        value={origin.z}
        onChange={(z) => set({ z })}
        options={[
          { value: "top", label: "Top of the board", picture: ORIGIN_Z_PICTURES.top },
          { value: "bed", label: "Bed, under the board", picture: ORIGIN_Z_PICTURES.bed },
        ]}
      />
      {origin.z === "bed" && (
        <p className="origin-check" role="status">
          <span className="origin-check-mark" aria-hidden="true">
            !
          </span>
          Depths count on the thickness: measure the board.
        </p>
      )}
      <span className="hint">Plug and insert boards use the same point.</span>
    </div>
  );
}
