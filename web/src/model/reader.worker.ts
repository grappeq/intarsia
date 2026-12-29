// The reader of STEP, in a worker of its own. It is given a file's bytes and
// answers with the part as the app holds it: its triangles in the file's own
// axes, how large it is along them, what it is made of, and its faces
// (readStep.ts, which does the reading).
//
// The reader is OpenCASCADE, built for the browser as occt-wasm. Its module
// is fetched as a file of its own, by its address, when the first STEP file
// is read: it is LGPL, and must stay a file that can be replaced. Nothing of
// it is in the core, which never sees a STEP file.

import { OcctKernel } from "occt-wasm";
import wasmUrl from "occt-wasm/dist/occt-wasm.wasm?url";
import { ANGLE, everyPercent, type ReadReply, type ReadRequest, type ReadPart } from "./reader";
import { readStep } from "./readStep";

let kernel: Promise<OcctKernel> | null = null;

async function read(request: ReadRequest, onProgress: (done: number, total: number) => void): Promise<ReadPart> {
  // A reader that failed to start is not kept: the next read tries again.
  kernel ??= OcctKernel.init({ wasm: wasmUrl }).catch((error: unknown) => {
    kernel = null;
    throw error;
  });
  const k = await kernel;
  try {
    // The bytes as they are: the reader takes the file's own text, whatever it is written in.
    const bytes = request.bytes;
    return readStep(k, bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer, { deflection: request.deflection, angle: ANGLE }, onProgress);
  } finally {
    // The shapes of this file are done with, read or not; the reader stays for the next.
    k.releaseAll();
  }
}

self.onmessage = (event: MessageEvent<ReadRequest>) => {
  const { id } = event.data;
  const post = (reply: ReadReply, transfer: Transferable[] = []) => (self as unknown as Worker).postMessage(reply, transfer);
  const said = (error: unknown) => (error instanceof Error ? error.message : String(error));
  read(event.data, everyPercent((progress) => post({ id, progress })))
    .then((part) => post({ id, part }, [part.triangles.buffer]))
    // Also a part that could not be sent: whoever waits is to hear of it, and not wait for ever.
    .catch((error: unknown) => post({ id, error: said(error) }));
};
