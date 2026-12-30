import { describe, expect, it } from "vitest";
import { isCancelled } from "./calls";
import { CoreClient, type CoreWorker } from "./coreClient";
import type { CoreMessage, CoreMethod, CoreRequest } from "./protocol";
import { QUICK, SplitCore } from "./quick";

/** A worker that keeps what it was sent and answers when the test says. */
class FakeWorker implements CoreWorker {
  sent: CoreRequest[] = [];
  ended = false;
  onmessage: ((event: MessageEvent<CoreMessage>) => void) | null = null;
  onerror: ((event: ErrorEvent) => void) | null = null;
  postMessage(request: CoreRequest) {
    this.sent.push(request);
  }
  terminate() {
    this.ended = true;
  }
  say(message: CoreMessage) {
    this.onmessage?.({ data: message } as MessageEvent<CoreMessage>);
  }
  /** Answers the last call of `method` it was sent. */
  answer(method: CoreMethod, value: unknown) {
    const request = [...this.sent].reverse().find((r) => r.method === method)!;
    this.say({ id: request.id, ok: true, value });
  }
  methods = () => this.sent.map((r) => r.method);
}

function setup() {
  const mains: FakeWorker[] = [];
  const quicks: FakeWorker[] = [];
  const client = (into: FakeWorker[]) =>
    new CoreClient(() => {
      const worker = new FakeWorker();
      into.push(worker);
      return worker;
    });
  const core = new SplitCore(client(mains), client(quicks));
  return { core, mains, quicks };
}

const project = { steps: [] } as never;

describe("the core as two workers", () => {
  it("answers a save while a list is under way", async () => {
    const { core, mains, quicks } = setup();
    let listed = false;
    void core.work("stock 1", () => {}, "stockTimeline", project).then(() => (listed = true));
    const saved = core.call("projectToFile", project);
    quicks[0].answer("projectToFile", "text");
    expect(await saved).toBe("text");
    expect(listed).toBe(false);
    expect(mains[0].methods()).toEqual(["stockTimeline"]);
  });

  it("sends each call to its worker, watched or not", () => {
    const { core, mains, quicks } = setup();
    for (const method of Object.keys(QUICK) as CoreMethod[]) {
      void (core.call as (m: CoreMethod) => Promise<unknown>).call(core, method);
    }
    const of = (quick: boolean) => Object.keys(QUICK).filter((m) => QUICK[m as CoreMethod] === quick);
    expect(quicks[0].methods()).toEqual(of(true));
    expect(mains[0].methods()).toEqual(of(false));
    void core.watch(() => {}, "coreVersion");
    void core.watch(() => {}, "stockTimeline", project);
    expect(quicks[0].methods().at(-1)).toBe("coreVersion");
    expect(mains[0].methods().at(-1)).toBe("stockTimeline");
  });

  it("keeps what the main worker holds, and what may be slow, out of the quick one", () => {
    const main: CoreMethod[] = [
      "stockTimeline", "previewPart", "checkFit", "exportSteps", "stepWood", "seenFrom", "seenAtAngle", "buildPartsLacking",
      "modelMapsLacking", "jawsOnBar", "reachOnBar", "clearancesOnBar", "modelOutline", "modelMesh", "turnedOutline",
      "modelFeatures", "modelFeaturesNoted", "modelFeaturesOfFace", "modelFeaturesOfAngle", "modelUnreached", "modelGrooves",
      "modelTurned", "modelScaled", "modelRefitted", "offsetShapes", "importSvg", "importDxf",
    ];
    expect(main.filter((m) => QUICK[m])).toEqual([]);
  });

  it("sends the work that can be called off to the main worker, whatever it asks", () => {
    const { core, mains, quicks } = setup();
    void core.work("a", () => {}, "coreVersion").catch(() => {});
    expect(mains[0].methods()).toEqual(["coreVersion"]);
    expect(quicks[0].sent).toEqual([]);
  });

  it("calls off work by starting the main worker anew, and leaves the quick calls", async () => {
    const { core, mains, quicks } = setup();
    const saved = core.call("projectToFile", project);
    const list = core.work("stock 1", () => {}, "stockTimeline", project);
    const imported = core.call("importSvg", "<svg/>", "a.svg");
    expect(core.cancel("stock 1")).toBe(true);
    await expect(list).rejects.toSatisfy(isCancelled);
    expect(mains).toHaveLength(2);
    expect(mains[0].ended).toBe(true);
    expect(mains[1].methods()).toEqual(["importSvg"]);
    expect(quicks).toHaveLength(1);
    expect(quicks[0].ended).toBe(false);
    quicks[0].answer("projectToFile", "text");
    mains[1].answer("importSvg", "read");
    expect(await saved).toBe("text");
    expect(await imported).toBe("read");
    expect(core.cancel("stock 1")).toBe(false);
  });

  it("keeps a failure to the worker it is of", async () => {
    for (const failing of ["main", "quick"] as const) {
      const { core, mains, quicks } = setup();
      const saved = core.call("projectToFile", project);
      const list = core.call("stockTimeline", project);
      const [dead, alive] = failing === "main" ? [mains[0], quicks[0]] : [quicks[0], mains[0]];
      const [lost, kept] = failing === "main" ? [list, saved] : [saved, list];
      dead.onerror?.({ message: "" } as ErrorEvent);
      await expect(lost).rejects.toThrow("The core worker failed to load");
      alive.answer(failing === "main" ? "projectToFile" : "stockTimeline", "fine");
      expect(await kept).toBe("fine");
    }
  });

  it("ends both workers when disposed of", async () => {
    const { core, mains, quicks } = setup();
    const saved = core.call("projectToFile", project);
    const list = core.call("stockTimeline", project);
    core.dispose();
    await expect(saved).rejects.toSatisfy(isCancelled);
    await expect(list).rejects.toSatisfy(isCancelled);
    expect(mains[0].ended).toBe(true);
    expect(quicks[0].ended).toBe(true);
    await expect(core.call("coreVersion")).rejects.toSatisfy(isCancelled);
  });
});
