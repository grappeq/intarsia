import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { brotliDecompressSync, gunzipSync } from "node:zlib";
import { describe, expect, it } from "vitest";
import { compressed, isProgram, precompress, toCompress } from "./precompress.mjs";

describe("the app's large files laid ready compressed", () => {
  it("are the modules of WebAssembly, and nothing else", () => {
    expect(toCompress(["index-abc.js", "occt-wasm-5.18.6.wasm", "inlay_wasm_bg-abc.wasm", "index.css", "occt-wasm-5.18.6.js", "x.wasm.gz", "font.woff2"])).toEqual(["inlay_wasm_bg-abc.wasm", "occt-wasm-5.18.6.wasm"]);
    expect(toCompress([])).toEqual([]);
  });

  it("come back as they were from both codings, and are smaller", () => {
    const bytes = Buffer.from("a module of WebAssembly, said many times over. ".repeat(500));
    const { br, gz } = compressed(bytes);
    expect(brotliDecompressSync(br).equals(bytes)).toBe(true);
    expect(gunzipSync(gz).equals(bytes)).toBe(true);
    expect(br.length).toBeLessThan(bytes.length / 10);
    expect(gz.length).toBeLessThan(bytes.length / 10);
  });

  it("are written beside the files they are of, which stay as they are", () => {
    const dir = mkdtempSync(join(tmpdir(), "inlay-precompress-"));
    try {
      const module = Buffer.from("\0asm".repeat(2000));
      writeFileSync(join(dir, "reader.wasm"), module);
      // A name that an address would read otherwise than a path does.
      writeFileSync(join(dir, "odd #1 50%.wasm"), module);
      writeFileSync(join(dir, "index.js"), "console.log(1)");
      const done = precompress(dir);
      expect(done.map((file) => [file.name, file.size])).toEqual([
        ["odd #1 50%.wasm", module.length],
        ["reader.wasm", module.length],
      ]);
      expect(readdirSync(dir).sort()).toEqual(["index.js", "odd #1 50%.wasm", "odd #1 50%.wasm.br", "odd #1 50%.wasm.gz", "reader.wasm", "reader.wasm.br", "reader.wasm.gz"]);
      expect(readFileSync(join(dir, "reader.wasm")).equals(module)).toBe(true);
      expect(brotliDecompressSync(readFileSync(join(dir, "reader.wasm.br"))).equals(module)).toBe(true);
      expect(gunzipSync(readFileSync(join(dir, "reader.wasm.gz"))).equals(module)).toBe(true);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("fails for a folder that is not there, so that a build without them does not pass for one with", () => {
    expect(() => precompress(join(tmpdir(), "inlay-precompress-no-such-folder"))).toThrow();
  });

  it("are made when the script is what node was started with, and not when a test takes its functions", () => {
    const here = fileURLToPath(new URL("./precompress.mjs", import.meta.url));
    expect(isProgram(here, here)).toBe(true);
    expect(isProgram(fileURLToPath(import.meta.url), here)).toBe(false);
    expect(isProgram(undefined, here)).toBe(false);
    expect(isProgram(join(tmpdir(), "no-such-script.mjs"), here)).toBe(false);
  });
});
