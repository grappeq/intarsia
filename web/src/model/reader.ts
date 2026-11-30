// Reading a STEP file: the page's side of the reader's worker. The worker is
// started, and the reader fetched, when the first file is read. Free of the
// window but for the worker it is given, so that it can be tested with one
// that is made up.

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
  /** How many faces of each kind: plane, cylinder, cone and so on. */
  kinds: Record<string, number>;
  /**
   * The faces the triangles are of, in the order of the triangles: every triangle is of one face, and the faces' runs follow each
   * other without a gap, body by body. Missing for a part read before the reader gave faces.
   */
  faces?: PartFace[];
  /** The faces were made and set aside, as not what a part's faces are: the part is used without them, its holes told from its triangles. */
  facesSetAside?: boolean;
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

export type ReadReply = { id: number; part: ReadPart } | { id: number; error: string };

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

/** A reader of STEP files over a worker made by `spawn` when it is first wanted. */
export function createReader(spawn: () => ReaderWorker) {
  let worker: ReaderWorker | null = null;
  let asked = 0;
  const waiting = new Map<number, { resolve: (part: ReadPart) => void; reject: (error: Error) => void }>();

  function start(): ReaderWorker {
    const made = spawn();
    made.onmessage = (event) => {
      const reply = event.data;
      const one = waiting.get(reply.id);
      waiting.delete(reply.id);
      if ("part" in reply) one?.resolve(reply.part);
      else one?.reject(new Error(reply.error));
    };
    // A worker that fails as a whole, as one whose reader could not be fetched, fails every read that waits, and is not kept.
    const fall = (why: string) => {
      for (const one of waiting.values()) one.reject(new Error(why));
      waiting.clear();
      made.terminate();
      if (worker === made) worker = null;
    };
    made.onerror = (event) => fall(event.message || "The reader of STEP files could not be started.");
    // An answer that cannot be taken in says nothing of which read it was for: every read that waits fails with it.
    made.onmessageerror = () => fall("The reader of STEP files gave an answer that could not be read.");
    return made;
  }

  return {
    /** Reads a STEP file's bytes into a part. Fails with what the reader says of a file it cannot read. */
    read(bytes: Uint8Array, deflection = DEFLECTION): Promise<ReadPart> {
      return new Promise((resolve, reject) => {
        const id = ++asked;
        waiting.set(id, { resolve, reject });
        try {
          worker ??= start();
          worker.postMessage({ id, bytes, deflection });
        } catch (error) {
          waiting.delete(id);
          reject(error instanceof Error ? error : new Error(String(error)));
        }
      });
    },
  };
}

export type Reader = ReturnType<typeof createReader>;
