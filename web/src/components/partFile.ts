// What is done with a part's STEP file from the page: its shapes written anew,
// another side up or another body through the core, and a new version of
// the file. The same from the part's card and from the drawing's toolbar,
// which both grey what waits for the file to be read or the shapes written.

import { useSyncExternalStore } from "react";
import { host } from "../agent/host";
import type { Design, PlacedModel } from "../core/types";
import { featureMargin } from "../model/features";
import { replacingTo, rewriteFeatures } from "../model/live";
import { replaceModel } from "../model/replace";
import { writtenNotice, type Asked } from "../model/rewrite";
import { useParts } from "../model/useOutlines";
import { writing } from "../model/writing";
import { pickBinaryFile } from "../util/files";
import { useApp, useDispatch } from "../state/store";

export function usePartFile(design: Design) {
  const { tools } = useApp();
  const dispatch = useDispatch();
  const parts = useParts(design.models);
  const busy = useSyncExternalStore(writing.hear, writing.looks);
  const margin = featureMargin(tools);

  /** Whether the part's shapes are being written right now. */
  const isWriting = (model: PlacedModel) => busy.includes(model.id);
  /** Whether the part's model is read, so that its shapes can be worked out: side and body wait for it, rather than leave stale shapes, and for shapes being worked out. */
  const read = (model: PlacedModel) => parts.has(model.fingerprint) && !isWriting(model);

  /** Changes one part so that it has other shapes, stood on another side or made of another body, or writes its shapes anew: through the core, as one step once they are found. */
  const rewrite = (model: PlacedModel, asked: Asked, how?: (model: PlacedModel) => PlacedModel) => {
    const app = host();
    if (!app) return;
    void writing.during(model.id, async () => {
      const written = await rewriteFeatures(app, model.id, how);
      // Come to nothing, the part stays as it was, and that is said.
      const notice = writtenNotice(written, model.name, asked);
      if (notice) dispatch({ type: "notice", notice });
    });
  };

  /** Brings a new version of a part's file: its shapes matched to the old, as one step once they are worked out. */
  const replace = async (model: PlacedModel) => {
    const app = host();
    const file = await pickBinaryFile(".step,.stp");
    if (!app || !file) return;
    await writing.during(model.id, async () => {
      try {
        const replaced = await replaceModel(file, model.id, replacingTo(app));
        dispatch({ type: "notice", notice: { kind: "info", text: replaced.text } });
      } catch (error) {
        dispatch({ type: "notice", notice: { kind: "error", text: error instanceof Error ? error.message : String(error) } });
      }
    });
  };

  return { parts, margin, isWriting, read, rewrite, replace };
}
