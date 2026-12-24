import { greyedName } from "../../state/arrangeParts";
import { setEditMode } from "../../state/editMode";
import { ToolIcon } from "../icons";
import type { Mode, ModeNow } from "./mode";

/** A mode's button in the toolbar. Greyed with why where the mode has nothing to work on; on, it can always be put away. */
export function ModeButton({ mode, now, on }: { mode: Mode; now: ModeNow; on: boolean }) {
  const why = on ? null : now.why;
  const name = `${mode.title} (${mode.key.toUpperCase()})`;
  return (
    <button type="button" className="tool" aria-pressed={on} disabled={!!why} aria-label={greyedName(name, why)} title={why ?? name} onClick={() => setEditMode(on ? null : mode.name)}>
      <ToolIcon name={mode.icon} />
    </button>
  );
}
