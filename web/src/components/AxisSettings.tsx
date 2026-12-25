// The "4th axis" settings of the machine, in four groups, each with its pictures: the module with what is at its far end, the chucks'
// jaws, the spindle, and the heights and the back; the limits and A are folded away. A default stands in its field until a number is
// typed, marked with where it comes from. A value the module cannot have is not kept.

import { useState, type ReactNode } from "react";
import type { FarEnd, Machine } from "../core/types";
import { farEndOf, withFarEnd } from "../state/axisFarEnd";
import { screenShows } from "../state/axisScreen";
import { withAxisSize, type AxisSize } from "../state/machineAxis";
import { fmt, MACHINE_HOLDING, MOST_HOUSING_SIDE, withMachineChange } from "../state/model";
import { useApp, useDispatch } from "../state/store";
import { useMissingLine } from "./axisLines";
import { HeightPictures, ModulePicture, SpindlePicture, TurnPicture } from "./AxisPictures";
import { defaultMark, housingMark, linesAfterEntry, overSaid, SIZE_ROWS, sizeSaid, withLine, type OverKey, type SizeLines } from "./axisSettingsRows";
import { Num } from "./Cells";
import { HelpTip, Tip } from "./HelpTip";
import { JawRows } from "./JawRows";
import { NOT_TAKEN } from "./numberEntry";
import "./axisSettings.css";
import "./jaws.css";

function Row(props: { label: string; children: ReactNode; what?: ReactNode }) {
  return (
    <tr>
      <th scope="row">{props.label}</th>
      <td className="set-val">{props.children}</td>
      <td className="set-what">{props.what}</td>
    </tr>
  );
}

const Group = ({ title, picture, children }: { title: string; picture?: ReactNode; children: ReactNode }) => (
  <>
    <h4>{title}</h4>
    {picture}
    <table className="set-table">
      <tbody>{children}</tbody>
    </table>
  </>
);

const FAR_CHOICES: [FarEnd, string][] = [
  ["tailstock", "Tailstock"],
  ["chuck", "Second chuck"],
  ["none", "Nothing"],
];

/** Why the height has no default, behind its "?"; the core's line for a step on the axis where it has one. */
const HEIGHT_WHY = "From the flat bottom of the collet, where the tool comes out, straight down to the axis. No step is cut on the 4th axis without it.";

function HeightWhy() {
  const { project } = useApp();
  const line = useMissingLine(project, "axisBelowTop");
  return <Tip entry={{ title: "Axis below the collet", text: line ?? HEIGHT_WHY }} />;
}

export function AxisSettings() {
  const { machine } = useApp();
  const dispatch = useDispatch();
  const [refused, setRefused] = useState<SizeLines>({});
  const set = (size: AxisSize, value: number | undefined) => {
    const made = withAxisSize(machine, size, value);
    setRefused((lines) => withLine(lines, size, "refused" in made ? made.refused : null));
    if ("refused" in made) return NOT_TAKEN;
    dispatch({ type: "setMachine", machine: made.machine });
  };
  const change = (part: Partial<Machine>) => dispatch({ type: "setMachine", machine: withMachineChange(machine, part) });
  const marked = (text: string | null) => text !== null && <span className="axis-unmeasured">{text}</span>;
  const mark = (size: AxisSize, standard: string | undefined) => (
    <>
      {marked(defaultMark(machine.axis, size))}
      {sizeSaid(machine.axis, size).typed && standard !== undefined && (
        <button type="button" className="link set-own" onClick={() => set(size, undefined)}>
          Put back {standard}
        </button>
      )}
      {refused[size] !== undefined && (
        <span className="axis-line" role="alert">
          {refused[size]}
        </span>
      )}
    </>
  );
  /** A field of a size with its default shown in it until it is typed. */
  const field = (size: AxisSize, label: string, unit: string, min?: number, max?: number) => (
    // Emptied, a size with no default is not typed; the others keep what they had. A value out of range is refused in the module's own line.
    <Num
      key={size}
      deferred
      label={label}
      unit={unit}
      min={min}
      max={max}
      optional={size === "axisBelowTop" || size === "backY"}
      // A default shown becomes the user's own when they type it.
      retake={!sizeSaid(machine.axis, size).typed}
      value={sizeSaid(machine.axis, size).value}
      onChange={(v) => set(size, v)}
      onEntry={(kind) => setRefused((lines) => linesAfterEntry(lines, size, kind))}
    />
  );
  const sized = (size: AxisSize, label: string, unit: string, what?: ReactNode) => {
    const said = sizeSaid(machine.axis, size);
    return (
      <Row
        label={label}
        what={
          <>
            {what}
            {mark(size, said.standard === undefined ? undefined : fmt(said.standard))}
          </>
        }
      >
        {field(size, label, unit)}
      </Row>
    );
  };
  const label = (size: AxisSize) => SIZE_ROWS.find((row) => row.size === size)!.label;
  const sign = sizeSaid(machine.axis, "aSign");
  const signs: [1 | -1, string][] = [
    [1, "The back comes up"],
    [-1, "The front comes up"],
  ];
  const far = farEndOf(machine.axis);
  const shows = screenShows(machine.axis);
  const hold = MACHINE_HOLDING;
  const SMALL = 0.001;
  /** A field of what stands over the bit, with its default shown in it until it is typed; emptied, it keeps what it had. */
  const over = (key: OverKey, label: string, unit: string, max: number) => {
    const said = overSaid(machine, key);
    return <Num deferred retake={!said.typed} label={label} unit={unit} min={SMALL} max={max} value={said.value} onChange={(v) => change({ [key]: v })} />;
  };
  const putBack = (key: OverKey, to = "") => {
    const said = overSaid(machine, key);
    return (
      said.typed && (
        <button type="button" className="link set-own" onClick={() => change({ [key]: undefined })}>
          Put back {fmt(said.standard)}
          {to}
          {/* The collet's two sizes are the bed's too, and the housing's width is kept only with the collet's height. */}
          {(key === "holderDiameter" || key === "holderHeight") && " (empties it for the bed too"}
          {key === "holderHeight" && machine.spindleDiameter !== undefined && ", and the housing width"}
          {(key === "holderDiameter" || key === "holderHeight") && ")"}
        </button>
      )
    );
  };
  const collet = (key: "holderDiameter" | "holderHeight", label: string, name: string) => (
    <Row
      label={label}
      what={
        <>
          {marked(overSaid(machine, key).mark)}
          {putBack(key)}
        </>
      }
    >
      {over(key, name, "mm", hold[key === "holderDiameter" ? "holderDiameter" : "holderHeight"].max)}
    </Row>
  );

  return (
    <section className="block axis-settings">
      <h3>4th axis</h3>
      <Group title="The module" picture={<ModulePicture farEnd={far} />}>
        {sized("jawsFace", label("jawsFace"), "mm")}
        <Row label="Far end">
          <span className="seg wrap far-end" role="group" aria-label="Far end">
            {FAR_CHOICES.map(([value, text]) => (
              <button
                key={value}
                type="button"
                aria-pressed={far === value}
                onClick={() => {
                  const made = withFarEnd(machine, value);
                  if (far !== value && !("refused" in made)) dispatch({ type: "setMachine", machine: made.machine });
                }}
              >
                {text}
              </button>
            ))}
          </span>
        </Row>
        {shows.tailstockBody && sized("tailstockDiameter", label("tailstockDiameter"), "mm across")}
        {sized("clearance", "Kept off the chucks", "mm")}
      </Group>
      <JawRows />
      <Group title="The spindle" picture={<SpindlePicture />}>
        {collet("holderDiameter", "Collet, across", "Collet across")}
        {collet("holderHeight", "Collet's bottom below the housing", "Collet's bottom below the housing")}
        <Row
          label="Housing, from the tool's middle"
          what={
            <>
              {marked(housingMark(machine))} <HelpTip topic="axisHousingSides" />
              {putBack("spindleLeft", " left")}
              {putBack("spindleRight", " right")}
            </>
          }
        >
          <span className="pair">
            {over("spindleLeft", "Housing to the left", "mm left", MOST_HOUSING_SIDE)}
            {over("spindleRight", "Housing to the right", "mm right", MOST_HOUSING_SIDE)}
          </span>
        </Row>
      </Group>
      <Group title="Heights and the back" picture={<HeightPictures />}>
        <Row
          label={label("axisBelowTop")}
          what={
            <>
              {!sizeSaid(machine.axis, "axisBelowTop").typed && <span className="axis-measure">measure it</span>} With a rule: it sets every depth. <HeightWhy />
              {mark("axisBelowTop", undefined)}
            </>
          }
        >
          {field("axisBelowTop", label("axisBelowTop"), "mm")}
        </Row>
        <Row
          label="The back: Y behind the module"
          what={
            <>
              {mark("backY", fmt(sizeSaid(machine.axis, "backY").standard!))} {sizeSaid(machine.axis, "backY").typed ? "As the Controller shows it, 0 or less." : "Where the machine parks itself."} <HelpTip topic="axisBack" />
            </>
          }
        >
          {field("backY", "Where the back is", "mm", -1000, 0)}
        </Row>
      </Group>
      <details>
        <summary>Limits and the A axis</summary>
        <TurnPicture />
        <table className="set-table">
          <tbody>
            {sized("longestBar", "Longest bar", "mm")}
            {sized("widestBar", "Widest bar with no warning", "mm across")}
            <Row label="At A90" what={mark("aSign", "the default")}>
              <span className="seg axis-signs" role="group" aria-label="At A90">
                {signs.map(([value, text]) => (
                  <button key={value} type="button" aria-pressed={sign.value === value} onClick={() => set("aSign", value)}>
                    {text}
                  </button>
                ))}
              </span>
            </Row>
            {sized("turnRate", label("turnRate"), "° a minute")}
          </tbody>
        </table>
      </details>
      <p className="hint">Defaults are the Carvera Air's, most measured on one machine. Confirm the exact sizes on your machine.</p>
    </section>
  );
}
