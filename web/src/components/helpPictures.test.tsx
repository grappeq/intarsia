import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { HELP, type HelpEntry } from "./help";

const entries = Object.entries(HELP) as [string, HelpEntry][];

/** One attribute of a tag, whatever order its attributes come in. */
function attribute(tag: string, name: string): string | undefined {
  return tag.match(new RegExp(` ${name}="([^"]*)"`))?.[1];
}

/** The words of a picture's markup, each with where it is placed. */
function texts(markup: string): { x: number; y: number; word: string; tag: string }[] {
  return [...markup.matchAll(/(<text[^>]*>)([^<]*)</g)].map((m) => ({ x: Number(attribute(m[1], "x")), y: Number(attribute(m[1], "y")), word: m[2], tag: m[1] }));
}

/** About how wide a word is drawn, at the pictures' 10 units a letter's height. */
const WIDE = 5.3;

describe("the help pictures", () => {
  it("are there for the fields that are told apart by a picture", () => {
    const pictured = ["tabs", "blankMargin", "boardMargin", "cutOutBorder", "reliefKeep", "trimDepth", "facingStart", "facingDepth", "fromModel", "margin", "stepover", "stepdown", "shoulder", "stepoverV", "howHard", "helix"] as const;
    for (const topic of pictured) expect(HELP[topic].picture, topic).toBeDefined();
  });

  it("are each drawn in the 160 by 90 frame, with every word inside it", () => {
    for (const [topic, entry] of entries) {
      if (!entry.picture) continue;
      const markup = renderToStaticMarkup(<>{entry.picture}</>);
      const frames = markup.match(/<svg[^>]*>/g) ?? [];
      expect(frames.length, topic).toBeGreaterThan(0);
      for (const frame of frames) expect(frame, topic).toContain('viewBox="0 0 160 90"');
      for (const { x, y, word, tag } of texts(markup)) {
        // From where it is anchored, the word runs on to the right, to the left or both ways.
        const anchor = attribute(tag, "text-anchor") ?? "start";
        const wide = word.length * WIDE;
        const left = anchor === "end" ? x - wide : anchor === "middle" ? x - wide / 2 : x;
        expect(left, `${topic}: "${word}"`).toBeGreaterThanOrEqual(0);
        expect(left + wide, `${topic}: "${word}"`).toBeLessThanOrEqual(160);
        expect(y, `${topic}: "${word}"`).toBeGreaterThanOrEqual(4);
        expect(y, `${topic}: "${word}"`).toBeLessThanOrEqual(88);
      }
    }
  });

  it("name a measure beside its line, level with its middle", () => {
    const markup = renderToStaticMarkup(<>{HELP.stepdown.picture}</>);
    // The stepdown is measured from 28 to 50 at x 99: its name starts 7 to the right, at the height of 39.
    expect(markup).toContain('d="M96 28H102M99 28V50M96 50H102"');
    const [name] = texts(markup);
    expect(name.word).toBe("stepdown");
    expect([name.x, name.y, attribute(name.tag, "dominant-baseline")]).toEqual([106, 39, "central"]);
  });

  it("have words that the frame check reads: none is passed over for want of a place", () => {
    const worded = entries.filter(([, entry]) => entry.picture).flatMap(([, entry]) => texts(renderToStaticMarkup(<>{entry.picture}</>)));
    expect(worded.length).toBeGreaterThan(30);
    for (const { x, y, word } of worded) expect(Number.isFinite(x) && Number.isFinite(y), word).toBe(true);
  });

  it("leave the same board on every side of a cut-out plug", () => {
    const markup = renderToStaticMarkup(<>{HELP.cutOutBorder.picture}</>);
    // The board is 2 to 158 by 2 to 88, and the cut runs 22 inside it all round.
    expect(markup).toContain('x="24" y="24" width="112" height="42"');
  });

  it("show the blank, the board and the cut-out board each by its own name", () => {
    const words = (topic: "blankMargin" | "boardMargin" | "cutOutBorder") => texts(renderToStaticMarkup(<>{HELP[topic].picture}</>)).map((t) => t.word);
    expect(words("blankMargin")).toEqual(["blank"]);
    expect(words("boardMargin")).toEqual(["board"]);
    expect(words("cutOutBorder")).toEqual(["board", "plug"]);
  });

  it("show a pocket cleared whole and a pocket cleared at its corners, for Only what is left", () => {
    expect(HELP.pocketRest.title).toBe("Only what is left");
    expect(HELP.pocketRest.text).toContain("material");
    expect(HELP.pocketRest.text).not.toMatch(/wood/i);
    const markup = renderToStaticMarkup(<>{HELP.pocketRest.picture}</>);
    expect(markup.match(/<svg/g)?.length).toBe(2);
    // The leftover is marked in the second view only: four corners.
    expect(markup.match(/class="help-left"/g)?.length).toBe(1);
    expect(markup.match(/M20 8h18|M140 8v18|M20 68v-18|M140 68h-18/g)?.length).toBe(4);
  });
});
