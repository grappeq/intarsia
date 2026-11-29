import { useState } from "react";
import type { Design, PlacedModel, Up } from "../core/types";
import { bodyCount } from "../model/bodies";
import { CHECK_MARKS, unreadMark } from "../model/marks";
import { centredOn, inDrawing, liftedTo, MOST_AWAY, movedTo, ofBody, opposite, SIDES, stoodOn, tidyTurn, turnedTo, withModel, withoutModel } from "../model/place";
import { useModelChecks } from "../model/useModelChecks";
import { useOutlines, useParts } from "../model/useOutlines";
import { fmt } from "../state/model";
import { useApp, useDispatch } from "../state/store";
import { NumberField } from "./NumberField";

const mm = (value: number) => Math.round(value * 1000) / 1000;

/** The parts of the 3D models placed in the stock: where each lies, which side is up, and what the core says of how it sits. */
export function ModelsSection({ design, heading: Heading = "h2" }: { design: Design; heading?: "h2" | "h3" }) {
  const { project } = useApp();
  const dispatch = useDispatch();
  const checks = useModelChecks(project);
  const outlines = useOutlines(design.models);
  const parts = useParts(design.models);
  // A turn typed as 270 is kept as -90: the field is made anew to show what is kept.
  const [typed, setTyped] = useState(0);
  const models = design.models ?? [];
  if (models.length === 0) return null;

  /** Changes one part, as one step of the drawing. */
  const change = (id: number, how: (model: PlacedModel) => PlacedModel) =>
    dispatch({ type: "editDrawing", update: (p) => inDrawing(p, (d) => withModel(d, id, how)) });
  const remove = (id: number) => dispatch({ type: "editDrawing", update: (p) => inDrawing(p, (d) => withoutModel(d, id)) });

  return (
    <section className="models-section">
      <Heading>3D models</Heading>
      {models.map((model) => (
        <div key={model.id} className="model-card" role="group" aria-label={model.name}>
          <p className="model-name">
            <strong>{model.name}</strong>
            <span className="muted">
              {fmt(mm(model.size[0]))} × {fmt(mm(model.size[1]))} × {fmt(mm(model.size[2]))} mm
            </span>
          </p>
          <div className="row">
            <NumberField deferred label="From the left (X)" unit="mm" min={-MOST_AWAY} max={MOST_AWAY} value={mm(model.at[0])} onChange={(v) => v !== undefined && change(model.id, (m) => movedTo(m, [v, m.at[1]]))} />
            <NumberField deferred label="From the front (Y)" unit="mm" min={-MOST_AWAY} max={MOST_AWAY} value={mm(model.at[1])} onChange={(v) => v !== undefined && change(model.id, (m) => movedTo(m, [m.at[0], v]))} />
            <NumberField deferred label="Off the bottom" unit="mm" min={0} max={MOST_AWAY} value={mm(model.lift ?? 0)} onChange={(v) => v !== undefined && change(model.id, (m) => liftedTo(m, v))} />
          </div>
          <div className="row">
            <label className="field">
              <span className="field-label">Side up</span>
              <select value={model.up} onChange={(e) => change(model.id, (m) => stoodOn(m, e.target.value as Up))}>
                {SIDES.map((side) => (
                  <option key={side.up} value={side.up}>
                    {side.name}
                  </option>
                ))}
              </select>
            </label>
            <NumberField
              key={typed}
              deferred
              label="Turned"
              unit="°"
              min={-360}
              max={360}
              value={model.turn ?? 0}
              onChange={(v) => {
                if (v === undefined) return;
                change(model.id, (m) => turnedTo(m, v));
                if (tidyTurn(v) !== v) setTyped((n) => n + 1);
              }}
            />
          </div>
          {(() => {
            // A file with several bodies: which of them the part is, or all together.
            const part = parts.get(model.fingerprint);
            const count = part ? bodyCount(part) : 1;
            if (!part || count < 2) return null;
            return (
              <label className="field">
                <span className="field-label">Body</span>
                <select value={model.body ?? "all"} onChange={(e) => change(model.id, (m) => ofBody(m, e.target.value === "all" ? undefined : Number(e.target.value), part))}>
                  <option value="all">All {count} together</option>
                  {Array.from({ length: count }, (_, body) => (
                    <option key={body} value={body}>
                      {body + 1} of {count}
                    </option>
                  ))}
                </select>
              </label>
            );
          })()}
          <div className="row tools">
            <button onClick={() => change(model.id, (m) => stoodOn(m, opposite(m.up)))}>Turn over</button>
            <button onClick={() => change(model.id, (m) => turnedTo(m, (m.turn ?? 0) + 90))}>Turn 90°</button>
            <button onClick={() => change(model.id, (m) => centredOn(m, design))}>Centre</button>
            <button className="danger" onClick={() => remove(model.id)}>
              Remove
            </button>
          </div>
          {(unreadMark(outlines.get(model.id)) || (checks.get(model.id) ?? []).length > 0) && (
            <p className="model-marks" role="status">
              {unreadMark(outlines.get(model.id)) && <span className="mark warn">{unreadMark(outlines.get(model.id))}</span>}
              {(checks.get(model.id) ?? []).map((check) => (
                <span key={check.kind} className={`mark ${check.refused ? "danger" : "warn"}`} title={check.text}>
                  {CHECK_MARKS[check.kind]}
                </span>
              ))}
            </p>
          )}
        </div>
      ))}
    </section>
  );
}
