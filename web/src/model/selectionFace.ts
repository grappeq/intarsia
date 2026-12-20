// The shapes picked for a face: what is kept of a selection when the face shapes are picked for changes. A part's shape of another
// face than the one up is no longer lit, so that it is no longer picked either; drawn shapes stay. Free of the window.

import type { Design, Face } from "../core/types";
import { onOtherFace } from "./tiedLook";

/** The selection without the part's shapes of a face other than `face`; the same list, not a copy, where nothing leaves. */
export function selectionOfFace(design: Pick<Design, "regions"> | null | undefined, selection: readonly number[], face: Face): readonly number[] {
  if (!design) return selection;
  const byId = new Map(design.regions.map((region) => [region.id, region]));
  const kept = selection.filter((id) => !onOtherFace(byId.get(id)?.feature, face));
  return kept.length === selection.length ? selection : kept;
}
