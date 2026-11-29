import { describe, expect, it } from "vitest";
import type { Project } from "../core/types";
import { checked, fromBase64, isFingerprint, missingModels, modelsIn, modelsOf, modelsOfText, toBase64, withModels, type Model } from "./modelFile";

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
