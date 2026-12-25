// The "4th axis" settings of the machine, in four groups: the module with what is at its far end, the chucks' jaws, the spindle, and
// the heights and the back; the limits and A are folded away. A value the module cannot have is not kept, and the core's line for a
// step on the axis stands by the field whose value it lacks.

import { useState, type ReactNode } from "react";
import type { FarEnd, Machine } from "../core/types";
import { farEndOf, withFarEnd } from "../state/axisFarEnd";
import { screenShows, sidePlaceholder } from "../state/axisScreen";
import { withAxisSize, type AxisSize } from "../state/machineAxis";
import { fmt, MACHINE_HOLDING, MOST_HOUSING_SIDE, withMachineChange } from "../state/model";
import { useApp, useDispatch } from "../state/store";
import { useMissingLine, type MissingValue } from "./axisLines";
import { linesAfterEntry, notMeasured, SIZE_ROWS, sizeSaid, withLine, type SizeLines } from "./axisSettingsRows";
import { Num } from "./Cells";
import { HelpTip } from "./HelpTip";
import { JawRows } from "./JawRows";
import { NOT_TAKEN } from "./numberEntry";
import "./axisSettings.css";
import "./jaws.css";

/** The core's line for a value of the machine a step on the axis lacks, by the field where it is typed. */
export function MissingLine({ missing }: { missing: MissingValue }) {
  const { project } = useApp();
  const line = useMissingLine(project, missing);
  return line === null ? null : (
    <span className="axis-line" role="alert">
      {line}
    </span>
  );
}

function Row(props: { label: string; children: ReactNode; what?: ReactNode }) {
  return (
    <tr>
      <th scope="row">{props.label}</th>
      <td className="set-val">{props.children}</td>
      <td className="set-what">{props.what}</td>
    </tr>
  );
}

const Group = ({ title, children }: { title: string; children: ReactNode }) => (
  <>
    <h4>{title}</h4>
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

/** From the collet's flat bottom down to the axis. */
const HeightPicture = () => (
  <svg viewBox="0 0 120 150" role="img" aria-label="Measured from the collet's flat bottom down to the axis">
    <rect x="30" y="4" width="64" height="38" rx="3" fill="var(--part)" stroke="var(--line-strong)" />
    <path d="M48 42h24l-3 18H51z" fill="var(--muted)" />
    <rect x="58" y="60" width="4" height="24" fill="var(--muted)" />
    <line x1="18" y1="60" x2="102" y2="60" stroke="var(--accent)" strokeWidth="1.6" />
    <circle cx="60" cy="124" r="20" fill="var(--part)" stroke="var(--line-strong)" />
    <circle cx="60" cy="124" r="8" fill="var(--stock)" />
    <line x1="14" y1="124" x2="106" y2="124" stroke="var(--line-strong)" strokeDasharray="7 3 2 3" />
    <line x1="100" y1="62" x2="100" y2="122" stroke="var(--accent)" strokeWidth="1.4" />
    <path d="M100 60l-4 8h8zM100 124l-4-8h8z" fill="var(--accent)" />
    <text x="2" y="56">collet</text>
    <text x="2" y="147">axis</text>
  </svg>
);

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
  const mark = (size: AxisSize, standard: string | undefined) => (
    <>
      {notMeasured(machine.axis, size) && <span className="axis-unmeasured">not measured</span>}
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
  const side = (key: "spindleLeft" | "spindleRight", to: string) => (
    <Num deferred optional label={`Housing to the ${to}`} unit={`mm ${to}`} min={SMALL} max={MOST_HOUSING_SIDE} hint={sidePlaceholder(machine, key)} value={machine[key]} onChange={(v) => change({ [key]: v })} />
  );

  return (
    <section className="block axis-settings">
      <h3>4th axis</h3>
      <Group title="The module">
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
        {sized("clearance", "Kept off the chucks", "mm", "Gap kept off the jaws. ")}
      </Group>
      <JawRows />
      <Group title="The spindle">
        <Row label="Collet, across" what={<MissingLine missing="holder" />}>
          <Num deferred optional label="Collet across" unit="mm" min={SMALL} max={hold.holderDiameter.max} value={machine.holderDiameter} onChange={(v) => change({ holderDiameter: v })} />
        </Row>
        <Row label="Collet's bottom below the housing">
          <Num deferred optional label="Collet's bottom below the housing" unit="mm" min={SMALL} max={hold.holderHeight.max} value={machine.holderHeight} onChange={(v) => change({ holderHeight: v })} />
        </Row>
        <Row
          label="Housing, from the tool's middle"
          what={
            <>
              Seen from the front. <HelpTip topic="axisHousingSides" />
            </>
          }
        >
          <span className="pair">
            {side("spindleLeft", "left")}
            {side("spindleRight", "right")}
          </span>
        </Row>
      </Group>
      <Group title="Heights and the back">
        <Row
          label={label("axisBelowTop")}
          what={
            <>
              {SIZE_ROWS.find((row) => row.size === "axisBelowTop")!.spot}
              {mark("axisBelowTop", undefined)}
              <MissingLine missing="axisBelowTop" />
            </>
          }
        >
          <span className="axis-height">
            <HeightPicture />
            {field("axisBelowTop", label("axisBelowTop"), "mm")}
          </span>
        </Row>
        <Row
          label="The back: Y behind the module"
          what={
            <>
              As the Controller shows it, 0 or less. <HelpTip topic="axisBack" />
              {mark("backY", undefined)}
              <MissingLine missing="backY" />
            </>
          }
        >
          {field("backY", "Where the back is", "mm", -1000, 0)}
        </Row>
      </Group>
      <details>
        <summary>Limits and the A axis</summary>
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
      <p className="hint">Filled sizes are the Carvera Air's, not measured.</p>
    </section>
  );
}
