import source from "./commands.ts?raw";
import { describe, expect, it } from "vitest";
import { FIELD, SAME_AS_PLUG_BLANK, START_ON_MATERIAL_LEFT } from "../components/fieldLabels";

// The agent's notes say what a setting is called on the page: those names are the page's own.
describe("the names the setting notes give for the page", () => {
  const named = [...source.matchAll(/On the page: ([^"]+?)\."/g)].flatMap((m) =>
    m[1].split(" or ").map((name: string) => name.replace(/ \([^)]*\)$/, "").trim()),
  );
  const labels = new Set<string>([...Object.values(FIELD).map((f) => f.label), SAME_AS_PLUG_BLANK, START_ON_MATERIAL_LEFT]);

  it("are there", () => {
    expect(named.length).toBeGreaterThanOrEqual(12);
  });

  it("are each a label the page has", () => {
    for (const name of named) expect(labels.has(name), name).toBe(true);
  });
});
