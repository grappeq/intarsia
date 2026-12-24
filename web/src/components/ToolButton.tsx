import { greyedName } from "../state/arrangeParts";
import { ToolIcon, type ToolIconName } from "./icons";

/** A button of the drawing's toolbar. Greyed for `why`, it says why on hover in place of what it does. */
export function ToolButton({ icon, label, onClick, off = false, extra = "", why }: { icon: ToolIconName; label: string; onClick: () => void; off?: boolean; extra?: string; why?: string | null }) {
  return (
    <button type="button" className={`tool${extra}`} disabled={off || !!why} onClick={onClick} aria-label={greyedName(label, why)} title={why ?? label}>
      <ToolIcon name={icon} />
    </button>
  );
}
