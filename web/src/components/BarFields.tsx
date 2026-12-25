// The stock's settings for material held on the 4th axis: where it is held, the bar's shape and sizes, its picture from the side,
// how far it sticks out of the jaws and what its far end is on.

import { useState } from "react";
import type { Design, Project } from "../core/types";
import { barSwitchNote, noteStands, type SwitchNote } from "../state/axisFit";
import { farEndChoice, farEndOf } from "../state/axisFarEnd";
import { hasJaws } from "../state/axisJaws";
import { sweepsUnsaid } from "../state/axisScreen";
import { barStale, mended, setInFarChuck } from "../state/barStale";
import { barLength, setBarDiameter, setBarShape, setSticksOut, setTailstock, sized, sticksOut, holdOn, type AxisResult } from "../state/axis";
import { beginStartFace, endStartFace } from "../state/startFace";
import { fmt } from "../state/model";
import { useApp } from "../state/store";
import { useAxisEdit, useMaterialHeld } from "../state/useMaterialHeld";
import { useMissingLine } from "./axisLines";
import { Tip } from "./HelpTip";
import { JawBar, StaleLine } from "./JawFaces";
import { barNote, barSideLabel, barSizes, heldPicture, PICTURE, type BarSize, type Box } from "./barPicture";
import { NumberField } from "./NumberField";
import { NOT_TAKEN } from "./numberEntry";
import { ReachLayer, ReachRow, useReachShown } from "./ReachRow";
import "./barFields.css";
import "./jaws.css";

/** A change of the bar, and the line it was refused with: said until the project changes. */
function useTried(): [string | null, (change: (project: Project) => AxisResult) => typeof NOT_TAKEN | void] {
  const { project } = useApp();
  const edit = useAxisEdit();
  const [said, setSaid] = useState<{ line: string; of: Project } | null>(null);
  const tried = (change: (project: Project) => AxisResult) => {
    const line = edit(change);
    setSaid(line === null ? null : { line, of: project });
    return line === null ? undefined : NOT_TAKEN;
  };
  return [said?.of === project ? said.line : null, tried];
}

const Refused = ({ line }: { line: string | null }) =>
  line === null ? null : (
    <p className="hint warn bar-line" role="alert">
      {line}
    </p>
  );

function Choice<T extends string>(props: { label: string; value: T; options: [T, string][]; onChange: (value: T) => void }) {
  return (
    <div className="field">
      <span className="field-label">{props.label}</span>
      <span className="seg wrap" role="group" aria-label={props.label}>
        {props.options.map(([value, text]) => (
          <button key={value} type="button" aria-pressed={value === props.value} onClick={() => value !== props.value && props.onChange(value)}>
            {text}
          </button>
        ))}
      </span>
    </div>
  );
}

/** "Held", and on the axis the bar's shape. */
export function HeldFields() {
  const { project } = useApp();
  const [heldLine, hold] = useTried();
  const [barLine, shape] = useTried();
  // What the last change of the bar's shape made of its width, said while the bar is as that change left it.
  const [note, setNote] = useState<SwitchNote | null>(null);
  const axis = project.base.held === "axis";
  return (
    <>
      <Choice
        label="Held"
        value={axis ? "axis" : "bed"}
        options={[
          ["bed", "On the bed"],
          ["axis", "On the 4th axis"],
        ]}
        onChange={(held) => {
          if (hold((p) => holdOn(p, held))) return;
          // The face of the jaws is chosen by the bar's size, in `JawBar`.
          if (held === "axis") beginStartFace(project.id);
          else endStartFace(project.id);
        }}
      />
      <Refused line={heldLine} />
      {axis && (
        <>
          <Choice
            label="Bar"
            value={project.base.bar === "round" ? "round" : "rectangular"}
            options={[
              ["rectangular", "Rectangular"],
              ["round", "Round"],
            ]}
            onChange={(bar) => {
              const line = barSwitchNote(project, bar);
              const refused = shape((p) => setBarShape(p, bar));
              setNote(line === null || refused ? null : { line, bar, thickness: project.base.thickness });
            }}
          />
          <Refused line={barLine} />
          {note && noteStands(note, project) && (
            <p className="hint" role="status">
              {note.line}
            </p>
          )}
        </>
      )}
    </>
  );
}

/** The sizes of the bar on the axis, in place of those of a board. */
export function BarSizes(props: { design: Design; onDesign: (change: Partial<Design>) => void; onThickness: (thickness: number) => void }) {
  const { project } = useApp();
  const [line, tried] = useTried();
  const [refused, setRefused] = useState<{ line: string; of: Project } | null>(null);
  const round = (v: number) => Math.round(v * 100) / 100;
  // A size the bar cannot have is said here and not handed on.
  const take = (size: Parameters<typeof sized>[1], apply: () => void) => {
    const made = sized(project, size);
    setRefused("refused" in made ? { line: made.refused, of: project } : null);
    if ("refused" in made) return NOT_TAKEN;
    apply();
  };
  // With jaws the length follows the bar's one number (`JawBar`).
  const jawTyped = project.base.held === "axis" && hasJaws(project.machine.axis);
  const field = (size: BarSize) => {
    switch (size) {
      case "length":
        return <NumberField key={size} deferred label="Length (X)" unit="mm" min={1} value={round(props.design.width)} onChange={(v) => v !== undefined && take({ width: v }, () => props.onDesign({ width: v }))} />;
      case "width":
        return <NumberField key={size} deferred label="Width (Y)" unit="mm" min={1} value={round(props.design.height)} onChange={(v) => v !== undefined && take({ height: v }, () => props.onDesign({ height: v }))} />;
      case "thickness":
        return <NumberField key={size} deferred label="Thickness" unit="mm" min={0.1} value={project.base.thickness} onChange={(v) => v !== undefined && take({ thickness: v }, () => props.onThickness(v))} />;
      case "diameter":
        return <NumberField key={size} deferred label="Diameter" unit="mm" min={0.1} value={project.base.thickness} onChange={(v) => (v === undefined ? undefined : tried((p) => setBarDiameter(p, v)))} />;
    }
  };
  return (
    <>
      <div className="row">
        {barSizes(project.base.bar === "round" ? "round" : "rectangular")
          .filter((size) => !(jawTyped && size === "length"))
          .map(field)}
      </div>
      <Refused line={line ?? (refused?.of === project ? refused.line : null)} />
    </>
  );
}

const Rect = ({ box, className }: { box: Box; className: string }) => <rect {...box} className={className} />;

function BarSide() {
  const held = useMaterialHeld();
  const { project } = useApp();
  const reach = useReachShown();
  // With a reach shown the bar is drawn as it lies for it, so that the shading starts at its surface.
  const seen = reach.reach ? 2 * reach.reach.axisDepth : undefined;
  const picture = held && heldPicture(held, project.base.thickness, seen);
  if (!picture) return null;
  // Here X 0 of the core, the bar's end in the chuck, is where the bar is drawn from, and its height stands for how far across it is.
  const frame = { originX: picture.bar.x, kx: picture.bar.width / (held.length ?? 1), axisY: PICTURE.axis, ky: picture.bar.height / (seen ?? held.diameter ?? project.base.thickness), font: 11 };
  const { chuck, jaws, bar, tailstock, secondChuck } = picture;
  return (
    <>
    <svg className="bar-side" viewBox={`0 0 ${PICTURE.width} ${PICTURE.height}`} role="img" aria-label={barSideLabel(picture)}>
      <Rect box={chuck} className="bar-metal" />
      <Rect box={jaws} className="bar-metal" />
      {secondChuck && (
        <>
          <Rect box={secondChuck.chuck} className="bar-metal" />
          <Rect box={secondChuck.jaws} className="bar-metal" />
        </>
      )}
      <Rect box={bar} className="bar-stock" />
      {picture.held && <Rect box={picture.held} className="bar-held" />}
      {secondChuck?.held && <Rect box={secondChuck.held} className="bar-held" />}
      {tailstock && (
        <>
          <path d={tailstock.centre} className="bar-metal" />
          <Rect box={tailstock.body} className="bar-metal" />
        </>
      )}
      {secondChuck && (
        <>
          <text x={secondChuck.chuck.x + secondChuck.chuck.width / 2} y={22} textAnchor="middle">
            chuck
          </text>
          <text x={secondChuck.jaws.x + secondChuck.jaws.width / 2} y={secondChuck.jaws.y - 4} textAnchor="middle">
            jaws
          </text>
        </>
      )}
      <ReachLayer shown={reach} frame={frame} />
      <line x1={10} y1={PICTURE.axis} x2={PICTURE.width - 10} y2={PICTURE.axis} className="bar-axis" />
      <text x={chuck.x + chuck.width / 2} y={22} textAnchor="middle">
        chuck
      </text>
      <text x={jaws.x + jaws.width / 2} y={jaws.y - 4} textAnchor="middle">
        jaws
      </text>
      {tailstock && (
        <text x={tailstock.body.x + tailstock.body.width / 2} y={76} textAnchor="middle">
          tailstock
        </text>
      )}
      {picture.dimensions.map((d) => (
        <g key={`${d.x0} ${d.y}`} className="bar-dim">
          <line x1={d.x0} y1={d.y} x2={d.x1} y2={d.y} />
          <line x1={d.x0} y1={d.y - 4} x2={d.x0} y2={d.y + 4} />
          <line x1={d.x1} y1={d.y - 4} x2={d.x1} y2={d.y + 4} />
          <text x={(d.x0 + d.x1) / 2} y={d.y - 3} textAnchor="middle">
            {d.label}
          </text>
        </g>
      ))}
    </svg>
    <ReachRow shown={reach} />
    </>
  );
}

/** Under the sizes of a bar on the axis: its picture, what sticks out, the free end, and the note. */
export function BarBelow() {
  const { project } = useApp();
  const [outLine, out] = useTried();
  const [endLine, end] = useTried();
  const missing = useMissingLine(project, "inChuck");
  const [secondLine, second] = useTried();
  const [staleLine, put] = useTried();
  const sweepLine = useMissingLine(project, "sweep");
  const farSweepLine = useMissingLine(project, "farSweep");
  const unsaid = sweepsUnsaid(project.machine.axis);
  const why = sweepLine ?? farSweepLine;
  const farEnd = farEndOf(project.machine.axis);
  const far = farEndChoice(farEnd);
  const held = useMaterialHeld();
  if (hasJaws(project.machine.axis)) return <JawBar />;
  const stale = barStale(project, null);
  const long = barLength(project);
  const { inChuck, inFarChuck } = project.base;
  const between = long !== null && inChuck !== undefined && inFarChuck !== undefined && long - inChuck - inFarChuck > 0 ? long - inChuck - inFarChuck : null;
  return (
    <>
      <BarSide />
      <div className={farEnd === "chuck" ? "row bar-row two-chucks" : "row bar-row"}>
        <NumberField deferred optional label="Sticks out of the jaws" unit="mm" value={sticksOut(project) ?? undefined} retake={stale !== null} onChange={(v) => out((p) => setSticksOut(mended(p), v))} />
        {farEnd === "chuck" && (
          <NumberField
            deferred
            optional
            label="In the second chuck's jaws"
            unit="mm"
            value={inFarChuck}
            onChange={(v) => second((p) => setInFarChuck(p, v))}
            hint={between === null ? undefined : `${fmt(Math.round(between * 1000) / 1000)} mm free between the chucks`}
          />
        )}
        <Choice
          label={far.label}
          value={project.base.tailstock ? "tailstock" : "free"}
          options={[
            ["tailstock", far.held],
            ["free", "Free"],
          ]}
          onChange={(to) => end((p) => setTailstock(p, to === "tailstock"))}
        />
      </div>
      <Refused line={outLine ?? missing} />
      <Refused line={endLine} />
      <Refused line={secondLine ?? staleLine} />
      <StaleLine stale={stale} put={put} />
      <Refused line={held?.swingWarning ?? null} />
      <p className="hint">{barNote(project.base.inChuck)}</p>
      {unsaid === null ? (
        <p className="hint">No jaws: each chuck counts as one cylinder, as wide as its sweep.</p>
      ) : (
        <p className="hint warn bar-line" role="alert">
          {unsaid} {why && <Tip entry={{ title: "Why", text: why }} />}
        </p>
      )}
    </>
  );
}
