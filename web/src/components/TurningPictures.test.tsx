// The pictures of the turning panels, rendered to text with a made-up outline, and the call to the core they come from.
import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { turnedOutlineOf, type TurnedOutline } from "../core/turnedOutline";
import type { PlacedModel, Project } from "../core/types";
import { PartingPicture, ProfilePicture } from "./TurningPictures";

const outline: TurnedOutline = {
  error: null,
  low: 6,
  length: 58,
  points: [[0, 6], [17, 6], [17, 4.5], [19, 4.5], [19, 6], [58, 6]],
  corners: [0, 17, 19, 58],
  notRound: [],
  bar: { length: 90, reaches: 7, jawsGrip: { chuck: 4, secondChuck: null }, farHeld: false },
};

describe("the call for a turned part's outline", () => {
  const placed = { id: 1 } as PlacedModel;
  const project = { name: "p" } as Project;

  it("is null while the core has no such call", () => {
    expect(turnedOutlineOf({}, new Float32Array(0), placed, project)).toBeNull();
  });

  it("hands over the triangles, and the part and the project as text", () => {
    const asked: unknown[] = [];
    const wasm = { turnedOutline: (...args: unknown[]) => (asked.push(...args), JSON.stringify(outline)) };
    const triangles = new Float32Array(9);
    expect(turnedOutlineOf(wasm, triangles, placed, project)).toEqual(outline);
    expect(asked).toEqual([triangles, '{"id":1}', '{"name":"p"}']);
  });
});

describe("the profile's picture", () => {
  const draw = (task: { from?: number; to?: number }, left?: { from: number; to: number; deep: number; groove: boolean }[]) => renderToStaticMarkup(<ProfilePicture outline={outline} task={task} left={left} onChange={() => undefined} />);

  it("has two handles the keyboard reaches, at the ends of the stretch", () => {
    const html = draw({ from: 12 });
    expect(html.match(/role="slider"/g)).toHaveLength(2);
    expect(html.match(/tabindex="0"/g)).toHaveLength(2);
    expect(html).toContain('aria-valuenow="12"');
    expect(html).toContain('aria-valuenow="58"');
  });

  it("draws the chuck to X 0, the jaws' tips, the bar from there and its grey end in the jaws before it", () => {
    const html = draw({});
    expect(html).toMatch(/class="turning-chuck" x="0"[^>]*width="22"/);
    expect(html).toMatch(/class="turning-raw" x="22"/);
    const [, x, width] = /class="turning-held" x="([\d.]+)"[^>]*width="([\d.]+)"/.exec(html)!;
    expect(Number(x) + Number(width)).toBeCloseTo(22);
  });

  it("marks what the mills cannot reach, over and under the axis", () => {
    expect(draw({})).not.toContain("turning-left");
    expect(draw({}, [{ from: 17, to: 19, deep: 1.5, groove: true }]).split('class="turning-left"')[1].match(/<rect/g)!.length).toBeGreaterThanOrEqual(2);
  });
});

describe("the parting off's picture", () => {
  it("says the neck that is left, or that it is cut through", () => {
    expect(renderToStaticMarkup(<PartingPicture outline={outline} neck={2} slot={4} held={false} />)).toContain("with a neck of 2 mm");
    expect(renderToStaticMarkup(<PartingPicture outline={outline} neck={0} slot={4} held />)).toContain("cut right through");
  });

  it("draws the slot past the part's far end, the mill past the axis below 0", () => {
    const draw = (neck: number) => renderToStaticMarkup(<PartingPicture outline={outline} end="far" neck={neck} slot={4} held />);
    expect(draw(2)).toContain("The slot at the part&#x27;s far end, with a neck of 2 mm");
    expect(draw(-1)).toContain("far end, cut right through");
    const mill = (html: string) => /class="turning-mill" x="([\d.]+)" y="0" width="[\d.]+" height="([\d.]+)"/.exec(html)!.slice(1).map(Number);
    expect(mill(draw(-1))[1]).toBeGreaterThan(mill(draw(0))[1]);
    // The part runs from 6 to 64 mm along the bar, and the far slot begins where it ends.
    expect(mill(draw(0))[0]).toBeGreaterThan(mill(renderToStaticMarkup(<PartingPicture outline={outline} neck={0} slot={4} held />))[0]);
  });
});
