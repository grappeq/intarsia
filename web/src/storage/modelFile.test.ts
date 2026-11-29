import { describe, expect, it } from "vitest";
import type { Project } from "../core/types";
import { checked, fromBase64, isFingerprint, missingModels, modelsIn, modelsOf, modelsOfText, packed, packedText, toBase64, unpacked, unpackedText, withModels, type Model, type ModelStore } from "./modelFile";

/** A project file as the core writes it: two spaces to a level, a line feed at the end. */
const FILE = `{
  "app": "wooden-inlays",
  "kind": "project",
  "formatVersion": 5,
  "project": {
    "id": "p1",
    "name": "Bracket } with a brace and \\"models\\": in its name"
  }
}
`;

const bytesOf = (text: string) => new TextEncoder().encode(text);
/** A fingerprint for the test: one digit, 64 times. */
const fp = (digit: string) => digit.repeat(64);
const model = (fingerprint: string, bytes: Uint8Array, name = `${fingerprint[0]}.step`): Model => ({ fingerprint, name, bytes });
const placed = (fingerprint: string, id: number) => ({ id, fingerprint, name: "part.step", up: "+z" as const, at: [0, 0] as [number, number], size: [1, 1, 1] as [number, number, number] });
const project = (...fingerprints: string[]): Pick<Project, "design"> => ({
  design: { sourceName: "", width: 100, height: 80, scale: 1, mirror: false, regions: [], models: fingerprints.map(placed) },
});
/** A file's models as they are written in it. */
const written = (models: Model[]) => models.map((m) => ({ fingerprint: m.fingerprint, name: m.name, step: toBase64(m.bytes) }));

describe("bytes as base64", () => {
  it("come back as they went in, whatever they are", () => {
    for (const bytes of [new Uint8Array(0), new Uint8Array([0]), new Uint8Array([255, 254, 0, 1]), bytesOf("ISO-10303-21;\nHEADER;"), Uint8Array.from({ length: 256 }, (_, i) => i), Uint8Array.from({ length: 100_000 }, (_, i) => (i * 31) % 256)]) {
      expect(fromBase64(toBase64(bytes))).toEqual(bytes);
    }
    expect(toBase64(bytesOf("abc"))).toBe("YWJj");
  });

  it("are null for text that is not base64", () => {
    for (const text of ["abc", "YW=j", "YWJj====", "YWJ-", "YW_j", "YWJ!"]) expect(fromBase64(text), text).toBeNull();
  });

  it("are read past the spaces and line breaks a file may have got on its way", () => {
    expect(fromBase64("YW Jj\r\n")).toEqual(bytesOf("abc"));
    const long = Uint8Array.from({ length: 300 }, (_, i) => i % 256);
    const wrapped = toBase64(long).replace(/(.{76})/g, "$1\n");
    expect(wrapped).toContain("\n");
    expect(fromBase64(wrapped)).toEqual(long);
  });
});

describe("a fingerprint", () => {
  it("is 64 digits of 0 to 9 and a to f, and nothing else is", () => {
    expect(isFingerprint("0123456789abcdef".repeat(4))).toBe(true);
    for (const bad of ["", "abc", fp("A"), fp("g"), fp("a") + "a", fp("a").slice(1), fp("a") + "\n", 7, null, undefined]) expect(isFingerprint(bad), String(bad)).toBe(false);
  });
});

describe("the models a project uses", () => {
  it("are its placed models' fingerprints, each once, in their order", () => {
    expect(modelsOf(project("b", "a", "b"))).toEqual(["b", "a"]);
    expect(modelsOf(project())).toEqual([]);
    expect(modelsOf({ design: null })).toEqual([]);
  });

  it("are none for a project whose models are not a list, and those that are text for one whose models are damaged", () => {
    expect(modelsOf({ design: { models: "none" } } as never)).toEqual([]);
    expect(modelsOf({ design: { models: [null, { fingerprint: 7 }, { fingerprint: "b" }, {}] } } as never)).toEqual(["b"]);
  });

  it("are read from a project file's text, and are not known for text that is no project file", () => {
    const text = JSON.stringify({ app: "wooden-inlays", kind: "project", project: project("b", "a") });
    expect(modelsOfText(text)).toEqual(["b", "a"]);
    expect(modelsOfText(JSON.stringify({ project: { design: null } }))).toEqual([]);
    for (const none of ["text of a", "[1]", "null", "{}", '{"project": null}', '{"project": 3}']) expect(modelsOfText(none), none).toBeUndefined();
  });

  it("are missing when they are not among those at hand", () => {
    expect(missingModels(project("a", "b", "c"), ["b"])).toEqual(["a", "c"]);
    expect(missingModels(project("a"), ["a", "z"])).toEqual([]);
  });
});

describe("a project file with its models inside", () => {
  const a = model(fp("a"), bytesOf("ISO-10303-21;\nA"), "a part.step");
  // Not text at all: every value a byte can have.
  const b = model(fp("b"), Uint8Array.from({ length: 256 }, (_, i) => i));

  it("is the file as it was, with a section of models before its end", () => {
    const text = withModels(FILE, [a, b]);
    expect(text.startsWith(FILE.slice(0, FILE.lastIndexOf("}")).trimEnd())).toBe(true);
    expect(text.endsWith("\n}\n")).toBe(true);
    const file = JSON.parse(text);
    expect(file.project).toEqual(JSON.parse(FILE).project);
    expect(file.models).toEqual(written([a, b]));
    // Indented as the rest of the file is.
    expect(text).toContain(`\n  "models": [\n    {\n      "fingerprint": "${fp("a")}",`);
  });

  it("gives its models back as they went in", () => {
    expect(modelsIn(withModels(FILE, [a, b]))).toEqual([a, b]);
    // Whatever a file's name is made of.
    const named = model(fp("c"), bytesOf("x"), 'a "part" \\ of\nżółć.step');
    expect(modelsIn(withModels(FILE, [named]))).toEqual([named]);
  });

  it("is the file as it came when it has no models, and such a file has none in it", () => {
    expect(withModels(FILE, [])).toBe(FILE);
    expect(modelsIn(FILE)).toEqual([]);
  });

  it("is made of a file however it is written: without a line feed at its end, with those of Windows, on one line, or empty", () => {
    for (const text of [FILE.trimEnd(), FILE.replace(/\n/g, "\r\n"), JSON.stringify(JSON.parse(FILE)), FILE + "  \n\n"]) {
      const made = withModels(text, [a]);
      expect(JSON.parse(made).project, text).toEqual(JSON.parse(FILE).project);
      expect(modelsIn(made), text).toEqual([a]);
      expect(made.endsWith("\n}\n")).toBe(true);
    }
    // A file that says nothing at all: no comma before the section.
    expect(modelsIn(withModels("{}", [a]))).toEqual([a]);
    expect(modelsIn(withModels("{ }\n", [a]))).toEqual([a]);
  });

  it("is not made of what is no project file, or has its models already", () => {
    expect(() => withModels("[1, 2]", [a])).toThrow("not a project file");
    expect(() => withModels("no braces", [a])).toThrow("not a project file");
    expect(() => withModels(String.fromCharCode(0xfeff) + FILE, [a])).toThrow("not a project file");
    expect(() => withModels(FILE + "}", [a])).toThrow("not a project file");
    expect(() => withModels(withModels(FILE, [a]), [b])).toThrow("already");
  });

  it("has no models when its section says nothing, as the core reads it", () => {
    expect(modelsIn(JSON.stringify({ ...JSON.parse(FILE), models: null }))).toEqual([]);
  });

  it("gives a model once when the file has it twice", () => {
    const twice = JSON.stringify({ ...JSON.parse(FILE), models: written([a, { ...a, name: "again.step" }, b]) });
    expect(modelsIn(twice)).toEqual([a, b]);
  });

  it("says which model cannot be read", () => {
    const broken = (models: unknown) => JSON.stringify({ ...JSON.parse(FILE), models });
    expect(() => modelsIn(broken({}))).toThrow("not a list");
    expect(() => modelsIn(broken([{ fingerprint: fp("a"), name: "a", step: "not base64!" }]))).toThrow("Model 1");
    expect(() => modelsIn(broken([{ fingerprint: fp("a"), name: "a", step: "YWJj" }, { name: "b", step: "YWJj" }]))).toThrow("Model 2");
    expect(() => modelsIn(broken([{ fingerprint: fp("a"), step: "YWJj" }]))).toThrow("Model 1");
    expect(() => modelsIn(broken([null]))).toThrow("Model 1");
    // What is no fingerprint: too short, or in capitals.
    expect(() => modelsIn(broken([{ fingerprint: "aa", name: "a", step: "YWJj" }]))).toThrow("Model 1");
    expect(() => modelsIn(broken([{ fingerprint: fp("A"), name: "a", step: "YWJj" }]))).toThrow("Model 1");
  });
});

describe("models read from a file", () => {
  it("are good when their bytes are what their fingerprint says, and named when they are not", async () => {
    // A fingerprint for the test: the length of the bytes.
    const fingerprintOf = (bytes: Uint8Array) => `len${bytes.length}`;
    const right = model("len3", bytesOf("abc"), "right.step");
    const changed = model("len3", bytesOf("abcd"), "changed.step");
    const { good, bad } = await checked([right, changed], fingerprintOf);
    expect(good).toEqual([right]);
    expect(bad).toEqual(["changed.step"]);
    expect(await checked([], fingerprintOf)).toEqual({ good: [], bad: [] });
    // The core's answer comes later: a promise is waited for.
    expect((await checked([right], async (bytes) => fingerprintOf(bytes))).good).toEqual([right]);
    // A core that cannot tell fails the whole of it: it has said nothing of any model.
    await expect(checked([right], () => Promise.reject(new Error("the core is gone")))).rejects.toThrow("the core is gone");
  });
});

/** A store of models for the test, which says what was asked of it. */
function store(...kept: Model[]) {
  const models = new Map(kept.map((m) => [m.fingerprint, m]));
  const puts: string[] = [];
  const it: ModelStore = {
    get: async (fingerprint) => models.get(fingerprint),
    put: async (m) => {
      puts.push(m.fingerprint);
      if (!models.has(m.fingerprint)) models.set(m.fingerprint, m);
    },
    has: async (fingerprint) => models.has(fingerprint),
  };
  return { ...it, models, puts };
}
/** A fingerprint for the test: the first letter of the bytes, 64 times. */
const byFirst = (bytes: Uint8Array) => fp(String.fromCharCode(bytes[0]));
/** A project that uses models, each placed under its own name. */
const using = (...used: [string, string][]): Pick<Project, "design"> => ({
  design: { sourceName: "", width: 100, height: 80, scale: 1, mirror: false, regions: [], models: used.map(([fingerprint, name], i) => ({ ...placed(fingerprint, i + 1), name })) },
});
const fileOf = (p: Pick<Project, "design">) => `${JSON.stringify({ app: "wooden-inlays", kind: "project", formatVersion: 5, project: { id: "p1", name: "Bracket", ...p } }, null, 2)}\n`;

describe("a project file written to be passed on", () => {
  const a = model(fp("a"), bytesOf("a part"), "kept-as.step");
  const b = model(fp("b"), bytesOf("b part"));

  it("has the models its project uses inside it, and no others", async () => {
    const text = fileOf(using([fp("a"), "bracket.step"]));
    const out = await packed(text, store(a, b));
    expect(out.lacking).toEqual([]);
    expect(modelsIn(out.text)).toEqual([a]);
    // What it says of the project is what it said.
    expect(JSON.parse(out.text).project).toEqual(JSON.parse(text).project);
  });

  it("is the file as it was for a project without models, and for text that is no project file", async () => {
    const plain = fileOf({ design: null });
    expect(await packed(plain, store(a))).toEqual({ text: plain, lacking: [] });
    expect(await packed(FILE, store(a))).toEqual({ text: FILE, lacking: [] });
    expect(await packed("not a file", store(a))).toEqual({ text: "not a file", lacking: [] });
  });

  it("goes without a model that is not kept, and names it as the project does", async () => {
    const text = fileOf(using([fp("a"), "bracket.step"], [fp("c"), "lid.step"], [fp("c"), "lid.step"]));
    const out = await packed(text, store(a));
    expect(out.lacking).toEqual(["lid.step"]);
    expect(modelsIn(out.text).map((m) => m.fingerprint)).toEqual([fp("a")]);
    // With none of them kept the file is as it was.
    expect(await packed(text, store())).toEqual({ text, lacking: ["bracket.step", "lid.step"] });
    expect(packedText("Bracket.task.json", out.lacking)).toBe("Bracket.task.json was written without lid.step, which is not kept in this browser.");
    expect(packedText("Bracket.task.json", ["a.step", "b.step"])).toContain("without a.step and b.step, which are not kept");
    expect(packedText("Bracket.task.json", [])).toBe("");
  });

  it("goes without a model the store cannot give, as one fetched from a place out of reach, and is written all the same", async () => {
    const text = fileOf(using([fp("a"), "bracket.step"], [fp("c"), "lid.step"]));
    const halting = { get: (fingerprint: string) => (fingerprint === fp("a") ? store(a).get(fingerprint) : Promise.reject(new Error("the server is out of reach"))) };
    const out = await packed(text, halting);
    expect(out.lacking).toEqual(["lid.step"]);
    expect(modelsIn(out.text).map((m) => m.fingerprint)).toEqual([fp("a")]);
  });
});

describe("the models of an opened project file", () => {
  const a = model(fp("a"), bytesOf("a part"), "a.step");
  const b = model(fp("b"), bytesOf("b part"), "b.step");

  it("are kept, and the file opens again as it was written", async () => {
    const project = using([fp("a"), "bracket.step"], [fp("b"), "lid.step"]);
    const { text } = await packed(fileOf(project), store(a, b));
    const there = store();
    const report = await unpacked(text, project, there, byFirst);
    expect(report).toEqual({ taken: [fp("a"), fp("b")], bad: [], lacking: [] });
    expect([...there.models.values()]).toEqual([a, b]);
    expect(unpackedText(report)).toBe("");
  });

  it("are left out when their bytes are not what their fingerprint says, and the project then lacks them", async () => {
    const project = using([fp("a"), "bracket.step"], [fp("b"), "lid.step"]);
    const changed = model(fp("b"), bytesOf("something else"), "b.step");
    const there = store();
    const report = await unpacked(withModels(fileOf(project), [a, changed]), project, there, byFirst);
    expect(report).toEqual({ taken: [fp("a")], bad: ["b.step"], lacking: ["lid.step"] });
    expect(there.puts).toEqual([fp("a")]);
    expect(unpackedText(report)).toBe(
      "b.step in the file is not the STEP file the project names, and was left out. The project uses lid.step, which is not kept in this browser: drop the STEP file here to bring it.",
    );
  });

  it("are not lacking when the file goes without them and the store has them", async () => {
    const project = using([fp("a"), "bracket.step"], [fp("c"), "lid.step"]);
    const report = await unpacked(fileOf(project), project, store(a), byFirst);
    expect(report).toEqual({ taken: [], bad: [], lacking: ["lid.step"] });
    expect(unpackedText(report)).toContain("The project uses lid.step");
    expect(await unpacked(fileOf(project), project, store(a, model(fp("c"), bytesOf("c")), b), byFirst)).toEqual({ taken: [], bad: [], lacking: [] });
  });

  it("are kept also when the project does not use them", async () => {
    // A file put together by hand: what it carries is kept, and a sweep takes it away again.
    const project = using([fp("a"), "bracket.step"]);
    const there = store();
    expect((await unpacked(withModels(fileOf(project), [a, b]), project, there, byFirst)).taken).toEqual([fp("a"), fp("b")]);
  });

  it("do not stop the project from opening when they cannot be read, kept or checked", async () => {
    const project = using([fp("a"), "bracket.step"]);
    const damaged = JSON.stringify({ ...JSON.parse(fileOf(project)), models: [{ fingerprint: fp("a"), name: "a.step", step: "not base64!" }] });
    const unread = await unpacked(damaged, project, store(), byFirst);
    expect(unread).toEqual({ taken: [], bad: [], lacking: ["bracket.step"], failed: "Model 1 of this project file cannot be read." });
    expect(unpackedText(unread)).toMatch(/^Its 3D models could not be taken from the file: Model 1 .* The project uses bracket\.step/);

    const full = { ...store(), put: () => Promise.reject(new Error("the browser has no room left")) };
    expect(await unpacked(withModels(fileOf(project), [a]), project, full, byFirst)).toEqual({ taken: [], bad: [], lacking: ["bracket.step"], failed: "the browser has no room left" });

    const noCore = await unpacked(withModels(fileOf(project), [a]), project, store(), () => Promise.reject(new Error("the core is gone")));
    expect(noCore.failed).toBe("the core is gone");
    expect(noCore.taken).toEqual([]);

    // A store that cannot say what it has: the model counts as lacking, and why is said.
    const blind = { ...store(), has: () => Promise.reject(new Error("the database is gone")) };
    expect(await unpacked(fileOf(project), project, blind, byFirst)).toEqual({ taken: [], bad: [], lacking: ["bracket.step"], failed: "the database is gone" });
  });

  it("are named in the plural when there are more than one", () => {
    const text = unpackedText({ taken: [], bad: ["a.step", "b.step", "c.step"], lacking: ["x.step", "y.step"] });
    expect(text).toContain("a.step, b.step and c.step in the file are not the STEP files the project names, and were left out.");
    expect(text).toContain("The project uses x.step and y.step, which are not kept in this browser: drop the STEP files here to bring them.");
  });

  it("say where models are kept, where they are kept elsewhere than in this browser", () => {
    expect(unpackedText({ taken: [], bad: [], lacking: ["x.step"] }, "in the folder Inlays")).toBe("The project uses x.step, which is not kept in the folder Inlays: drop the STEP file here to bring it.");
    expect(packedText("Bracket.task.json", ["lid.step"], "on the server")).toBe("Bracket.task.json was written without lid.step, which is not kept on the server.");
  });
});
