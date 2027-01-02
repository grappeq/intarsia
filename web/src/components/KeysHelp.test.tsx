// The table of what the mouse and the keys do, rendered to text: no window is needed for that.
import { describe, expect, it, vi } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { EDIT_KEYS, GESTURES, keysFor } from "./editKeys";
import { KeysHelp } from "./KeysHelp";

// The key list reads the modes, whose screens reach the core.
vi.mock("../core/client", () => ({ core: {} }));

describe("the mouse and keys of editing the drawing", () => {
  it("are shown as caps with a few words each, not as sentences", () => {
    const rows = EDIT_KEYS.flatMap((g) => g.rows);
    expect(EDIT_KEYS.length).toBeGreaterThan(3);
    for (const group of EDIT_KEYS) expect(group.rows.length, group.title).toBeGreaterThan(0);
    for (const row of rows) {
      expect(row.what.length, row.what).toBeLessThanOrEqual(30);
      expect(row.what.endsWith("."), row.what).toBe(false);
      expect(row.keys.length, row.what).toBeGreaterThan(0);
      for (const together of row.keys) {
        expect(together.length, row.what).toBeGreaterThan(0);
        // At most one thing is done with the mouse, and it comes last, after what is held.
        const gestures = together.filter((cap) => (GESTURES as readonly string[]).includes(cap));
        expect(gestures.length, row.what).toBeLessThanOrEqual(1);
        if (gestures.length === 1) expect(together[together.length - 1], row.what).toBe(gestures[0]);
      }
    }
    // No two rows of a group are done the same way.
    for (const group of EDIT_KEYS) {
      const ways = group.rows.flatMap((r) => r.keys.map((k) => `${k.join("+")}: ${r.what}`));
      expect(new Set(ways).size, group.title).toBe(ways.length);
    }
  });

  it("say how a line is drawn, snapped unless Ctrl is held", () => {
    const line = EDIT_KEYS.find((g) => g.title === "Draw a line")!;
    const way = (what: string) => line.rows.find((r) => r.what === what)?.keys;
    expect(way("Next point, snapped")).toEqual([["Click"]]);
    expect(way("Without snapping")).toEqual([["Ctrl", "Click"]]);
    expect(way("In steps of 15°, to points")).toEqual([["Shift", "Click"]]);
    expect(way("Ends it")).toEqual([["Enter"], ["Double click"]]);
    expect(way("Takes a point back")).toEqual([["Backspace"]]);
  });

  it("are shown for what is being done, not all at once", () => {
    const titles = EDIT_KEYS.map((g) => g.title);
    const cases: [string | null, number][] = [["line", 0], ["rectangle", 0], ["ellipse", 2], ["polygon", 0], [null, 0], [null, 1], [null, 5]];
    for (const [tool, selected] of cases) {
      const shown = keysFor(tool, selected);
      expect(shown.length, `${tool} ${selected}`).toBeLessThanOrEqual(4);
      // Every group named is one of the table's.
      for (const title of shown) expect(titles, title).toContain(title);
    }
    expect(keysFor("line", 3)[0]).toBe("Draw a line");
    expect(keysFor("line", 0)).not.toContain("Draw a shape");
    // A double click ends a line: the view's "double click shows all of it" is not true then, and is not shown.
    expect(keysFor("line", 0)).toEqual(["Draw a line"]);
    const shownWithLine = EDIT_KEYS.filter((g) => keysFor("line", 0).includes(g.title)).flatMap((g) => g.rows);
    expect(shownWithLine.filter((r) => r.keys.some((k) => k.join() === "Double click"))).toHaveLength(1);
    // Escape is said wherever a tool is on.
    for (const tool of ["line", "rectangle"]) {
      const rows = EDIT_KEYS.filter((g) => keysFor(tool, 0).includes(g.title)).flatMap((g) => g.rows);
      expect(rows.some((r) => r.keys.some((k) => k.join() === "Esc")), tool).toBe(true);
    }
    expect(keysFor("rectangle", 0)[0]).toBe("Draw a shape");
    expect(keysFor(null, 0)[0]).toBe("Select");
    expect(keysFor(null, 2)[0]).toBe("Arrow keys");
    expect(keysFor(null, 0)).not.toContain("Arrow keys");
    // The view can be moved whatever is selected: only a line being drawn takes its double click.
    expect(keysFor(null, 2)).toContain("View");
    expect(keysFor(null, 0)).toContain("View");
    // In the Rotate mode its own keys, and the view's.
    expect(keysFor(null, 1, "rotate")).toEqual(["Rotate", "View"]);
    expect(keysFor("line", 1, "rotate")).toEqual(["Draw a line"]);
    // Every group is shown in some state.
    expect(keysFor(null, 1, "move")).toEqual(["Move", "View"]);
    const reached = new Set([...cases.flatMap(([tool, selected]) => keysFor(tool, selected)), ...["cuboid", "cylinder", "move", "rotate", "scale"].flatMap((mode) => keysFor(null, 1, mode))]);
    expect([...reached].sort()).toEqual([...titles].sort());
    // Only the groups asked for are drawn, in the order asked for.
    const html = renderToStaticMarkup(<KeysHelp only={["View", "Draw a line"]} />);
    expect([...html.matchAll(/<h4>([^<]*)<\/h4>/g)].map((m) => m[1])).toEqual(["View", "Draw a line"]);
  });

  it("draw keys as keys and the mouse as gestures", () => {
    const html = renderToStaticMarkup(<KeysHelp />);
    expect(html).toContain("<kbd>Shift</kbd>");
    expect(html).toContain('<span class="gesture">Drag</span>');
    expect(html).not.toContain("<kbd>Drag</kbd>");
    expect(html).toContain('<span class="or">or</span>');
    expect(html).not.toContain("<li>");
    for (const group of EDIT_KEYS) expect(html).toContain(`<h4>${group.title}</h4>`);
    const rows = EDIT_KEYS.flatMap((g) => g.rows).length;
    expect(html.match(/<dd>/g)?.length).toBe(rows);
  });
});
