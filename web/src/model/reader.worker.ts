// The reader of STEP, in a worker of its own. It is given a file's bytes and
// answers with the part as the app holds it: its triangles in the file's own
// axes, how large it is along them, and what it is made of.
//
// The reader is OpenCASCADE, built for the browser as occt-wasm. Its module
// is fetched as a file of its own, by its address, when the first STEP file
// is read: it is LGPL, and must stay a file that can be replaced. Nothing of
// it is in the core, which never sees a STEP file.

import { OcctKernel } from "occt-wasm";
import wasmUrl from "occt-wasm/dist/occt-wasm.wasm?url";
import { ANGLE, type ReadReply, type ReadRequest, type ReadPart } from "./reader";

let kernel: Promise<OcctKernel> | null = null;

async function read(request: ReadRequest): Promise<ReadPart> {
  // A reader that failed to start is not kept: the next read tries again.
  kernel ??= OcctKernel.init({ wasm: wasmUrl }).catch((error: unknown) => {
    kernel = null;
    throw error;
  });
  const k = await kernel;
  try {
    // The bytes as they are: the reader takes the file's own text, whatever it is written in.
    const bytes = request.bytes;
    const shape = k.importStep(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer);
    const bodies = k.subShapeCount(shape, "solid");
    const kinds: Record<string, number> = {};
    for (const face of k.getSubShapes(shape, "face")) {
      const kind = k.surfaceType(face);
      kinds[kind] = (kinds[kind] ?? 0) + 1;
    }
    const mesh = k.meshShape(shape, { linearDeflection: request.deflection, angularDeflection: ANGLE });
    // Nine numbers a triangle, and the box round them all.
    const triangles = new Float32Array(mesh.indices.length * 3);
    const low = [Infinity, Infinity, Infinity];
    const high = [-Infinity, -Infinity, -Infinity];
    for (let i = 0; i < mesh.indices.length; i++) {
      const p = mesh.indices[i] * 3;
      for (let axis = 0; axis < 3; axis++) {
        const value = mesh.positions[p + axis];
        triangles[i * 3 + axis] = value;
        if (value < low[axis]) low[axis] = value;
        if (value > high[axis]) high[axis] = value;
      }
    }
    if (triangles.length === 0) throw new Error("the file has no body with a surface in it");
    return { triangles, size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]], bodies, kinds };
  } finally {
    // The shapes of this file are done with, read or not; the reader stays for the next.
    k.releaseAll();
  }
}

self.onmessage = (event: MessageEvent<ReadRequest>) => {
  const { id } = event.data;
  const post = (reply: ReadReply, transfer: Transferable[] = []) => (self as unknown as Worker).postMessage(reply, transfer);
  const said = (error: unknown) => (error instanceof Error ? error.message : String(error));
  read(event.data)
    .then((part) => post({ id, part }, [part.triangles.buffer]))
    // Also a part that could not be sent: whoever waits is to hear of it, and not wait for ever.
    .catch((error: unknown) => post({ id, error: said(error) }));
};
