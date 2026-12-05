// The colour field rendered to text: closed it is one button, open it holds the swatches. No window is needed for that.
import { describe, expect, it, vi } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { ColorField, focusLeft } from "./ColorField";

// Layers pulls in the store and its worker; only its two hooks are used, and they do nothing without a window.
vi.mock("./Layers", () => ({ useDismiss: () => {}, focusSoon: () => {} }));

const draw = (value: string, startOpen?: boolean) => renderToStaticMarkup(<ColorField label="Colour" value={value} onChange={() => {}} startOpen={startOpen} />);

describe("the colour field", () => {
  it("is one button with the colour's name when closed, and no swatches", () => {
    const html = draw("#C6CACF");
    expect(html.match(/<button/g)).toHaveLength(1);
    expect(html).toContain("Aluminium");
    expect(html).toContain('aria-expanded="false"');
    // It opens a group of buttons, not a menu: nothing tells a screen reader to expect one.
    expect(html).not.toContain("aria-haspopup");
    expect(html).toContain('aria-label="Colour: Aluminium"');
    expect(html).not.toContain("colour-row");
    expect(html).not.toContain('type="color"');
  });
  it("names a colour that is no swatch by its hex", () => {
    expect(draw("#ABCDEF")).toContain('aria-label="Colour: #abcdef"');
  });
  it("presses the current swatch also when the colour comes with spaces round it", () => {
    expect(draw("  #C6CACF ", true).match(/aria-pressed="true"/g)).toHaveLength(1);
  });
  it("closes when focus goes to something outside, and stays when it goes inside or nowhere", () => {
    const outside = {};
    const inside = {};
    const within = (to: unknown) => to === inside;
    expect(focusLeft(true, outside, within)).toBe(true);
    expect(focusLeft(true, inside, within)).toBe(false);
    // The system's colour picker takes the focus to nothing in the page.
    expect(focusLeft(true, null, within)).toBe(false);
    expect(focusLeft(false, outside, within)).toBe(false);
  });
  it("holds the four groups and the other colour when open, the current swatch pressed", () => {
    const html = draw("#c6cacf", true);
    expect(html).toContain('aria-expanded="true"');
    for (const group of ["Woods", "Plastics", "Metals", "Sheet", "Other"]) expect(html).toContain(`>${group}<`);
    expect(html).toContain('type="color"');
    expect(html.match(/aria-pressed="true"/g)).toHaveLength(1);
    expect(html.match(/class="colour"/g)).toHaveLength(23);
  });
});
