// The legend of the bar's side picture has the colours the layer is drawn in, in either theme.

import { describe, expect, it } from "vitest";

const { readFileSync }: { readFileSync(path: URL, encoding: "utf8"): string } = await import("node:" + "fs");
const css = readFileSync(new URL("./reach.css", import.meta.url), "utf8");

/** The body of the rule of `selector`. */
const rule = (selector: string) => css.split(`\n${selector} {`)[1].split("}")[0];

describe("the legend's swatches", () => {
  it.each(["reach", "nocut"])("shows %s as the picture does: the same colour in the same share over the material", (kind) => {
    const drawn = rule(`.reach-layer rect.${kind}`);
    const colour = /fill: (var\(--[\w-]+\))/.exec(drawn)![1];
    const share = Math.round(Number(/fill-opacity: ([\d.]+)/.exec(drawn)![1]) * 100);
    expect(rule(`.jaw-legend i.${kind}`)).toContain(`background: color-mix(in srgb, ${colour} ${share}%, var(--stock));`);
  });
});
