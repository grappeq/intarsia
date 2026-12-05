import { describe, expect, it } from "vitest";
import { FIELD, insertMarginField } from "./fieldLabels";
import { HELP } from "./help";

const NEW: (keyof typeof HELP)[] = [
  "engagement",
  "glueGap",
  "sawGap",
  "allowance",
  "plugBoard",
  "insertThickness",
  "plugThickness",
  "blankMargin",
  "facingMargin",
  "tipClearance",
  "bevelWidth",
];

describe("the help entries", () => {
  it("each have a title and a text", () => {
    for (const [topic, entry] of Object.entries(HELP)) {
      expect(entry.title.trim(), topic).not.toBe("");
      expect(entry.text.trim(), topic).not.toBe("");
    }
  });

  it("keep the new field entries short and plain", () => {
    for (const topic of NEW) {
      const entry = HELP[topic] as { text: string };
      expect(entry.text.length, topic).toBeLessThanOrEqual(220);
      expect(entry.text.match(/[.:]\s/g)?.length ?? 0, topic).toBeLessThanOrEqual(1);
    }
  });
});

describe("the field labels", () => {
  it("each have an entry, and the entry is titled as the field is, where it has its own", () => {
    for (const [name, field] of Object.entries(FIELD)) {
      expect(HELP[field.help], name).toBeDefined();
    }
    for (const topic of NEW) expect(Object.values(FIELD).some((f) => f.help === topic), topic).toBe(true);
    for (const [name, field] of Object.entries(FIELD)) {
      const title = HELP[field.help].title;
      expect(field.label.startsWith(title), `${name}: "${field.label}" / "${title}"`).toBe(true);
    }
  });

  it("name the fields as the page now calls them", () => {
    expect(FIELD.engagement.label).toBe("Plug goes in by");
    expect(FIELD.sawGap.label).toBe("Gap for the saw");
    expect(FIELD.allowance.label).toBe("Gap all round");
    expect(FIELD.plugBoard.label).toBe("Plug board thickness");
    expect(FIELD.plugThickness.label).toBe("Blank thickness");
    expect(FIELD.blankMargin.label).toBe("Blank beyond the shapes");
    expect(FIELD.facingMargin.label).toBe("Face beyond the shapes");
    expect(FIELD.bevelWidth.label).toBe("Bevel width");
    expect(HELP[FIELD.clearRound.help].title).toBe(FIELD.clearRound.label);
  });

  it("name a flat inlay's margin for what it makes: a blank for a plug, a board for loose inserts", () => {
    expect(insertMarginField("backer").label).toBe("Blank beyond the shapes");
    expect(insertMarginField("loose").label).toBe("Board beyond the shapes");
    expect(HELP[insertMarginField("loose").help].text).toContain("insert board");
  });

  it("give the through cut and the cut-out board their help", () => {
    expect(FIELD.throughCut.help).toBe("throughCut");
    expect(FIELD.cutOutBorder.help).toBe("cutOutBorder");
  });

  it("are no longer called by the old names anywhere in the help", () => {
    const all = JSON.stringify(Object.values(HELP).map((e) => [e.title, e.text]));
    for (const old of ["Saw gap", "Fit allowance", "Engagement", "By material", "Suggestions as", "Suggestions start at"]) expect(all).not.toContain(old);
  });
});
