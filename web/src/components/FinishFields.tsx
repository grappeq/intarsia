// The fields of a finishing step's cut, with what was worked out handed in: no store and no core, so that they can be tested.

import type { FinishOp, Tool } from "../core/types";
import { ridgeLine, ridgeMost, RIDGE_LEAST, stepoverLeast } from "../model/finish";
import { FIELD } from "./fieldLabels";
import { FinishDiagram } from "./FinishDiagram";
import { HelpTip } from "./HelpTip";
import { NumberField } from "./NumberField";
import { DIRECTION_PICTURES, PictureChoice } from "./PictureChoice";

export function FinishFields(props: { task: FinishOp; ball: Tool | undefined; stepover: number | undefined; onChange: (change: Partial<FinishOp>) => void; onStepover: (stepover: number) => void }) {
  const { task, ball, stepover, onChange } = props;
  return (
    <div className="finish-cut">
      <div className="finish-picture">
        <FinishDiagram ridge={task.ridge} stepover={stepover} />
        <p className="hint">{ridgeLine(task.ridge, stepover, ball !== undefined)}</p>
      </div>
      <div className="row">
        <NumberField {...FIELD.finishRidge} unit="mm" min={RIDGE_LEAST} max={ball ? ridgeMost(ball) : undefined} value={task.ridge} onChange={(v) => v !== undefined && onChange({ ridge: v })} />
        <NumberField
          {...FIELD.finishStepover}
          deferred
          unit="mm"
          disabled={stepover === undefined}
          min={ball ? stepoverLeast(ball) : 0}
          max={ball?.diameter}
          value={stepover}
          onChange={(v) => typeof v === "number" && props.onStepover(v)}
        />
      </div>
      <p className="hint">Each sets the other.</p>
      <PictureChoice
        label="The passes run, where it is gentle"
        value={task.along}
        onChange={(along) => onChange({ along })}
        options={[
          { value: "x", label: "Along X", picture: DIRECTION_PICTURES.x },
          { value: "y", label: "Along Y", picture: DIRECTION_PICTURES.y },
        ]}
        hint="Where it is steep they go round the part at even heights."
      />
      <div className="check-row">
        <label className="check">
          <input type="checkbox" checked={task.everything} onChange={(e) => onChange({ everything: e.target.checked })} />
          {FIELD.finishEverything.label}
        </label>
        <HelpTip topic={FIELD.finishEverything.help} />
      </div>
    </div>
  );
}
