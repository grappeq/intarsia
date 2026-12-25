// A bar held in the chucks' stepped jaws: the one number that says how it lies, the face of the jaws as a picture to tap, what a caliper
// reads across them with its tick, and the bar between the chucks drawn to scale.

import { useEffect, useState, type ReactNode } from "react";
import type { HeldOn, JawsOnBar, Project } from "../core/types";
import { barLength, setTailstock, type AxisResult } from "../state/axis";
import { farEndChoice, farEndOf } from "../state/axisFarEnd";
import { barNumber, holdDepth, inTwoChucks, readingSpans, setBarNumber, setFace, tickAction } from "../state/barBetween";
import { barStale, type BarStale } from "../state/barStale";
import { jawPicture, type JawPicture, type PictureInput } from "../state/jawPictures";
import { AXIS_DEFAULTS } from "../state/machineAxis";
import { fmt } from "../state/model";
import { endStartFace, startFaceNow } from "../state/startFace";
import { useApp, useDispatch } from "../state/store";
import { useJawsOnBar } from "../state/useJawsOnBar";
import { useAxisEdit, useMaterialHeld } from "../state/useMaterialHeld";
import { useMissingLine } from "./axisLines";
import { HelpTip } from "./HelpTip";
import { NumberField } from "./NumberField";
import { NOT_TAKEN } from "./numberEntry";
import { ReachLayer, ReachRow, useReachShown } from "./ReachRow";
import "./barFields.css";
import "./jaws.css";

const FACE_NAMES: Record<HeldOn, string> = { tip: "Usual", inner: "Reversed, inner", outer: "Reversed, outer", outermost: "Reversed, outermost" };

function Picture({ picture, label, className, children }: { picture: JawPicture; label: string; className: string; children?: ReactNode }) {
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
      {children}
      {picture.walls.map((at) => (
        <line key={at} x1={at} x2={at} y1={picture.viewBox[1]} y2={picture.viewBox[1] + picture.viewBox[3]} className="wall" />
      ))}
      <line x1={x} x2={x + width} y1={0} y2={0} className="axis" />
      {picture.dims.map((d) => (
        <g key={d.label} className="dim">
          <line x1={d.x0} x2={d.x1} y1={d.y} y2={d.y} />
          <line x1={d.x0} x2={d.x0} y1={d.y - 2} y2={d.y + 2} />
          <line x1={d.x1} x2={d.x1} y1={d.y - 2} y2={d.y + 2} />
          <text x={d.textX ?? (d.x0 + d.x1) / 2} y={d.y - 1.5} textAnchor={d.textX === undefined ? "middle" : "start"} fontSize={picture.font}>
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

/** What the bar still says that the machine no longer fits, with the button that puts it right. */
export function StaleLine({ stale, put }: { stale: BarStale | null; put: (change: BarStale["put"]) => unknown }) {
  return stale ? (
    <p className="hint warn bar-line" role="alert">
      {stale.line}{" "}
      <button type="button" className="link" onClick={() => put(stale.put)}>
        {stale.button}
      </button>
    </p>
  ) : null;
}

export function JawBar() {
  const { project } = useApp();
  const dispatch = useDispatch();
  const edit = useAxisEdit();
  const held = useMaterialHeld();
  const asked = useJawsOnBar(project, true);
  const [refused, setRefused] = useState<{ line: string; of: Project } | null>(null);
  const missing = useMissingLine(project, "inChuck");
  const reach = useReachShown();

  const two = inTwoChucks(project);
  const farEnd = farEndOf(project.machine.axis);
  const jaws = asked?.now ?? null;
  const face = project.base.heldOn ?? "tip";
  // The answer before stays while a change is asked: nothing is made of it until it is of the face on the bar.
  const current = jaws !== null && jaws.heldOn === face;
  const hold = current ? holdDepth(jaws) : null;
  const number = barNumber(project);
  const label = two ? "Material between the chucks" : "Sticks out of the jaws";

  const tried = (change: (p: Project) => AxisResult) => {
    const line = edit(change);
    setRefused(line === null ? null : { line, of: project });
    return line === null ? undefined : NOT_TAKEN;
  };

  // A bar newly put on the axis starts on the face the core offers, which its size says.
  const offered = current ? jaws.startsOn : null;
  useEffect(() => {
    const on = offered === null ? null : startFaceNow(project, offered);
    if (on !== null) tried((p) => setFace(p, on, holdDepth(asked?.byFace[on])));
    // Only the offer is followed: a change the user makes is left alone.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [offered]);

  const stale = barStale(project, hold);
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
      // The whole bar is drawn as it lies for the reach shown; a face's picture stays as the jaws grip it.
      seen: chuckOnly ? undefined : reach.reach?.axisDepth,
      free,
      said: number !== null,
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
  const what = two ? "Jaw tip to jaw tip." : farEnd === "tailstock" && project.base.tailstock ? "Jaws' tips to the bar's end on the tailstock." : "Jaws' tips to the bar's end.";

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
          help={two ? "barBetween" : undefined}
          retake={stale !== null}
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
      {/* The core's line asks what sticks out of the jaws: with two chucks the field asks something else, empty too where only the second chuck's stretch is not said. */}
      <Warn line={refused?.of === project ? refused.line : two ? (number === null ? "The material between the chucks is not said: no step is cut on the axis." : null) : missing} />
      <StaleLine stale={stale} put={tried} />
      <Warn line={held?.swingWarning} />
      {jaws && (
        <>
          <span className="field-label">How the jaws hold it</span>
          <div className="jaw-faces" role="group" aria-label="How the jaws hold the bar">
            {jaws.faces.map((on) => {
              const answer = asked!.byFace[on];
              return (
                <button
                  key={on}
                  type="button"
                  className={answer?.rangeWarning ? "unfit" : undefined}
                  aria-pressed={face === on}
                  onClick={() => {
                    endStartFace(project.id);
                    if (face !== on) tried((p) => setFace(p, on, holdDepth(answer)));
                  }}
                >
                  {answer?.readings && <Picture picture={picture(answer, true)} label={`The jaws: ${FACE_NAMES[on]}`} className="face" />}
                  <span>{FACE_NAMES[on]}</span>
                </button>
              );
            })}
          </div>
          <Warn line={jaws.rangeWarning} />
          {jaws.readings && (
            <>
              <div className="jaw-tick-row">
                <label className="jaw-tick">
                  <input
                    type="checkbox"
                    checked={jaws.checked}
                    disabled={!current}
                    onChange={(e) => {
                      endStartFace(project.id);
                      dispatch(tickAction(jaws, e.target));
                    }}
                  />
                  <span>
                    A caliper across the jaws, from the tips back, reads <b>{readingSpans(jaws.readings)}</b> mm
                  </span>
                </label>
                <HelpTip topic="jawReadings" />
              </div>
              <p className="hint bar-line">Less than that: check which face holds the bar.</p>
              {current && !jaws.checked && (
                <Warn line={project.base.jawsChecked ? "The tick was for another jaw, face or bar: no file until it is measured again." : "Not ticked: no file for this bar."} />
              )}
            </>
          )}
        </>
      )}
      {whole && (
        <>
          <Picture picture={whole} label={two ? "The bar from the side, between the two chucks" : "The bar from the side, in the chuck's jaws"} className="whole">
            {/* The picture has the jaws' tips at x 0, where the core's first stretch begins. */}
            <ReachLayer shown={reach} frame={{ originX: -(reach.reach?.stretches[0]?.from ?? 0), kx: 1, axisY: 0, ky: 1, font: whole.font }} />
          </Picture>
          <ReachRow shown={reach} />
          <p className="jaw-legend">
            <span>
              <i className="off" />
              past the tips: no tool, no collet
            </span>
            <span>
              <i className="sweep" />
              what the jaws and the chuck sweep
            </span>
            <span>
              <i className="held" />
              gripped, never cut
            </span>
            {reach.reach && (
              <>
                <span>
                  <i className="reach" />
                  how deep this bit cuts
                </span>
                <span>
                  <i className="nocut" />
                  no cut
                </span>
              </>
            )}
          </p>
          <p className="hint">
            {[
              long !== null && number !== null && `Bar ${fmt(long)} mm long`,
              jaws!.mostIn !== null && `in ${fmt(jaws!.mostIn)} mm at most`,
              `${fmt(clearance)} mm kept off the jaws`,
              "Y0, Z0 on the axis",
            ]
              .filter(Boolean)
              .join(" · ")}
          </p>
        </>
      )}
    </>
  );
}
