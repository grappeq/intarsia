// The second row of the drawing's toolbar while a cuboid or a cylinder is being added: its sizes, Add, and what is to be said of
// where it would go.

import type { FormEvent } from "react";
import { ghostSays } from "../../model/madeGhost";
import { MADE_NAMES, MADE_SIZES, madeValues } from "../../model/madeShape";
import { setEditMode } from "../../state/editMode";
import { NumberField } from "../NumberField";
import type { Made } from "./useMade";
import "./made.css";

/** What each size is called by its field. */
export const SIZE_LABELS = { width: "W", height: "H", tall: "Tall", diameter: "Diameter" } as const;

export function MadeRow({ made }: { made: Made }) {
  const { kind, shape, fault, adding } = made;
  const values = madeValues(shape);
  const why = adding ? "Being added" : fault;
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    // A field that holds no number it takes shows it: nothing is added of the number before.
    if (!why && !event.currentTarget.querySelector('[aria-invalid="true"]')) made.add();
  };
  const said = [...(fault && !adding ? [fault] : []), ...ghostSays(made.ghost, made.thickness)];
  return (
    <form className="tool-row numbers mode-row made-row" noValidate onSubmit={submit} onKeyDown={(e) => e.key === "Escape" && setEditMode(null)}>
      <strong>{MADE_NAMES[kind]}</strong>
      <span className="number-pair">
        {MADE_SIZES[kind].map((name) => (
          <NumberField
            key={name}
            optional
            min={-Infinity}
            label={SIZE_LABELS[name]}
            unit="mm"
            value={Number.isNaN(values[name]) ? undefined : values[name]}
            onChange={(v) => made.type(name, v ?? NaN)}
          />
        ))}
      </span>
      <button type="submit" className="primary" disabled={!!why} title={why ?? `Adds the ${kind} as a 3D part`}>
        Add
      </button>
      <span className="muted">Esc: done.</span>
      {said.length > 0 && (
        <span className="made-says" role="status">
          {said.join(" ")}
        </span>
      )}
    </form>
  );
}
