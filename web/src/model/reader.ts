// Reading a STEP file: the page's side of the reader's worker. The worker is
// started, and the reader fetched, when the first file is read. Free of the
// window but for the worker it is given, so that it can be tested with one
// that is made up.

import { Cancelled } from "../core/calls";
import type { MadeShape } from "./madeShape";

/** A part as the reader gives it. */
export interface ReadPart {
  /** Nine numbers a triangle: the x, y and z of three corners, mm, in the axes of the file. */
  triangles: Float32Array;
  /** The size of the box round the part along the file's x, y and z, mm. */
  size: [number, number, number];
  /** How many bodies the file holds. */
  bodies: number;
  /**
   * For a file with more than one body: at which triangle each body begins, the first at 0. The triangles are then body by body,
   * in the file's order. Missing for a file with one body or none, whose triangles are of all of it.
   */
  starts?: number[];
  /**
   * The bodies with too many triangles to be cut, which were read with the surface let turn further from one triangle to the next,
   * radians (meshToFit.ts), `body` counted as a placed model's is. Missing where none was.
   */
  coarser?: { body: number; angle: number }[];
  /** How many faces of each kind: plane, cylinder, cone and so on. */
  kinds: Record<string, number>;
  /**
   * The faces the triangles are of, in the order of the triangles: every triangle is of one face, and the faces' runs follow each
   * other without a gap, body by body. Missing for a part read before the reader gave faces.
   */
  faces?: PartFace[];
  /** The faces were made and set aside, as not what a part's faces are: the part is used without them, its holes told from its triangles. */
  facesSetAside?: boolean;
  /** For a file the app wrote itself (madeStep.ts): the shape and the sizes of the file, not of the part where it is scaled. */
  made?: MadeShape;
}

/** What a face's surface is. "other" for any the core does not tell apart, such as a spline. */
export type FaceKind = "plane" | "cylinder" | "cone" | "torus" | "sphere" | "other";

/**
 * A face of a part: its run of triangles and its surface, in the file's own axes and millimetres. Each number is there only for
 * the kinds that have it (docs/formats.md, "A model's part").
 */
export interface PartFace {
  kind: FaceKind;
  /** The face's first triangle among the part's, counted from 0. */
  first: number;
  /** How many triangles it has, from `first` on. */
  count: number;
  /** The face's outward side is against its surface's own normal: a hole's wall is, round its axis. */
  reversed: boolean;
  /** A plane: its surface's own normal, whichever way the face looks. */
  normal?: [number, number, number];
  /** A cylinder, cone or torus: the direction of its axis. */
  axis?: [number, number, number];
  /** A cylinder, cone or torus: a point on its axis. A sphere: its centre. */
  at?: [number, number, number];
  /** A cylinder's or a sphere's radius; a cone's at `at`; a torus's large one. */
  radius?: number;
  /** A cone: the angle between its side and its axis, radians. */
  semiAngle?: number;
  /** A torus: its small radius. */
  minor?: number;
  /** A cylinder, cone or torus: how far round its axis the face goes, radians. */
  sweep?: number;
  /** mm². */
  area: number;
  /** The faces it shares an edge with, by their place in the list, smallest first. */
  meets: number[];
}

export interface ReadRequest {
  /** Given back with the answer, so that answers are not taken for one another. */
  id: number;
  /** The STEP file as it is. */
  bytes: Uint8Array;
  /** How far a triangle may lie off the true surface, mm. */
  deflection: number;
}

export type ReadReply = { id: number; part: ReadPart } | { id: number; error: string } | { id: number; progress: ReadProgress };

/** How far a read is, of a file with several bodies: those meshed, of all there are. */
export interface ReadProgress {
  done: number;
  total: number;
}

/** Who watches a read: told how far it is, and able to call it off. */
export interface ReadWatch {
  onProgress?: (progress: ReadProgress) => void;
  signal?: AbortSignal;
}

/**
 * Lets through a word each time another hundredth is done, and the last: a part may have thousands of faces, and the page draws
 * anew at every word it is told.
 */
export function everyPercent(say: (progress: ReadProgress) => void): (done: number, total: number) => void {
  let said = -1;
  return (done, total) => {
    const percent = total > 0 ? Math.floor((done * 100) / total) : 0;
    if (percent === said && done !== total) return;
    said = percent;
    say({ done, total });
  };
}

/** How far a triangle may lie off the true surface, mm: finer than any cut in wood, and coarse enough for a part to be read in a moment. */
export const DEFLECTION = 0.01;

/** How far the surface may turn from one triangle to the next, radians: what keeps a round wall round. */
export const ANGLE = 0.1;

/** What of a worker the reader's client uses. */
export interface ReaderWorker {
  postMessage(request: ReadRequest): void;
  onmessage: ((event: { data: ReadReply }) => void) | null;
  onerror: ((event: { message?: string }) => void) | null;
  /** An answer that could not be taken in. Optional: a made-up worker need not have it. */
  onmessageerror?: ((event: unknown) => void) | null;
  terminate(): void;
}

/** A read that waits for its answer. */
interface Waiting {
  request: ReadRequest;
  onProgress?: (progress: ReadProgress) => void;
  resolve: (part: ReadPart) => void;
  reject: (error: Error) => void;
}

/** A reader of STEP files over a worker made by `spawn` when it is first wanted. */
export function createReader(spawn: () => ReaderWorker) {
  let worker: ReaderWorker | null = null;
  let asked = 0;
  const waiting = new Map<number, Waiting>();

  function failAll(why: string) {
    const all = [...waiting.values()];
    waiting.clear();
    for (const one of all) one.reject(new Error(why));
  }

  function start(): ReaderWorker {
    const made = spawn();
    made.onmessage = (event) => {
      const reply = event.data;
      const one = waiting.get(reply.id);
      // A word of how far it is, which is no answer: the read goes on waiting.
      if ("progress" in reply) {
        // A watcher that fails is not the read's business.
        try {
          one?.onProgress?.(reply.progress);
        } catch {
          // Nothing to do: the read goes on.
        }
        return;
      }
      waiting.delete(reply.id);
      if ("part" in reply) one?.resolve(reply.part);
      else one?.reject(new Error(reply.error));
    };
    // A worker that fails as a whole, as one whose reader could not be fetched, fails every read that waits, and is not kept.
    const fall = (why: string) => {
      failAll(why);
      made.terminate();
      if (worker === made) worker = null;
    };
    made.onerror = (event) => fall(event.message || "The reader of STEP files could not be started.");
    // An answer that cannot be taken in says nothing of which read it was for: every read that waits fails with it.
    made.onmessageerror = () => fall("The reader of STEP files gave an answer that could not be read.");
    return made;
  }

  /**
   * Calls off one read. The worker reads without a pause and cannot be told to leave a file, so it is ended, and every other read
   * that waits is sent again to a new one, from its beginning.
   */
  function callOff(id: number) {
    const one = waiting.get(id);
    if (!one) return;
    waiting.delete(id);
    one.reject(new Cancelled());
    if (!worker) return;
    // Nothing more is heard from the old one.
    worker.onmessage = null;
    worker.onerror = null;
    worker.onmessageerror = null;
    worker.terminate();
    worker = null;
    if (waiting.size === 0) return;
    try {
      worker = start();
      for (const other of waiting.values()) worker.postMessage(other.request);
    } catch (error) {
      failAll(error instanceof Error ? error.message : String(error));
    }
  }

  return {
    /**
     * Reads a STEP file's bytes into a part. Fails with what the reader says of a file it cannot read, and as `Cancelled` when
     * `watch.signal` calls it off.
     */
    read(bytes: Uint8Array, deflection = DEFLECTION, watch?: ReadWatch): Promise<ReadPart> {
      return new Promise((resolve, reject) => {
        const signal = watch?.signal;
        if (signal?.aborted) return reject(new Cancelled());
        const id = ++asked;
        const off = () => callOff(id);
        const done = () => signal?.removeEventListener("abort", off);
        const request = { id, bytes, deflection };
        waiting.set(id, {
          request,
          onProgress: watch?.onProgress,
          resolve: (part) => (done(), resolve(part)),
          reject: (error) => (done(), reject(error)),
        });
        signal?.addEventListener("abort", off);
        try {
          worker ??= start();
          worker.postMessage(request);
        } catch (error) {
          waiting.delete(id);
          done();
          reject(error instanceof Error ? error : new Error(String(error)));
        }
      });
    },
  };
}

export type Reader = ReturnType<typeof createReader>;
