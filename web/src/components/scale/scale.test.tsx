// The Scale mode's row, its handles in the flat drawing and what the drawing shows meanwhile, rendered to text.

import { describe, expect, it, vi } from "vitest";

vi.mock("../../core/client", () => ({ core: {} }));

import { renderToStaticMarkup } from "react-dom/server";
import type { Design, PlacedModel } from "../../core/types";
import { SCALE_ONE_PART } from "../../state/arrangeParts";
import { setEditMode } from "../../state/editMode";
import { turnedNow } from "../../state/rotateTurned";
import { newProject } from "../../state/model";
import { MODES } from "../modes";
import { ScaleHandles2D } from "./Handles2D";
import { looksOf, meanwhile } from "./mode";
import { ScaleRow } from "./ScaleRow";
import type { Scale } from "./useScale";

const design: Design = { sourceName: "", width: 200, height: 120, scale: 1, mirror: false, regions: [], layers: [] };
const made = (more: Partial<Scale["now"]> = {}, rest: Partial<Scale> = {}): Scale =>
  ({
    on: true,
    linked: true,
    preview: null,
    revision: 0,
    taken: { w: 0, h: 0, percent: 0 },
    factor: null,
    zRef: "top",
    setZRef: () => undefined,
    anchorIndex: 6,
    setAnchor: () => undefined,
    tall: null,
    keeps: null,
    why: null,
    host: { edit: () => undefined },
    now: { project: "p", design, shapes: [1], parts: [], box: { x: 10, y: 20, width: 40, height: 20 }, anchor: [0, 0], linked: rest.linked ?? true, base: [40, 20], ...more },
    ...rest,
  }) as Scale;

const bracket: PlacedModel = { id: 7, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [10, 20], size: [48, 24, 6], scale: 1.2 };
/** The one part selected, at 120 % of its file's size. */
const ofPart = (rest: Partial<Scale> = {}): Scale => {
  const project = { ...newProject(), design: { ...design, models: [bracket] } };
  const part = turnedNow(project, { project: project.id, shapes: [], parts: [7], anchor: 6, zRef: "top" });
  return made({ shapes: [], parts: [7], part, box: { x: 10, y: 20, width: 48, height: 24 }, base: [40, 20] }, { tall: 6, ...rest });
};

const row = (scale: Scale) => renderToStaticMarkup(<ScaleRow scale={scale} />);
const handles = (scale: Scale) => renderToStaticMarkup(<svg>{<ScaleHandles2D scale={scale} pixel={0.5} height={120} toPicture={() => null} />}</svg>);

describe("the Scale mode", () => {
  it("comes after Rotate, with S", () => {
    expect(MODES.map((mode) => mode.name)).toEqual(["cuboid", "cylinder", "move", "rotate", "scale"]);
    expect([MODES[4].key, MODES[4].title]).toEqual(["s", "Scale"]);
    setEditMode(null);
  });

  it("has one handle with the chain closed, three with it open, one for a part alone, and none for several things with a part", () => {
    expect(handles(made()).match(/role="button"/g)).toHaveLength(1);
    const open = handles(made({}, { linked: false }));
    expect([...open.matchAll(/aria-label="([^"]+)"/g)].map((m) => m[1])).toEqual(["Width and height", "Width", "Height"]);
    expect(open).toContain("scale-cross");
    const part = handles(made({ parts: [7] }));
    expect(part).not.toContain('role="button"');
    expect(part).toContain("selection-box");
    expect(handles(ofPart()).match(/role="button"/g)).toHaveLength(1);
    const making = { shapes: [], part: { id: 7, was: 1.2, pivot: [10, 20, 6] as const, lift: 0 }, box: { x: 10, y: 20, width: 48, height: 24 }, anchor: [0, 0] as const, fx: 2, fy: 2, handle: null, place: null, label: "" };
    // While the core makes it there is its frame at the new size, and no handle.
    const out = handles(ofPart({ preview: making as unknown as Scale["preview"] }));
    expect(out).not.toContain('role="button"');
    expect(out).toContain('width="96"');
  });

  it("draws the 3D view anew when it is turned on or off", () => {
    expect(looksOf(made({}, { on: false }))).not.toBe(looksOf(made()));
    expect(looksOf(made({ box: { x: 10, y: 20, width: 80, height: 20 } }))).not.toBe(looksOf(made()));
    expect(looksOf(made())).toBe(looksOf(made()));
  });

  it("has no height handle for a straight line, and its H greyed", () => {
    const line = made({ box: { x: 10, y: 20, width: 40, height: 0 }, base: [40, 0] }, { linked: false });
    expect(handles(line)).toContain('aria-label="Width"');
    expect(handles(line)).not.toContain('aria-label="Height"');
    expect(row(line)).not.toContain("NaN");
    expect(row(line).match(/disabled=""/g)).toHaveLength(1);
  });

  it("shows the size and the percentage, and a dash's place where the sides went apart", () => {
    expect(row(made())).toContain('value="100"');
    const apart = row(made({ base: [20, 20] }));
    expect(apart).toContain('placeholder="–"');
    expect(apart).not.toContain('value="200"');
  });

  it("has a part's fields typed in, its height shown, the chain closed for good and 100 % the size in its file", () => {
    const out = row(ofPart());
    expect(out).toContain('value="120"');
    expect(out.match(/readOnly=""/g)).toHaveLength(1);
    expect(out).toMatch(/<button[^>]*disabled=""[^>]*aria-pressed="true"[^>]*title="A part scales evenly"/);
    // A size typed and waiting is shown in every field.
    const waiting = row(ofPart({ factor: 0.5 }));
    for (const value of ["24", "12", "60", "3"]) expect(waiting).toContain(`value="${value}"`);
    expect(row(ofPart({ keeps: "The core says no." }))).toContain("The core says no.");
  });

  it("only shows the size of several things with a part, with why", () => {
    const out = row(made({ parts: [7] }, { tall: 5, keeps: SCALE_ONE_PART }));
    expect(out).toContain(SCALE_ONE_PART);
    expect(out).toContain("Tall");
    expect(out.match(/readOnly=""/g)).toHaveLength(3);
    expect(out).not.toContain("Keep the proportions");
  });

  it("stretches the selected shapes in the drawing about the reference point, and no part's", () => {
    const preview = { shapes: [1], box: { x: 10, y: 20, width: 40, height: 20 }, anchor: [1, 0] as const, fx: 2, fy: 1.5, handle: "both" as const, place: { u: 0, v: 1, out: [-1, 1] as const, off: 17, shift: [0, 0] as const }, label: "200%" };
    const shown = meanwhile(design, { preview });
    expect(shown.transform(1, undefined)).toBe("translate(50 100) scale(2 1.5) translate(-50 -100)");
    expect(shown.transform(2, undefined)).toBeUndefined();
    expect(shown.transform(1, 7)).toBeUndefined();
    expect(shown.transform(-1, 7)).toBeUndefined();
    // Meanwhile the frame at the start stays, and only the handle dragged, with its label.
    const out = handles(made({}, { preview }));
    expect(out).toContain("scale-start");
    expect(out).toContain("200%");
    expect(out.match(/role="button"/g)).toHaveLength(1);
  });
});

describe("the Scale mode's row of a cuboid or a cylinder made here", () => {
  const sizes = (kind: "cuboid" | "cylinder", values: Record<string, number>, off = false) =>
    row(ofPart({ made: { kind, values, off, settled: { width: 0, height: 0, tall: 0, diameter: 0 }, type: () => undefined } }));
  const labels = (html: string) => [...html.matchAll(/<label[^>]*>([^<]*)<\/label>/g)].map((m) => m[1]);

  it("has its own sizes, each to be typed, and no chain or percentage", () => {
    const html = sizes("cuboid", { width: 48, height: 24.5, tall: 6 });
    expect(labels(html)).toEqual(["W", "H", "Tall"]);
    expect(html).toContain('value="24.5"');
    expect(html).not.toContain("readOnly");
    expect(html).not.toContain("Keep the proportions");
    // The two grids of the reference point stay.
    expect(html.match(/<button/g)!.length).toBeGreaterThanOrEqual(9);
    expect(labels(sizes("cylinder", { diameter: 20, tall: 30 }))).toEqual(["Diameter", "Tall"]);
  });

  it("is greyed while the part cannot be changed, and a part without it is as before", () => {
    expect(sizes("cylinder", { diameter: 20, tall: 30 }, true).match(/<input[^>]*disabled=""/g)).toHaveLength(2);
    expect(labels(row(ofPart()))).toEqual(["W", "H", "Tall", "Scale"]);
  });
});
