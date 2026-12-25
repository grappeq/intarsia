// A bar held in the chucks' stepped jaws: the one number that says how it lies, the face of the jaws as a picture to tap, what a caliper
// reads across them with its tick, and the bar between the chucks drawn to scale.

import { useState } from "react";
import type { HeldOn, JawsOnBar, Project } from "../core/types";
import { barLength, setTailstock, type AxisResult } from "../state/axis";
import { farEndChoice, farEndOf } from "../state/axisFarEnd";
import { barNumber, holdDepth, holdsAsJaws, inTwoChucks, setBarNumber, setFace, setTick } from "../state/barBetween";
import { jawPicture, type JawPicture, type PictureInput } from "../state/jawPictures";
import { AXIS_DEFAULTS } from "../state/machineAxis";
import { fmt } from "../state/model";
import { useApp, useDispatch } from "../state/store";
import { useJawsOnBar } from "../state/useJawsOnBar";
import { useAxisEdit, useMaterialHeld } from "../state/useMaterialHeld";
import { useMissingLine } from "./axisLines";
import { NumberField } from "./NumberField";
import { NOT_TAKEN } from "./numberEntry";
import "./barFields.css";
import "./jaws.css";

const FACE_NAMES: Record<HeldOn, string> = { tip: "Usual", inner: "Reversed, inner", outer: "Reversed, outer", outermost: "Reversed, outermost" };

const hundredth = (v: number) => String(Math.round(v * 100) / 100);

function Picture({ picture, label, className }: { picture: JawPicture; label: string; className: string }) {
  const [x, , width] = picture.viewBox;
  return (
    <svg className={`jaw-picture ${className}`} viewBox={picture.viewBox.join(" ")} role="img" aria-label={label}>
      {picture.rects.map(({ kind, ...box }, i) => (
        <rect key={i} {...box} className={kind} />
      ))}
      {picture.paths.map((p) => (
        <path key={p.d} d={p.d} className={p.kind} />
      ))}
      {picture.sweeps.map((d) => (
        <path key={d} d={d} className="sweep" />
      ))}
      {picture.walls.map((at) => (
        <line key={at} x1={at} x2={at} y1={picture.viewBox[1]} y2={picture.viewBox[1] + picture.viewBox[3]} className="wall" />
      ))}
      <line x1={x} x2={x + width} y1={0} y2={0} className="axis" />
      {picture.dims.map((d) => (
        <g key={d.label} className="dim">
          <line x1={d.x0} x2={d.x1} y1={d.y} y2={d.y} />
          <line x1={d.x0} x2={d.x0} y1={d.y - 2} y2={d.y + 2} />
          <line x1={d.x1} x2={d.x1} y1={d.y - 2} y2={d.y + 2} />
          <text x={(d.x0 + d.x1) / 2} y={d.y - 1.5} textAnchor="middle" fontSize={picture.font}>
            {d.label}
          </text>
        </g>
      ))}
    </svg>
  );
}

const Warn = ({ line }: { line: string | null | undefined }) =>
  line ? (
    <p className="hint warn bar-line" role="alert">
      {line}
    </p>
  ) : null;

export function JawBar() {
  const { project } = useApp();
  const dispatch = useDispatch();
  const edit = useAxisEdit();
  const held = useMaterialHeld();
  const asked = useJawsOnBar(project, true);
  const [refused, setRefused] = useState<{ line: string; of: Project } | null>(null);
  const missing = useMissingLine(project, "inChuck");

  const two = inTwoChucks(project);
  const farEnd = farEndOf(project.machine.axis);
  const jaws = asked?.now ?? null;
  const hold = holdDepth(jaws);
  const number = barNumber(project);
  const label = two ? "Material between the chucks" : "Sticks out of the jaws";

  const tried = (change: (p: Project) => AxisResult) => {
    const line = edit(change);
    setRefused(line === null ? null : { line, of: project });
    return line === null ? undefined : NOT_TAKEN;
  };

  const clearance = held?.module.clearance.value ?? AXIS_DEFAULTS.clearance;
  const bar = jaws?.tickedFor?.bar;
  const half = bar ? ("diameter" in bar ? bar.diameter : Math.max(...bar.sides)) / 2 : project.base.thickness / 2;
  const long = barLength(project);
  const picture = (of: JawsOnBar, chuckOnly: boolean): JawPicture => {
    const depth = holdDepth(of) ?? 0;
    // Before the number is said, the bar as long as the drawing is drawn.
    const free = number ?? Math.max((long ?? 4 * depth) - depth * (two ? 2 : 1), 2 * depth);
    const input: PictureInput = {
      jaws: of,
      half,
      free,
      clearance,
      bodyRadius: (held?.module.chuckDiameter.value ?? AXIS_DEFAULTS.chuckDiameter) / 2,
      farEnd,
      held: !!project.base.tailstock,
      tailstockRadius: (held?.module.tailstockDiameter.value ?? AXIS_DEFAULTS.tailstockDiameter) / 2,
      chuckOnly,
    };
    return jawPicture(input);
  };
  const choice = farEndChoice(farEnd);
  // A far end said held where nothing stands there is refused, so the choice is offered there only to take it back.
  const chooses = farEnd === "tailstock" || (farEnd === "none" && !!project.base.tailstock);
  const whole = jaws && jaws.readings ? picture(jaws, false) : null;
  const what = two ? "Jaw tip to jaw tip. What is in the two chucks is added to the bar's length." : farEnd === "tailstock" && project.base.tailstock ? "Jaws' tips to the bar's end on the tailstock." : "Jaws' tips to the bar's end.";

  return (
    <>
      <div className="row bar-row">
        <NumberField
          deferred
          optional
          label={label}
          unit="mm"
          disabled={hold === null}
          value={number ?? undefined}
          onChange={(v) => (hold === null ? NOT_TAKEN : tried((p) => setBarNumber(p, v, hold)))}
          hint={what}
        />
        {chooses && (
          <div className="field">
            <span className="field-label">{choice.label}</span>
            <span className="seg wrap" role="group" aria-label={choice.label}>
              {([true, false] as const).map((on) => (
                <button key={String(on)} type="button" aria-pressed={!!project.base.tailstock === on} onClick={() => tried((p) => setTailstock(p, on))}>
                  {on ? choice.held : "Free"}
                </button>
              ))}
            </span>
          </div>
        )}
      </div>
      {/* The core's line asks what sticks out of the jaws: with two chucks the field asks something else. */}
      <Warn line={refused?.of === project ? refused.line : missing !== null && two ? "The material between the chucks is not said. No step is cut on the axis without it." : missing} />
      {hold !== null && number !== null && !holdsAsJaws(project, hold) && (
        <p className="hint warn bar-line" role="alert">
          What is said to be in the chucks is not the {fmt(hold)} mm the jaws let in.{" "}
          <button type="button" className="link" onClick={() => tried((p) => setBarNumber(p, number, hold))}>
            Put it so
          </button>
        </p>
      )}
      <Warn line={held?.swingWarning} />
      {jaws && (
        <>
          <span className="field-label">How the jaws hold it</span>
          <div className="jaw-faces" role="group" aria-label="How the jaws hold the bar">
            {jaws.faces.map((on) => {
              const face = asked!.byFace[on];
              return (
                <button
                  key={on}
                  type="button"
                  className={face?.rangeWarning ? "unfit" : undefined}
                  aria-pressed={jaws.heldOn === on}
                  onClick={() => jaws.heldOn !== on && tried((p) => setFace(p, on, holdDepth(face)))}
                >
                  {face?.readings && <Picture picture={picture(face, true)} label={`The jaws: ${FACE_NAMES[on]}`} className="face" />}
                  <span>{FACE_NAMES[on]}</span>
                </button>
              );
            })}
          </div>
          <Warn line={jaws.rangeWarning} />
          {jaws.readings && (
            <>
              <label className="jaw-tick">
                <input type="checkbox" checked={jaws.checked} onChange={(e) => dispatch({ type: "updateProject", update: (p) => setTick(p, jaws, e.target.checked) })} />
                <span>
                  A caliper across the jaws, from the tips back, reads <b>{jaws.readings.map(hundredth).join(", ")}</b> mm
                </span>
              </label>
              {!jaws.checked && <Warn line="Not ticked. No file is given for this bar." />}
            </>
          )}
        </>
      )}
      {whole && (
        <>
          <Picture picture={whole} label={two ? "The bar from the side, between the two chucks" : "The bar from the side, in the chuck's jaws"} className="whole" />
          <p className="jaw-legend">
            <span>
              <i className="off" />
              past the tips: no tool, no collet
            </span>
            <span>
              <i className="sweep" />
              the housing stays above
            </span>
            <span>
              <i className="held" />
              gripped, never cut
            </span>
          </p>
          <p className="hint">
            {fmt(clearance)} mm are kept off the jaws' tips and above each step.
            {jaws!.mostIn !== null && ` The bar goes in no further than ${fmt(jaws!.mostIn)} mm behind the tips.`}
            {long !== null && number !== null && ` The bar is ${fmt(long)} mm long.`} Y0 and Z0 are on the axis.
          </p>
        </>
      )}
    </>
  );
}
