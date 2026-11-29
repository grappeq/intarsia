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
    // A file with several bodies is read body by body, so that one of them can be placed by itself. What of such a file is in no
    // body is then left out.
    const solids = bodies > 1 ? k.getSubShapes(shape, "solid") : [shape];
    // A body the reader makes no triangle of is none that can be placed: it is left out, and not counted.
    const meshes = solids.map((solid) => k.meshShape(solid, { linearDeflection: request.deflection, angularDeflection: ANGLE })).filter((mesh) => mesh.indices.length >= 3);
    // Nine numbers a triangle, and the box round them all.
    const triangles = new Float32Array(meshes.reduce((sum, mesh) => sum + mesh.indices.length, 0) * 3);
    const starts: number[] = [];
    const low = [Infinity, Infinity, Infinity];
    const high = [-Infinity, -Infinity, -Infinity];
    let at = 0;
    for (const mesh of meshes) {
      starts.push(at / 9);
      for (let i = 0; i < mesh.indices.length; i++) {
        const p = mesh.indices[i] * 3;
        for (let axis = 0; axis < 3; axis++) {
          const value = mesh.positions[p + axis];
          triangles[at++] = value;
          if (value < low[axis]) low[axis] = value;
          if (value > high[axis]) high[axis] = value;
        }
      }
    }
    if (triangles.length === 0) throw new Error("the file has no body with a surface in it");
    return { triangles, size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]], bodies: bodies > 1 ? starts.length : bodies, kinds, ...(starts.length > 1 ? { starts } : {}) };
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
