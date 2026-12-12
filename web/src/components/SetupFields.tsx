// The clearances and the size of the tabs, as groups of fields, for a step in
// the design panel.

import type { Setup } from "../core/types";
import { SETUP_LIMITS } from "../state/model";
import { FIELD } from "./fieldLabels";
import { HelpTip } from "./HelpTip";
import { NumberField } from "./NumberField";

interface Props {
  setup: Setup;
  onChange: (change: Partial<Setup>) => void;
}

/** How high the tool travels, and from where it plunges slowly. */
export function HeightFields({ setup, onChange }: Props) {
  const [low, high] = SETUP_LIMITS.safeHeight;
  return (
    <div className="row setup-row">
      <NumberField
        label="Travel height"
        unit="mm"
        min={low}
        max={high}
        value={setup.safeHeight}
        // The plunge can never start above the height the tool travels at.
        onChange={(v) => v !== undefined && onChange({ safeHeight: v, plungeClearance: Math.min(setup.plungeClearance, v) })}
        help="safeHeight"
      />
      <NumberField
        label="Plunge from"
        unit="mm"
        min={SETUP_LIMITS.plungeClearance[0]}
        max={setup.safeHeight}
        value={setup.plungeClearance}
        onChange={(v) => v !== undefined && onChange({ plungeClearance: v })}
        help="plungeClearance"
      />
    </div>
  );
}

/** The size of the tabs that hold a part to its board while it is cut out, in a step's Tabs; with `spacing`, how often they come. */
export function TabFields({ setup, onChange, spacing = true }: Props & { spacing?: boolean }) {
  const field = (key: "tabWidth" | "tabSpacing" | "tabThickness", label: string) => (
    <NumberField
      label={label}
      unit="mm"
      min={SETUP_LIMITS[key][0]}
      max={SETUP_LIMITS[key][1]}
      value={setup[key]}
      onChange={(v) => v !== undefined && onChange({ [key]: v })}
    />
  );
  return (
    <div className="row setup-row">
      {field("tabWidth", "Width")}
      {field("tabThickness", "Thickness")}
      {spacing && field("tabSpacing", "Spacing")}
    </div>
  );
}

/** How an end mill goes into the material, and what it leaves on walls for a last pass. `finish` shows the allowance too. */
export function EntryFields({ setup, onChange, finish = true, ramps, helix = true }: Props & { finish?: boolean; ramps?: string; helix?: boolean }) {
  return (
    <>
      <div className="row setup-row">
        <NumberField
          label={setup.rampByMaterial ? "Ramp angle, other materials" : "Ramp angle"}
          unit="°"
          min={SETUP_LIMITS.rampAngle[0]}
          max={SETUP_LIMITS.rampAngle[1]}
          value={setup.rampAngle}
          onChange={(v) => v !== undefined && onChange({ rampAngle: v })}
          help="rampAngle"
        />
        {finish && (
          <NumberField
            label="Left for a finishing pass"
            unit="mm"
            min={SETUP_LIMITS.finishAllowance[0]}
            max={SETUP_LIMITS.finishAllowance[1]}
            value={setup.finishAllowance}
            onChange={(v) => v !== undefined && onChange({ finishAllowance: v })}
            help="finishAllowance"
          />
        )}
      </div>
      <div className="check-row">
        <label className="check">
          <input type="checkbox" checked={setup.rampByMaterial} onChange={(e) => onChange({ rampByMaterial: e.target.checked })} />
          Ramp angle by material
        </label>
        <HelpTip topic="rampByMaterial" />
      </div>
      {setup.rampByMaterial && ramps && <p className="hint">{ramps}</p>}
      {helix && (
      <div className="check-row">
        <label className="check">
          <input type="checkbox" checked={!!setup.helix} onChange={(e) => onChange({ helix: e.target.checked })} />
          Helix where there is room
        </label>
        <HelpTip topic="helix" />
      </div>
      )}
    </>
  );
}

/** How a part is cut free of its board. `fitted` adds how deep the end of a loose insert that goes into the pocket is cut. */
export function CutOutFields({ setup, onChange, fitted = false }: Props & { fitted?: boolean }) {
  return (
    <div className="row setup-row">
      <NumberField
        {...FIELD.throughCut}
        unit="mm"
        min={SETUP_LIMITS.throughCut[0]}
        max={SETUP_LIMITS.throughCut[1]}
        value={setup.throughCut}
        onChange={(v) => v !== undefined && onChange({ throughCut: v })}
        
      />
      <NumberField
        {...FIELD.cutOutBorder}
        unit="mm"
        min={SETUP_LIMITS.cutOutBorder[0]}
        max={SETUP_LIMITS.cutOutBorder[1]}
        value={setup.cutOutBorder}
        onChange={(v) => v !== undefined && onChange({ cutOutBorder: v })}
        
      />
      {fitted && (
        <NumberField
          label="Sharp corners: extra depth"
          unit="mm"
          min={SETUP_LIMITS.insertFitExtra[0]}
          max={SETUP_LIMITS.insertFitExtra[1]}
          value={setup.insertFitExtra}
          onChange={(v) => v !== undefined && onChange({ insertFitExtra: v })}
          help="insertFitExtra"
        />
      )}
    </div>
  );
}
