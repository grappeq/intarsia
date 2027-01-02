// A part of a file the app wrote says which shape it is: see `ReadPart.made`. Free of the window and the reader, which it is given.

import { madeOfStep } from "./madeStep";
import type { ReadPart, ReadWatch } from "./reader";

/** `read` with the sizes of a file the app wrote said on the part it gives: those of the file, whatever `scale` the part is read at. */
export const withMade =
  (read: (bytes: Uint8Array, scale: number, watch?: ReadWatch) => Promise<ReadPart>) =>
  async (bytes: Uint8Array, scale: number, watch?: ReadWatch): Promise<ReadPart> => {
    // Before the read: the bytes may be handed to the reader's worker.
    const made = madeOfStep(bytes);
    const part = await read(bytes, scale, watch);
    return made ? { ...part, made } : part;
  };
