// The "4th axis" group of the machine's settings: the module and its sizes, each said to be measured or not. A value the module
// cannot have is not kept, and the core's line for a step on the axis stands by the field whose value it lacks.

import { useState, type ReactNode } from "react";
import { fmt } from "../state/model";
import { withAxisSize, type AxisSize } from "../state/machineAxis";
import { useApp, useDispatch } from "../state/store";
import { useMissingLine, type MissingValue } from "./axisLines";
import { linesAfterEntry, notMeasured, SIZE_ROWS, sizeSaid, withLine, type SizeLines } from "./axisSettingsRows";
import { Num } from "./Cells";
import { NOT_TAKEN } from "./numberEntry";
import "./axisSettings.css";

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

function Row(props: { label: string; children: ReactNode; what: ReactNode }) {
  return (
    <tr>
      <th scope="row">{props.label}</th>
      <td className="set-val">{props.children}</td>
      <td className="set-what">{props.what}</td>
    </tr>
  );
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
  const sign = sizeSaid(machine.axis, "aSign");
  const signs: [1 | -1, string][] = [
    [1, "The back comes up"],
    [-1, "The front comes up"],
  ];

  return (
    <section className="block">
      <h3>4th axis</h3>
      <table className="set-table">
        <tbody>
          <Row label="Module" what={null}>
            Carvera Air 4th axis
          </Row>
          {SIZE_ROWS.map(({ size, label, unit, spot }) => {
            const said = sizeSaid(machine.axis, size);
            const sized = (
              <Row
                key={size}
                label={label}
                what={
                  <>
                    {spot}
                    {mark(size, said.standard === undefined ? undefined : fmt(said.standard))}
                    {size === "axisBelowTop" && <MissingLine missing="axisBelowTop" />}
                  </>
                }
              >
                {/* Emptied, the one size with no default is not typed; the others keep what they had. */}
                {/* No range here: a value out of it is refused in the module's own line. */}
                <Num key={size} deferred label={label} unit={unit} optional={size === "axisBelowTop"} value={said.value} onChange={(v) => set(size, v)} onEntry={(kind) => setRefused((lines) => linesAfterEntry(lines, size, kind))} />
              </Row>
            );
            if (size !== "turnRate") return sized;
            return [
              <Row key="aSign" label="At A90" what={mark("aSign", "the default")}>
                <span className="seg axis-signs" role="group" aria-label="At A90">
                  {signs.map(([value, text]) => (
                    <button key={value} type="button" aria-pressed={sign.value === value} onClick={() => set("aSign", value)}>
                      {text}
                    </button>
                  ))}
                </span>
              </Row>,
              sized,
            ];
          })}
        </tbody>
      </table>
      <p className="hint">Filled for the Carvera Air, not measured. Change one if your module differs.</p>
    </section>
  );
}
