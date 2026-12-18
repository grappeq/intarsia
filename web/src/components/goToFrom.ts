// Brings the picked row of the depth table into view and puts the cursor in its From field, once the panel has drawn the pick.
// It looks the row up in the document by what the table already marks it with (`tr.sel`), so that the table needs no change.

/** The From input of the picked row of a depth table in `root`, or the row itself where it has none; null where no row is picked. */
export function pickedFromField(root: ParentNode): HTMLElement | null {
  const row = root.querySelector<HTMLElement>(".depth-table tr.sel");
  if (!row) return null;
  return row.querySelector<HTMLInputElement>("td.n input") ?? row;
}

/** Scrolls to the picked row's From field and focuses it. Tries on the next frames, up to `tries`, until the row is drawn. */
export function goToPickedFrom(tries = 12): void {
  if (typeof document === "undefined") return;
  const field = pickedFromField(document);
  if (field) {
    field.scrollIntoView({ block: "nearest" });
    if (field instanceof HTMLInputElement) field.focus({ preventScroll: true });
    return;
  }
  if (tries > 0) requestAnimationFrame(() => goToPickedFrom(tries - 1));
}
