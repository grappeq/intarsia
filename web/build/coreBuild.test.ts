import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { coreBuild, CORE_BUILD_ID, hashOfCore } from "./coreBuild.mjs";

const dir = mkdtempSync(join(tmpdir(), "core-build-"));
afterAll(() => rmSync(dir, { recursive: true, force: true }));

const loaded = (file: string) => {
  const plugin = coreBuild(file);
  const id = (plugin.resolveId as (id: string) => string)(CORE_BUILD_ID);
  return (plugin.load as (id: string) => string)(id);
};

describe("the build of the core", () => {
  it("is told by the bytes of its wasm, anew each time the module is made", () => {
    const file = join(dir, "core.wasm");
    writeFileSync(file, "one");
    const one = hashOfCore(file);
    expect(one).toMatch(/^[0-9a-f]{32}$/);
    expect(loaded(file)).toBe(`export default "${one}";`);
    writeFileSync(file, "two");
    expect(hashOfCore(file)).not.toBe(one);
    expect(loaded(file)).toBe(`export default "${hashOfCore(file)}";`);
  });

  it("is nothing where there is no wasm", () => {
    expect(hashOfCore(join(dir, "none.wasm"))).toBe("");
    expect(loaded(join(dir, "none.wasm"))).toBe('export default "";');
  });
});
