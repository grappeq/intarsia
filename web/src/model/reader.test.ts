import { describe, expect, it } from "vitest";
import { Cancelled } from "../core/calls";
import { DEFLECTION, createReader, everyPercent, type ReadPart, type ReadReply, type ReadRequest, type ReaderWorker } from "./reader";

/** A worker that is made up: it keeps what it is sent, and says what the test has it say. */
class FakeWorker implements ReaderWorker {
  sent: ReadRequest[] = [];
  ended = false;
  onmessage: ((event: { data: ReadReply }) => void) | null = null;
  onerror: ((event: { message?: string }) => void) | null = null;
  onmessageerror: ((event: unknown) => void) | null = null;
  postMessage(request: ReadRequest) {
    this.sent.push(request);
  }
  terminate() {
    this.ended = true;
  }
  say(reply: ReadReply) {
    this.onmessage?.({ data: reply });
  }
}

const part = (bodies: number): ReadPart => ({ triangles: new Float32Array(9), size: [1, 2, 3], bodies, kinds: { plane: 6 } });
const bytes = (...values: number[]) => new Uint8Array(values);

function setup() {
  const made: FakeWorker[] = [];
  const reader = createReader(() => {
    const worker = new FakeWorker();
    made.push(worker);
    return worker;
  });
  return { reader, made };
}

describe("reading a STEP file", () => {
  it("starts the worker when the first file is read, and not before", async () => {
    const { reader, made } = setup();
    expect(made.length).toBe(0);
    const reading = reader.read(bytes(1, 2, 3));
    expect(made.length).toBe(1);
    expect(made[0].sent).toEqual([{ id: 1, bytes: bytes(1, 2, 3), deflection: DEFLECTION }]);
    made[0].say({ id: 1, part: part(1) });
    expect(await reading).toEqual(part(1));
    // The next file goes to the same worker.
    const next = reader.read(bytes(4), 0.05);
    expect(made.length).toBe(1);
    expect(made[0].sent[1]).toEqual({ id: 2, bytes: bytes(4), deflection: 0.05 });
    made[0].say({ id: 2, part: part(2) });
    expect((await next).bodies).toBe(2);
  });

  it("gives each file its own answer, in whatever order the answers come", async () => {
    const { reader, made } = setup();
    const [a, b] = [reader.read(bytes(1)), reader.read(bytes(2))];
    made[0].say({ id: 2, part: part(2) });
    made[0].say({ id: 1, part: part(1) });
    expect([(await a).bodies, (await b).bodies]).toEqual([1, 2]);
  });

  it("fails with what the reader says of a file it cannot read, and reads the next", async () => {
    const { reader, made } = setup();
    const bad = reader.read(bytes(0));
    made[0].say({ id: 1, error: "importStep: failed to read STEP data" });
    await expect(bad).rejects.toThrow("failed to read STEP data");
    const good = reader.read(bytes(1));
    made[0].say({ id: 2, part: part(1) });
    expect((await good).bodies).toBe(1);
    expect(made.length).toBe(1);
  });

  it("fails every read that waits when the worker fails as a whole, and starts another for the next", async () => {
    const { reader, made } = setup();
    const [a, b] = [reader.read(bytes(1)), reader.read(bytes(2))];
    made[0].onerror?.({ message: "the reader could not be fetched" });
    await expect(a).rejects.toThrow("could not be fetched");
    await expect(b).rejects.toThrow("could not be fetched");
    expect(made[0].ended).toBe(true);
    // A worker that fails without a word still says something.
    const c = reader.read(bytes(3));
    expect(made.length).toBe(2);
    made[1].onerror?.({});
    await expect(c).rejects.toThrow("could not be started");
    // And an answer that comes for a read no one waits for is passed over.
    made[1].say({ id: 99, part: part(9) });
  });

  it("fails every read that waits when an answer cannot be taken in, and starts another worker for the next", async () => {
    const { reader, made } = setup();
    const [a, b] = [reader.read(bytes(1)), reader.read(bytes(2))];
    // An answer that could not be taken in does not say which read it was for.
    made[0].onmessageerror?.({});
    await expect(a).rejects.toThrow("an answer that could not be read");
    await expect(b).rejects.toThrow("an answer that could not be read");
    expect(made[0].ended).toBe(true);
    const c = reader.read(bytes(3));
    expect(made.length).toBe(2);
    made[1].say({ id: 3, part: part(3) });
    expect((await c).bodies).toBe(3);
  });

  it("fails when no worker can be made", async () => {
    const reader = createReader(() => {
      throw new Error("workers are not allowed here");
    });
    await expect(reader.read(bytes(1))).rejects.toThrow("not allowed");
  });
});

describe("a read that is watched", () => {
  it("is told how far it is, and a word of progress is no answer", async () => {
    const { reader, made } = setup();
    const told: number[] = [];
    let answered = false;
    const reading = reader.read(bytes(1), DEFLECTION, { onProgress: ({ done }) => told.push(done) });
    void reading.then(() => (answered = true));
    made[0].say({ id: 1, progress: { done: 1, total: 3 } });
    made[0].say({ id: 1, progress: { done: 2, total: 3 } });
    await Promise.resolve();
    expect(answered).toBe(false);
    made[0].say({ id: 1, part: part(1) });
    expect(await reading).toEqual(part(1));
    expect(told).toEqual([1, 2]);
  });

  it("that is called off ends the worker, fails as cancelled, and every other read is sent to a new one", async () => {
    const { reader, made } = setup();
    const stop = new AbortController();
    const first = reader.read(bytes(1));
    const off = reader.read(bytes(2), DEFLECTION, { signal: stop.signal });
    const last = reader.read(bytes(3));
    stop.abort();
    await expect(off).rejects.toBeInstanceOf(Cancelled);
    expect(made.length).toBe(2);
    expect(made[0].ended).toBe(true);
    expect(made[0].onmessage).toBeNull();
    expect(made[1].sent.map((request) => request.id)).toEqual([1, 3]);
    made[1].say({ id: 3, part: part(3) });
    made[1].say({ id: 1, part: part(1) });
    expect([(await first).bodies, (await last).bodies]).toEqual([1, 3]);
  });

  it("starts no worker for nothing when the only read is called off, and the next one reads", async () => {
    const { reader, made } = setup();
    const stop = new AbortController();
    const off = reader.read(bytes(1), DEFLECTION, { signal: stop.signal });
    stop.abort();
    await expect(off).rejects.toBeInstanceOf(Cancelled);
    expect(made.length).toBe(1);
    const again = reader.read(bytes(1));
    expect(made.length).toBe(2);
    made[1].say({ id: 2, part: part(1) });
    expect((await again).bodies).toBe(1);
  });

  it("is not begun when it was called off before, and a calling off after the answer does nothing", async () => {
    const { reader, made } = setup();
    const gone = new AbortController();
    gone.abort();
    await expect(reader.read(bytes(1), DEFLECTION, { signal: gone.signal })).rejects.toBeInstanceOf(Cancelled);
    expect(made.length).toBe(0);
    const late = new AbortController();
    const reading = reader.read(bytes(2), DEFLECTION, { signal: late.signal });
    made[0].say({ id: 1, part: part(1) });
    await reading;
    late.abort();
    expect(made[0].ended).toBe(false);
  });

  it("goes on when whoever watches it fails", async () => {
    const { reader, made } = setup();
    const reading = reader.read(bytes(1), DEFLECTION, {
      onProgress: () => {
        throw new Error("a watcher that fails");
      },
    });
    made[0].say({ id: 1, progress: { done: 1, total: 2 } });
    made[0].say({ id: 1, part: part(1) });
    expect((await reading).bodies).toBe(1);
  });
});

describe("the words the worker says of how far a read is", () => {
  it("are one for each hundredth done, and the last", () => {
    const said: number[] = [];
    const say = everyPercent(({ done }) => said.push(done));
    for (let done = 1; done <= 1000; done++) say(done, 1000);
    expect(said.length).toBe(101);
    expect(said[0]).toBe(1);
    expect(said.at(-1)).toBe(1000);
  });
});
