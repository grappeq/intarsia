import { describe, expect, it } from "vitest";
import pkg from "../../package.json";
import { assetName, BY_CONTENTS, chunkName, CODE_BY_CONTENTS } from "./readerName";

describe("the name of an asset in the built app", () => {
  it("is the reader's own for the reader's module, with its version", () => {
    expect(assetName({ names: ["occt-wasm.wasm"] }, "5.18.6")).toBe("assets/occt-wasm-5.18.6.wasm");
    // As an older build tool gives it.
    expect(assetName({ name: "occt-wasm.wasm" }, "5.18.6")).toBe("assets/occt-wasm-5.18.6.wasm");
  });

  it("is after its contents for anything else, the core's module among it", () => {
    for (const asset of [{ names: ["inlay_wasm_bg.wasm"] }, { names: ["index.css"] }, { names: [] }, {}, { name: "occt-wasm.js" }]) expect(assetName(asset, "5.18.6")).toBe(BY_CONTENTS);
  });

  it("is refused for a reader that is not held to one version", () => {
    for (const version of ["^5.18.6", "~5.18.6", "5.x", "latest", ""]) expect(() => assetName({ names: ["occt-wasm.wasm"] }, version), version).toThrow("one version");
  });

  it("is the reader's own for the code that loads the reader's module, and after its contents for any other code", () => {
    expect(chunkName({ name: "occt-wasm" }, "5.18.6")).toBe("assets/occt-wasm-5.18.6.js");
    for (const chunk of [{ name: "index" }, { name: "reader.worker" }, { name: "worker" }, {}]) expect(chunkName(chunk, "5.18.6")).toBe(CODE_BY_CONTENTS);
    expect(() => chunkName({ name: "occt-wasm" }, "^5.18.6")).toThrow("one version");
  });

  it("can be made from the app's package.json, which holds the reader to one version", () => {
    expect(assetName({ names: ["occt-wasm.wasm"] }, pkg.dependencies["occt-wasm"])).toMatch(/^assets\/occt-wasm-\d+\.\d+\.\d+\.wasm$/);
  });
});
