import { greyedName } from "../../state/arrangeParts";
import { setEditMode } from "../../state/editMode";
import { useDispatch } from "../../state/store";
import { ToolIcon } from "../icons";
import type { Mode, ModeNow } from "./mode";

/** A mode's button in the toolbar. Greyed with why where the mode has nothing to work on; on, it can always be put away. */
export function ModeButton({ mode, now, on }: { mode: Mode; now: ModeNow; on: boolean }) {
  const dispatch = useDispatch();
  const why = on ? null : now.why;
  const name = mode.key ? `${mode.title} (${mode.key.toUpperCase()})` : mode.title;
  const press = () => {
    setEditMode(on ? null : mode.name);
    if (!on) mode.chosen?.({ putToolAway: () => dispatch({ type: "setDrawTool", tool: null }), clearSelection: () => dispatch({ type: "setSelection", ids: [] }) });
  };
  return (
    <button type="button" className="tool" aria-pressed={on} disabled={!!why} aria-label={greyedName(name, why)} title={why ?? name} onClick={press}>
      <ToolIcon name={mode.icon} />
    </button>
  );
}
