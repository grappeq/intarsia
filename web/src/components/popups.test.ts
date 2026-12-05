import { describe, expect, it } from "vitest";

/** The stylesheet as a file: the tests run without a browser, where a stylesheet imported is empty. */
async function stylesheet(): Promise<string> {
  const fs: { readFileSync(path: URL, encoding: "utf8"): string } = await import("node:" + "fs");
  return fs.readFileSync(new URL("../app.css", import.meta.url), "utf8");
}

/** Everything the rules for exactly this selector say, in a selector list or alone. */
function said(css: string, selector: string): string {
  const flat = css.replace(/\/\*[\s\S]*?\*\//g, "");
  return [...flat.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
    .filter(([, selectors]) => selectors.split(",").some((s) => s.trim() === selector))
    .map(([, , body]) => body)
    .join("\n");
}

describe("the lists and panels that open over the form", () => {
  // Each lies over the fields under it: without a background of its own they show
  // through it, as the cut-out's end mills once did over the plug's tabs.
  const floating = [".tool-select-pop", ".colour-pop", ".offset-pop", ".menu-items", ".help-card", ".num-why"];

  it.each(floating)("%s has a background, a border and a place above what is under it", async (selector) => {
    const body = said(await stylesheet(), selector);
    expect(body).toMatch(/position:\s*(absolute|fixed)/);
    expect(body).toMatch(/z-index:\s*\d+/);
    expect(body).toMatch(/background(-color)?:\s*var\(--surface\)/);
    expect(body).toMatch(/border:/);
  });

  it("leaves the room under the colours unseen", async () => {
    // The side panel scrolls as far as this reaches, so the shadow of the colours is not cut off.
    const css = await stylesheet();
    const body = said(css, ".colour-pop::after");
    expect(body).toMatch(/content:\s*""/);
    expect(body).toMatch(/position:\s*absolute/);
    expect(body).toMatch(/top:\s*100%/);
    expect(body).toMatch(/height:\s*12px/);
    expect(body).not.toMatch(/background|border|box-shadow/);
    // The colours are brought into view down to the end of that room.
    expect(said(css, ".colour-pop")).toMatch(/scroll-margin-bottom:\s*12px/);
  });
});
