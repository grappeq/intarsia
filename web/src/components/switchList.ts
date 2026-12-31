// The switches above the stock's 3D view: which are offered, in what order, and how each stands. Free of the window.

export type SwitchId = "stock" | "path" | "compare" | "dimensions" | "clearances" | "part" | "chucks" | "air" | "tool" | "firstTop";

/** A choice as the view holds it. */
export interface Choice {
  on: boolean;
  set: (on: boolean) => void;
}

export interface ViewSwitch extends Choice {
  id: SwitchId;
  /** The word on the button. */
  label: string;
  /** The full name, in the menu and, where it says more than the word, as the button's title. */
  name: string;
  disabled: boolean;
  /** Why it cannot be used, in a few words. */
  why?: string;
}

export interface Offered {
  stock: Choice;
  path: Choice;
  /** Where the stock was held against parts; `why`: why it is not coloured in this view. */
  compare?: Choice & { why?: string };
  dimensions: Choice;
  /** The three of a bar on the 4th axis, offered together. */
  bar?: { clearances: Choice; chucks: Choice; firstTop: Choice };
  /** Where parts lie in the stock. */
  part?: Choice;
  air: Choice;
  /** Where the mill of a step that turns the bar is drawn. */
  tool?: Choice;
}

/** The switches offered, in the order of the row: the first are the ones kept when the row is narrow. */
export function viewSwitches({ stock, path, compare, dimensions, bar, part, air, tool }: Offered): ViewSwitch[] {
  const list: ViewSwitch[] = [];
  const add = (id: SwitchId, label: string, choice: Choice | undefined, more: Partial<ViewSwitch> = {}) => {
    if (choice) list.push({ id, label, name: label, on: choice.on, set: choice.set, disabled: false, ...more });
  };
  add("stock", "Stock", stock);
  add("path", "Tool path", path);
  add("compare", "Compare", compare, { name: "Compare with the part", disabled: compare?.why !== undefined, why: compare?.why });
  add("dimensions", "Dimensions", dimensions);
  add("clearances", "Clearances", bar?.clearances);
  add("part", "Part", part);
  add("chucks", "Chucks", bar?.chucks);
  add("air", "Moves in the air", air, { disabled: !path.on });
  add("tool", "Tool", tool);
  add("firstTop", "First top", bar?.firstTop);
  return list;
}
