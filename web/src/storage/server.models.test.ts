// The models kept on a server, against a fetch that answers as the server
// does: what is asked of it, and what is made of each answer.

import { afterEach, describe, expect, it, vi } from "vitest";
import { MOST_MODEL_BYTES } from "./modelFile";
import { RefusedModel } from "./placeModels";
import { getModel, keepProject, lackingModels, putModel, putProject, sweepModels } from "./server";

afterEach(() => vi.unstubAllGlobals());

const fp = (digit: string) => digit.repeat(64);

/** A fetch that gives each answer in turn, and keeps what it was asked. */
function answering(...answers: Response[]) {
  const fetched = vi.fn(async (_input: string, _init?: RequestInit) => answers.shift() ?? new Response("no more answers", { status: 599 }));
  vi.stubGlobal("fetch", fetched);
  return fetched;
}
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });
const refused = (status: number, code: string, message: string) => json({ error: { code, message } }, status);

describe("a model kept on a server", () => {
  it("is lacking where the server says, asked of the server as a write, and nothing is asked when nothing is wanted", async () => {
    const fetched = answering(json({ lacking: [fp("b"), "not one"] }));
    expect(await lackingModels([fp("a"), fp("b"), fp("b"), "../x"])).toEqual([fp("b")]);
    expect(await lackingModels(["../x"])).toEqual([]);
    expect(fetched).toHaveBeenCalledTimes(1);
    const [url, init] = fetched.mock.calls[0];
    expect(url).toBe("api/models/lacking");
    expect(init?.method).toBe("POST");
    expect(init?.headers).toEqual({ "Content-Type": "application/json", "X-Inlay": "1" });
    expect(JSON.parse(String(init?.body))).toEqual({ fingerprints: [fp("a"), fp("b")] });
  });

  it("is not known to be lacking or not when the server refuses to say", async () => {
    answering(refused(400, "bad_request", "fingerprints is not a list of strings."));
    await expect(lackingModels([fp("a")])).rejects.toThrow("fingerprints is not a list");
    answering(json({ ok: true }));
    await expect(lackingModels([fp("a")])).rejects.toThrow("did not say");
  });

  it("is fetched as its bytes, and is undefined when the server keeps none", async () => {
    const bytes = new Uint8Array([0x80, 0xff, 0x00, 1, 2, 3]);
    const fetched = answering(
      new Response(bytes, { status: 200, headers: { "Content-Type": "application/octet-stream", ETag: `"${fp("a")}"` } }),
      refused(404, "not_found", "There is no such model."),
    );
    expect((await getModel(fp("a")))?.bytes).toEqual(bytes);
    expect(await getModel(fp("b"))).toBeUndefined();
    expect(fetched.mock.calls.map(([url]) => url)).toEqual([`api/models/${fp("a")}`, `api/models/${fp("b")}`]);
    // What is no fingerprint is not asked for.
    expect(await getModel("../projects")).toBeUndefined();
    expect(fetched).toHaveBeenCalledTimes(2);
  });

  it("is put as its bytes, marked as the app's own write, and says whether it was written", async () => {
    const bytes = new Uint8Array([0x80, 0xff, 0x00, 1, 2, 3]);
    const fetched = answering(json({ ok: true, fingerprint: fp("a"), size: 6, kept: true }), json({ ok: true, fingerprint: fp("a"), size: 6, kept: false }));
    expect(await putModel({ fingerprint: fp("a"), bytes })).toBe(true);
    expect(await putModel({ fingerprint: fp("a"), bytes })).toBe(false);
    const [url, init] = fetched.mock.calls[0];
    expect(url).toBe(`api/models/${fp("a")}`);
    expect(init?.method).toBe("PUT");
    expect(init?.headers).toEqual({ "Content-Type": "application/octet-stream", "X-Inlay": "1" });
    expect(new Uint8Array(await new Response(init?.body).arrayBuffer())).toEqual(bytes);
  });

  it("is refused with what the server says, for each refusal the server names", async () => {
    const bytes = new Uint8Array([1]);
    for (const [status, code, message] of [
      [400, "bad_request", "The model is empty."],
      [404, "not_found", "There is no such model."],
      [413, "too_large", "The model is too large."],
      [415, "unsupported_media_type", "A model is sent as application/octet-stream."],
      [422, "invalid", "The bytes are not the model the fingerprint names."],
      [507, "models_full", "The server keeps as many models as it can."],
    ] as const) {
      answering(refused(status, code, message));
      await expect(putModel({ fingerprint: fp("a"), bytes })).rejects.toThrow(message);
    }
    await expect(putModel({ fingerprint: "../x", bytes })).rejects.toThrow("fingerprint");
  });

  it("is refused for good whenever the server refuses it in its own words, and not when the answer is not the server's", async () => {
    const bytes = new Uint8Array([1]);
    for (const [status, code, final] of [
      [413, "too_large", true],
      [422, "invalid", true],
      [507, "models_full", true],
      [400, "bad_request", true],
      [404, "not_found", true],
    ] as const) {
      answering(refused(status, code, "No."));
      const error = await putModel({ fingerprint: fp("a"), bytes }).catch((e: unknown) => e);
      expect(error instanceof RefusedModel, String(status)).toBe(final);
      expect((error as Error).message).toBe("No.");
    }
    // Not in the server's own words: a proxy's, which may answer otherwise next time.
    answering(new Response("<html>Request Entity Too Large</html>", { status: 413 }));
    const proxy = await putModel({ fingerprint: fp("a"), bytes }).catch((e: unknown) => e);
    expect(proxy).toBeInstanceOf(Error);
    expect(proxy).not.toBeInstanceOf(RefusedModel);
  });

  it("is never sent when it is larger than the server takes, and that is a refusal for good", async () => {
    const fetched = answering(json({ ok: true, kept: true }));
    const error = await putModel({ fingerprint: fp("a"), bytes: new Uint8Array(MOST_MODEL_BYTES + 1) }).catch((e: unknown) => e);
    expect(error).toBeInstanceOf(RefusedModel);
    expect((error as Error).message).toContain("larger than 64 MB");
    expect(fetched).not.toHaveBeenCalled();
  });
});

describe("sweeping the models of a server", () => {
  it("sends what to keep and from when, and gives what was taken away", async () => {
    const fetched = answering(json({ ok: true, removed: [fp("b"), fp("c")] }), json({ ok: true, removed: [] }));
    expect(await sweepModels([fp("a")], 5000)).toEqual([fp("b"), fp("c")]);
    expect(await sweepModels()).toEqual([]);
    const [url, init] = fetched.mock.calls[0];
    expect(url).toBe("api/models/sweep");
    expect(init?.method).toBe("POST");
    expect(init?.headers).toEqual({ "Content-Type": "application/json", "X-Inlay": "1" });
    expect(JSON.parse(String(init?.body))).toEqual({ keep: [fp("a")], before: 5000 });
    // Without `before`, the server's own: a day before now.
    expect(JSON.parse(String(fetched.mock.calls[1][1]?.body))).toEqual({ keep: [] });
  });

  it("fails as the server does when a project there cannot be read", async () => {
    answering(refused(409, "unreadable", "A project could not be read, so no model was taken away."));
    await expect(sweepModels([], 5000)).rejects.toThrow("A project could not be read");
  });
});

describe("what a server says it lacks when a project is put", () => {
  it("is the models it names, with the token, and putProject gives the token as before", async () => {
    answering(json({ ok: true, token: "t1", lacking: [fp("a"), "nonsense"] }), json({ ok: true, token: "t2", lacking: [] }));
    expect(await keepProject("p", "{}")).toEqual({ token: "t1", lacking: [fp("a")] });
    expect(await putProject("p", "{}")).toBe("t2");
  });

  it("is not said by a server from before models, and a conflict is a conflict", async () => {
    answering(json({ ok: true, token: "t1" }), refused(409, "conflict", "Changed elsewhere."));
    expect(await keepProject("p", "{}")).toEqual({ token: "t1" });
    expect(await keepProject("p", "{}", "t0")).toBe("conflict");
  });
});
