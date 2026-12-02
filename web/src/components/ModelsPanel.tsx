import { useEffect, useState, useSyncExternalStore } from "react";
import { host } from "../agent/host";
import type { Design, PlacedModel, Up } from "../core/types";
import { bodyCount } from "../model/bodies";
import { featureMargin, marginOf, partLayer, shapesLost, shapesOf } from "../model/features";
import { featureNotes, replacingTo, rewriteFeatures } from "../model/live";
import { replaceModel } from "../model/replace";
import { pickBinaryFile, pickTextFiles } from "../util/files";
import { holesBehind, noteMarks, type Noted } from "../model/notes";
import { writtenNotice, type Asked } from "../model/rewrite";
import { CHECK_MARKS, unreadMark } from "../model/marks";
import { centredOn, inDrawing, liftedTo, MOST_AWAY, movedTo, ofBody, opposite, removeModel, SIDES, stoodOn, tidyTurn, turnedTo, withModel } from "../model/place";
import { useModelChecks } from "../model/useModelChecks";
import { useOutlines, useParts } from "../model/useOutlines";
import { cardOf, goActions, type Card, type CardLine, type Go } from "../model/partCard";
import { SMALLEST_SAID_RANGE, smallestSaid, withSmallestSaid } from "../model/smallest";
import { fmt } from "../state/model";
import { useFileActions } from "../state/files";
import { useApp, useDispatch } from "../state/store";
import { NumberField } from "./NumberField";
import { useWorkOut } from "./Timeline";
import { Tip } from "./HelpTip";

const mm = (value: number) => Math.round(value * 1000) / 1000;

/** The parts of the 3D models placed in the stock: where each lies, which side is up, and what the core says of how it sits. */
export function ModelsSection({ design, heading: Heading = "h2" }: { design: Design; heading?: "h2" | "h3" }) {
  const { project, tools, timeline, arranging, activeStepId } = useApp();
  const dispatch = useDispatch();
  const { busy, calledOff, workOut } = useWorkOut();
  const { addDrawings } = useFileActions();
  const checks = useModelChecks(project);
  const outlines = useOutlines(design.models);
  const parts = useParts(design.models);
  // What the core found of each part that is no shape: worked out with its shapes, or asked for here for a part whose shapes were
  // written in an earlier visit, once its model is read.
  const noted = useSyncExternalStore(featureNotes.hear, featureNotes.looks);
  useEffect(() => {
    for (const model of design.models ?? []) if (parts.has(model.fingerprint)) void featureNotes.ask(model);
  }, [design.models, parts, noted]);
  // A turn typed as 270 is kept as -90: the field is made anew to show what is kept.
  const [typed, setTyped] = useState(0);
  // The parts whose shapes are being worked out.
  const [writing, setWriting] = useState<number[]>([]);
  const models = design.models ?? [];
  if (models.length === 0) return null;
  const margin = featureMargin(tools);

  /** Changes one part, as one step of the drawing. Moved, turned or lifted, its shapes go with it. */
  const change = (id: number, how: (model: PlacedModel) => PlacedModel) =>
    dispatch({ type: "editDrawing", update: (p) => inDrawing(p, (d) => withModel(d, id, how)) });
  /** Changes one part so that it has other shapes, stood on another side or made of another body, or writes its shapes anew: through the core, as one step once they are found. */
  const rewrite = (model: PlacedModel, asked: Asked, how?: (model: PlacedModel) => PlacedModel) => {
    const app = host();
    if (!app) return;
    setWriting((now) => [...now, model.id]);
    rewriteFeatures(app, model.id, how)
      .then((written) => {
        // Come to nothing, the part stays as it was, and that is said.
        const notice = writtenNotice(written, model.name, asked);
        if (notice) dispatch({ type: "notice", notice });
      })
      .finally(() => setWriting((now) => now.filter((id) => id !== model.id)));
  };
  /** Brings a new version of a part's file: its shapes matched to the old, as one step once they are worked out. */
  const replace = async (model: PlacedModel) => {
    const app = host();
    const file = await pickBinaryFile(".step,.stp");
    if (!app || !file) return;
    setWriting((now) => [...now, model.id]);
    try {
      const replaced = await replaceModel(file, model.id, replacingTo(app));
      dispatch({ type: "notice", notice: { kind: "info", text: replaced.text } });
    } catch (error) {
      dispatch({ type: "notice", notice: { kind: "error", text: error instanceof Error ? error.message : String(error) } });
    } finally {
      setWriting((now) => now.filter((id) => id !== model.id));
    }
  };
  /** Takes a part away with its shapes, as one step; the steps lose its shapes, as when drawn shapes are deleted. */
  const remove = (model: PlacedModel) => {
    const losing = shapesLost(project, model.id);
    if (losing.length > 0) {
      const emptied = losing.filter((step) => step.emptied).map((step) => `"${step.name}"`);
      const used = losing.reduce((sum, step) => sum + step.shapes.length, 0);
      const consequence = emptied.length > 0 ? `${emptied.join(" and ")} will have no shapes left and will be removed too.` : `${used === 1 ? "It" : "They"} will be taken out of ${losing.length === 1 ? "it" : "them"}.`;
      if (!confirm(`${used} of its shapes ${used === 1 ? "is" : "are"} used by an inlay or operation. ${consequence} Remove "${model.name}"?`)) return;
    }
    dispatch({ type: "editDrawing", update: (p) => removeModel(p, model.id) });
  };
  /** Whether the part's model is read, so that its shapes can be worked out: side and body wait for it, rather than leave stale shapes, and for shapes being worked out. */
  const read = (model: PlacedModel) => parts.has(model.fingerprint) && !writing.includes(model.id);

  return (
    <section className="models-section">
      <Heading>3D models</Heading>
      <p className="model-add">
        <button type="button" className="link" title="STEP files (.step, .stp). They can also be dropped on the window." onClick={async () => addDrawings(await pickTextFiles(".step,.stp"))}>
          Add a part…
        </button>
      </p>
      {models.map((model) => (
        <div key={model.id} id={`part-${model.id}`} className="model-card" role="group" aria-label={model.name}>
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
              <select value={model.up} disabled={!read(model)} title={read(model) || writing.includes(model.id) ? undefined : "Not while its STEP file is not read"} onChange={(e) => rewrite(model, "side", (m) => stoodOn(m, e.target.value as Up))}>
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
                <select value={model.body ?? "all"} disabled={!read(model)} title={read(model) || writing.includes(model.id) ? undefined : "Not while its STEP file is not read"} onChange={(e) => rewrite(model, "body", (m) => ofBody(m, e.target.value === "all" ? undefined : Number(e.target.value), part))}>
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
            <button disabled={!read(model)} title={read(model) || writing.includes(model.id) ? undefined : "Not while its STEP file is not read"} onClick={() => rewrite(model, "side", (m) => stoodOn(m, opposite(m.up)))}>
              Turn over
            </button>
            <button onClick={() => change(model.id, (m) => turnedTo(m, (m.turn ?? 0) + 90))}>Turn 90°</button>
            <button onClick={() => change(model.id, (m) => centredOn(m, design))}>Centre</button>
            <button disabled={writing.includes(model.id)} title="Bring a new version of this part's STEP file: its shapes are matched to the old, and steps keep those found again" onClick={() => replace(model)}>
              New version of the file…
            </button>
            <button
              disabled={writing.includes(model.id) || !parts.has(model.fingerprint)}
              title={parts.has(model.fingerprint) ? `Work out the part's shapes again, open areas ${fmt(margin)} mm into the waste` : "Not while its STEP file is not read"}
              onClick={() => rewrite(model, "shapes")}
            >
              {partLayer(design, model.id) ? "Write the shapes anew" : "Write the shapes"}
            </button>
            <button className="danger" onClick={() => remove(model)}>
              Remove
            </button>
          </div>
          <ShapesLine design={design} model={model} margin={margin} noted={featureNotes.get(model)} writing={writing.includes(model.id)} />
          {(() => {
            const card = cardOf(timeline, project, model, calledOff);
            const unread = card.state === "unchecked" ? "" : unreadMark(outlines.get(model.id));
            const marks = checks.get(model.id) ?? [];
            return (
              <>
                <CardLines card={card} busy={busy} workOut={() => workOut()} bring={async () => addDrawings(await pickTextFiles(".step,.stp"))} go={(go) => goActions(go, { arranging, activeStepId }).forEach(dispatch)} />
                {(unread || marks.length > 0) && (
                  <p className="model-marks" role="status">
                    {unread && <span className="mark warn">{unread}</span>}
                    {marks.map((check) => (
                      <Tip key={check.kind} className={`mark ${check.refused ? "danger" : "warn"}`} mark={CHECK_MARKS[check.kind]} entry={{ title: CHECK_MARKS[check.kind], text: check.text }} />
                    ))}
                  </p>
                )}
              </>
            );
          })()}
        </div>
      ))}
      <details className="more">
        <summary>More</summary>
        <NumberField
          deferred
          label="Ignore differences under"
          unit="mm"
          min={SMALLEST_SAID_RANGE[0]}
          max={SMALLEST_SAID_RANGE[1]}
          hint={`${fmt(SMALLEST_SAID_RANGE[0])} to ${fmt(SMALLEST_SAID_RANGE[1])} mm`}
          value={smallestSaid(project)}
          onChange={(v) => v !== undefined && dispatch({ type: "editDrawing", update: (p) => withSmallestSaid(p, v) })}
        />
      </details>
    </section>
  );
}

/** One row of a card: a link where it leads somewhere, with the sentence behind it in a tip that can be tapped. */
export function CardRow({ line, go }: { line: CardLine; go: (to: Go) => void }) {
  const text = line.tone === "check" ? `▲ ${line.text}` : line.text;
  const className = line.tone === "check" ? "mark warn" : line.tone === "quiet" ? "muted" : "";
  const to = line.go;
  return (
    <li>
      {to ? (
        <button type="button" className={`link ${className}`.trim()} onClick={() => go(to)}>
          {text}
        </button>
      ) : (
        <span className={className}>{text}</span>
      )}
      {line.title && <Tip entry={{ title: line.text, text: line.title }} label={`About: ${line.text}`} />}
    </li>
  );
}

/** What the list came to for a part: a few short facts, one to a row. A row that leads somewhere is a button, to the stock with the colours on or to the shapes lit in the drawing. */
function CardLines({ card, busy, workOut, bring, go }: { card: Card; busy: boolean; workOut: () => void; bring: () => void; go: (to: Go) => void }) {
  if (card.state === "nothing") return null;
  if (card.state === "notWorked" || card.state === "calledOff" || card.state === "failed" || card.state === "stale") {
    return (
      <p className="model-marks model-said">
        <span className={card.state === "failed" ? "mark warn" : "muted"}>{card.text}</span>
        {card.state === "failed" && <Tip entry={{ title: card.text, text: card.title }} label={`About: ${card.text}`} />}
        <button type="button" className="link" disabled={busy} onClick={workOut}>
          {busy ? "Working…" : card.action}
        </button>
      </p>
    );
  }
  if (card.state === "unchecked") {
    return (
      <p className="model-marks model-said">
        <Tip className="mark warn" mark={card.text} entry={{ title: card.text, text: card.title }} />
        {card.bring && (
          <button type="button" className="link" onClick={bring}>
            Bring the file…
          </button>
        )}
      </p>
    );
  }
  return (
    <ul className="model-rows">
      {card.lines.map((line) => (
        <CardRow key={line.key} line={line} go={go} />
      ))}
    </ul>
  );
}

/** A part's shapes in a line: how many, how many are lost, and the margin they were written with when the tool list now asks another. */
function ShapesLine({ design, model, margin, noted, writing }: { design: Design; model: PlacedModel; margin: number; noted?: Noted; writing: boolean }) {
  const shapes = shapesOf(design, model.id);
  const lost = shapes.filter((region) => region.feature?.lost).length;
  const written = marginOf(design, model.id);
  const count = shapes.length - lost;
  // A part of a project kept before parts had shapes has none until they are asked for: nothing is written by itself.
  const never = !partLayer(design, model.id);
  const mark = (text: string, title: string) => <Tip key={text} className="mark warn" mark={text} entry={{ title: text, text: title }} />;
  return (
    <p className="model-marks model-shapes">
      <span className="muted">{writing ? "Writing shapes…" : count === 0 ? "No shapes" : `${count} shape${count === 1 ? "" : "s"}`}</span>
      {lost > 0 && mark(`${lost} lost`, "Not in the part as it stands now, and used by a step: cut by nothing")}
      {!never && noted && holesBehind(noted, design, model.id) && mark("Holes not told apart", "Its shapes were written before the app told round holes apart by how they end: through, flat or to a point. Write the shapes anew for that.")}
      {(noted ? noteMarks(noted.notes) : []).map((m) => mark(m.text, m.title))}
      {written !== null && written !== margin && mark(`Margin ${fmt(written)} mm, now ${fmt(margin)} mm`, `Open areas run ${fmt(written)} mm into the waste. Your widest end mill now asks for ${fmt(margin)} mm: write the shapes anew for that.`)}
    </p>
  );
}
