import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { HELP } from "./help";
import { addHint, nameNeeds, stepoverTopic } from "./toolSheetTexts";
// The sources of the Tools tab's components, read for the texts they show.
import dialogs from "./LibraryDialogs.tsx?raw";
import materials from "./MaterialsView.tsx?raw";
import profiles from "./ProfilesView.tsx?raw";
import card from "./ToolCard.tsx?raw";
import list from "./ToolsView.tsx?raw";

describe("the texts of the Tools tab", () => {
  it("hold no line that explains, always on screen", () => {
    const gone: [string, string][] = [
      [card, "A tool cannot be used on a material it has no settings for"],
      [card, "One plain row per material"],
      [card, "Yours alone: a project file passed on"],
      [card, "Removes it from your tools"],
      [card, "Fill in the sizes"],
      [card, "Or type your own"],
      [card, "written for other programs. No operation"],
      [card, "A line about the whole tool"],
      [list, "Pick a tool to see it drawn to scale"],
      [list, "Every cut is made with one of your tools"],
      [dialogs, "is listed below, with why"],
      [profiles, "you need none to cut"],
      [profiles, "On a tool's sheet a row is given"],
      [materials, "is left out of the libraries written for those apps"],
      [materials, "only been proven in wood"],
    ];
    for (const [text, line] of gone) expect(text, line).not.toContain(line);
  });

  it("do not say twice what Tool settings shows: where the tool goes, and its Fusion 360 type", () => {
    expect(card).not.toContain("which Makera libraries it goes into");
    expect(card).not.toContain('"its Fusion 360 type"');
  });

  it("have a help mark where a line was moved to a card", () => {
    expect(card).toContain('For <HelpTip topic="rowFor" />');
    expect(card).toContain('How hard <HelpTip topic="howHard" />');
    expect(card).toContain('<Block title="Stock and source" help="stockAndSource">');
    expect(card).toContain('<Fact label="Number" help="toolNumber"');
    expect(card).toMatch(/label="Goes to"\s+help="toolGoesTo"/);
    expect(list).toContain('Start with the tools you own <HelpTip topic="toolsYouOwn" />');
    expect(materials.split(`<HelpTip topic="materialMakera" />`)).toHaveLength(3);
  });

  it("give a V-bit's stepover its own card, and every other tool's the plain one", () => {
    expect(card).toContain("Stepover <HelpTip topic={stepoverTopic(tool.kind)} />");
    expect(stepoverTopic("v_bit")).toBe("stepoverV");
    for (const kind of ["flat_end", "ball_end", "corner_round", "thread_mill", "drill"] as const) expect(stepoverTopic(kind), kind).toBe("stepover");
    expect(HELP.stepoverV.title).toBe("Stepover of a V-bit");
    expect(HELP.stepoverV.text).toContain("only the tip cuts");
    expect(HELP.stepoverV.text).toContain("Ridges on the floor, at most");
  });

  it("say what a suggested name still needs, by the kind of tool, and always the sizes", () => {
    expect(nameNeeds("flat_end")).toBe("No suggested name yet. One needs the sizes (the flute length too).");
    expect(nameNeeds("ball_end")).toBe("No suggested name yet. One needs the sizes.");
    expect(nameNeeds("v_bit")).toBe("No suggested name yet. One needs the sizes (the angle, or the tip under the rounding).");
    // A corner rounder's name never comes from an angle: only from its tip.
    expect(nameNeeds("corner_round")).toBe("No suggested name yet. One needs the sizes (the tip under the rounding too).");
    expect(nameNeeds("drill")).toBe(nameNeeds("flat_end"));
    expect(nameNeeds("thread_mill")).toBe("No suggested name yet. One needs the sizes (the thread, the pitch and the flute length).");
    expect(card).toContain('{isNew && name === "" && !offered && <span className="muted">{nameNeeds(draft.kind)}</span>}');
  });

  it("draw the measure of a V-bit's ridge in the colour that reads on wood", () => {
    expect(renderToStaticMarkup(HELP.stepoverV.picture)).toContain('<path class="help-dim on-material" d="M112 44H118M115 44V56M112 56H118">');
  });

  it("keep what the cut lines said, in the cards", () => {
    expect(HELP.rowFor.text).toContain("one plain row");
    expect(HELP.rowFor.text).toContain("one profile");
    expect(HELP.stockAndSource.text).toContain("Yours alone");
    expect(HELP.toolsYouOwn.text).toContain("A V-carve inlay needs a V-bit");
    expect(HELP.materialMakera.text).toContain("left out of the libraries");
  });

  it("say in the Add a tool menu that a ball end mill is for a contour's groove, and that only a thread mill is kept", () => {
    expect(addHint("ball_end")).toBe("For a contour's groove.");
    expect(addHint("thread_mill")).toBe("Kept, not cut with here.");
    for (const kind of ["flat_end", "v_bit", "corner_round", "drill"] as const) expect(addHint(kind), kind).toBeUndefined();
    expect(list).toContain('hint: addHint("ball_end")');
    expect(list).not.toMatch(/Ball end mill",\s*hint: "Kept/);
  });
});
