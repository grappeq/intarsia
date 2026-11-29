// The reader of STEP in a worker of its own, for the trial of the 3D plan
// (docs/design/3d-plan.md, stage 0). It reads a file's text and answers with
// the part's triangles, turned so that up is +Z and stood on z = 0, and with
// how long each step took. The importer of stage 1 grows out of this.
//
// The reader's module is fetched as a file of its own, by its address: it is
// LGPL, and must stay a file that can be replaced.

import { OcctKernel } from "occt-wasm";
import wasmUrl from "occt-wasm/dist/occt-wasm.wasm?url";
import { stood, thinnest, type Up } from "../model/turn";

export interface ReadRequest {
  /** Given back with the answer, so that answers are not taken for one another. */
  id: number;
  text: string;
  /** Which way is up, or "auto" for along the part's thinnest side. */
  up: Up | "auto";
  /** How far a triangle may lie off the true surface, mm. */
  deflection: number;
}

export interface ReadAnswer {
  /** Nine numbers a triangle: three corners' x, y and z, mm. */
  triangles: Float32Array;
  up: Up;
  bodies: number;
  faces: number;
  edges: number;
  /** How many faces of each kind: plane, cylinder, cone and so on. */
  kinds: Record<string, number>;
  /** The part's size along the file's x, y and z, mm. */
  size: [number, number, number];
  /** ms. `start` is nothing after the first read: the reader stays. */
  took: { start: number; read: number; triangles: number };
  /** The reader's own memory after the work, bytes. It starts at 128 MB and grows from there. */
  memory: number;
}

export type ReadReply = { id: number; answer: ReadAnswer } | { id: number; error: string };

let kernel: Promise<OcctKernel> | null = null;

async function read(request: ReadRequest): Promise<ReadAnswer> {
  let t = performance.now();
  // A reader that failed to start is not kept: the next read tries again.
  kernel ??= OcctKernel.init({ wasm: wasmUrl }).catch((error: unknown) => {
    kernel = null;
    throw error;
  });
  const k = await kernel;
  const start = performance.now() - t;
  try {
    t = performance.now();
    const shape = k.importStep(request.text);
    const took = { start, read: performance.now() - t, triangles: 0 };

    const box = k.getBoundingBox(shape);
    const size: [number, number, number] = [box.xmax - box.xmin, box.ymax - box.ymin, box.zmax - box.zmin];
    const up = request.up === "auto" ? thinnest(size) : request.up;

    const faces = k.getSubShapes(shape, "face");
    const kinds: Record<string, number> = {};
    for (const face of faces) {
      const kind = k.surfaceType(face);
      kinds[kind] = (kinds[kind] ?? 0) + 1;
    }

    t = performance.now();
    const mesh = k.meshShape(shape, { linearDeflection: request.deflection, angularDeflection: 0.1 });
    took.triangles = performance.now() - t;

    return {
      triangles: stood(mesh.positions, mesh.indices, up),
      up,
      bodies: k.subShapeCount(shape, "solid"),
      faces: faces.length,
      edges: k.subShapeCount(shape, "edge"),
      kinds,
      size,
      took,
      memory: k.getRawModule().HEAPF32.buffer.byteLength,
    };
  } finally {
    // The shapes of this file are done with, read or not; the reader stays for the next.
    k.releaseAll();
  }
}

self.onmessage = (event: MessageEvent<ReadRequest>) => {
  const { id } = event.data;
  const post = (reply: ReadReply, transfer: Transferable[] = []) => (self as unknown as Worker).postMessage(reply, transfer);
  read(event.data).then(
    (answer) => post({ id, answer }, [answer.triangles.buffer]),
    (error: unknown) => post({ id, error: error instanceof Error ? error.message : String(error) }),
  );
};
