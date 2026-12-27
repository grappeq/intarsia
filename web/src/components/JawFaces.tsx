// A bar held in the chucks' stepped jaws: the face of the jaws as a picture to tap, where a caliper is held across them behind a "?",
// and the bar drawn to scale from the jaws' tips. Its length is typed above (`LengthField`).

import { useEffect, useState, type ReactNode } from "react";
import type { HeldOn, JawsOnBar, Project } from "../core/types";
import { barLength, setFace, type AxisResult } from "../state/axis";
import { farEndOf } from "../state/axisFarEnd";
import { holdDepth } from "../state/axisJaws";
import type { BarStale } from "../state/barStale";
import { inTwoChucks } from "../state/barWords";
import { jawPicture, type JawPicture, type PictureInput } from "../state/jawPictures";
import { AXIS_DEFAULTS } from "../state/machineAxis";
import { fmt } from "../state/model";
import { endStartFace, startFaceNow, startFaceRefused } from "../state/startFace";
import { useApp } from "../state/store";
import { useJawsOnBar } from "../state/useJawsOnBar";
import { useAxisEdit, useMaterialHeld } from "../state/useMaterialHeld";
import { HelpTip } from "./HelpTip";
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
      {picture.calipers.map((c) => (
        <g key={c.at}>
          <path d={`M${c.at} ${-c.half}V${c.half}M${c.at - 1.5} ${-c.half}h3M${c.at - 1.5} ${c.half}h3`} className="caliper" />
          <text x={c.at + 2} y={-c.half} dominantBaseline="central" fontSize={picture.font} className="caliper-reading">
            {c.label}
          </text>
        </g>
      ))}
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
  const edit = useAxisEdit();
  const held = useMaterialHeld();
  const asked = useJawsOnBar(project, true);
  const [refused, setRefused] = useState<{ line: string; of: Project } | null>(null);
  const reach = useReachShown();

  const two = inTwoChucks(project);
  const farEnd = farEndOf(project.machine.axis);
  const jaws = asked?.now ?? null;
  const face = project.base.heldOn ?? "tip";
  // The answer before stays while a change is asked: nothing is made of it until it is of the face on the bar.
  const current = jaws !== null && jaws.heldOn === face;

  const tried = (change: (p: Project) => AxisResult) => {
    const line = edit(change);
    setRefused(line === null ? null : { line, of: project });
    return line === null;
  };

  // A bar newly put on the axis starts on the face the core offers, which its size says.
  const offered = current ? jaws.startsOn : null;
  useEffect(() => {
    const on = offered === null ? null : startFaceNow(project, offered);
    if (on !== null && !tried((p) => setFace(p, on))) startFaceRefused(project);
    // Only the offer is followed: a change the user makes is left alone.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [offered]);

  const clearance = held?.module.clearance.value ?? AXIS_DEFAULTS.clearance;
  const long = barLength(project);
  const said = !project.base.lengthNotSaid && long !== null;
  const picture = (of: JawsOnBar, chuckOnly: boolean, caliper = false): JawPicture => {
    const depth = holdDepth(of) ?? 0;
    // The bar between the jaws; before the length is said, as long as the page.
    const free = long ?? 4 * depth;
    const input: PictureInput = {
      jaws: of,
      half: of.gripped ?? project.base.thickness / 2,
      // The whole bar is drawn as it lies for the reach shown; a face's picture stays as the jaws grip it.
      seen: chuckOnly ? undefined : reach.reach?.axisDepth,
      free,
      said,
      clearance,
      bodyRadius: (held?.module.chuckDiameter.value ?? AXIS_DEFAULTS.chuckDiameter) / 2,
      farEnd,
      held: project.base.farEnd !== undefined,
      tailstockRadius: (held?.module.tailstockDiameter.value ?? AXIS_DEFAULTS.tailstockDiameter) / 2,
      chuckOnly,
      caliper,
    };
    return jawPicture(input);
  };
  const whole = jaws && jaws.readings ? picture(jaws, false) : null;

  return (
    <>
      <Warn line={refused?.of === project ? refused.line : null} />
      <Warn line={held?.swingWarning} />
      {jaws && (
        <>
          <span className="field-label jaw-hold">
            How the jaws hold it
            {jaws.readings && <HelpTip topic="jawReadings" picture={<Picture picture={picture(jaws, true, true)} label="A caliper across the jaws, where it is held" className="caliper-card" />} />}
          </span>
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
                    if (face !== on) tried((p) => setFace(p, on));
                  }}
                >
                  {answer?.readings && <Picture picture={picture(answer, true)} label={`The jaws: ${FACE_NAMES[on]}`} className="face" />}
                  <span>{FACE_NAMES[on]}</span>
                </button>
              );
            })}
          </div>
          <Warn line={jaws.rangeWarning} />
        </>
      )}
      {whole && (
        <>
          <Picture picture={whole} label={two ? "The bar from the side, between the two chucks" : "The bar from the side, in the chuck's jaws"} className="whole">
            {/* The picture has the jaws' tips at x 0, where the core's first stretch begins. */}
            <ReachLayer shown={reach} frame={{ originX: 0, kx: 1, axisY: 0, ky: 1, font: whole.font }} />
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
              gripped, never cut, not stock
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
            {["X 0 at the jaws' tips", `${fmt(clearance)} mm kept off the jaws`, "Y0, Z0 on the axis"].join(" · ")}
          </p>
        </>
      )}
    </>
  );
}
