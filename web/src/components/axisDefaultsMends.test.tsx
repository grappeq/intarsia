// The words and the pictures of the 4th-axis settings, rendered to text: no window and no core are needed for that.
import { describe, expect, it, vi } from "vitest";

const seen = vi.hoisted(() => ({ machine: undefined as unknown, sent: [] as unknown[] }));

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));
vi.mock("../state/store", () => ({ useApp: () => ({ project: { id: "p", base: {}, machine: seen.machine }, machine: seen.machine }), useDispatch: () => (action: unknown) => seen.sent.push(action) }));
vi.mock("./axisLines", () => ({ useMissingLine: () => null }));

import { renderToStaticMarkup } from "react-dom/server";
import type { Machine } from "../core/types";
import { DEFAULT_MACHINE } from "../state/model";
import { TurnPicture } from "./AxisPictures";
import { AxisSettings } from "./AxisSettings";

type Files = { readFileSync(path: URL): Uint8Array };
const { readFileSync }: Files = await import("node:" + "fs");

const settings = (part: Partial<Machine>): string => {
  seen.machine = { ...DEFAULT_MACHINE, ...part };
  return renderToStaticMarkup(<AxisSettings />);
};

describe("putting back the collet's sizes", () => {
  it("says it empties the field the bed reads too, and the housing's width where that goes with it", () => {
    const html = settings({ holderDiameter: 21, holderHeight: 25 });
    expect(html).toContain("Put back 16 (empties it for the bed too)");
    expect(html).toContain("Put back 20 (empties it for the bed too)");
    expect(settings({ holderHeight: 25, spindleDiameter: 70 })).toContain("Put back 20 (empties it for the bed too, and the housing width)");
  });

  it("is not said of the housing's sides", () => {
    expect(settings({ spindleLeft: 30 })).toContain("Put back 35 left</button>");
  });
});

describe("looking at the default jaw", () => {
  it("stores nothing", () => {
    seen.sent.length = 0;
    settings({});
    expect(seen.sent).toEqual([]);
  });
});

describe("the picture of A90", () => {
  const drawn = (svg: string) => {
    const at = (word: string) => Number(svg.match(new RegExp(`<text[^>]*x="(\\d+)" y="73"[^>]*>\\s*${word}`))?.[1]);
    const mark = (name: string) => svg.match(new RegExp(`<circle class="${name}" cx="(\\d+)" cy="(\\d+)"`))?.slice(1).map(Number);
    return { front: at("front"), back: at("back"), mark: mark("mark"), to: mark("mark to"), bar: mark("bar") };
  };

  it("has the front left and the back right of the bar at its height, and carries the back's mark to the top, in the app and in the docs", () => {
    const docs = new TextDecoder().decode(readFileSync(new URL("../../../docs/pictures/axis-a90.svg", import.meta.url)));
    for (const svg of [renderToStaticMarkup(<TurnPicture />), docs]) {
      // Seen from the tailstock, along -X, the machine's back (+Y) is on the right.
      expect(drawn(svg)).toEqual({ front: 6, back: 164, bar: [85, 70], mark: [113, 70], to: [85, 42] });
      // From the right of the bar round to its top, against the clock on the screen.
      expect(svg).toContain('d="M121 70a36 36 0 0 0-36-36"');
      expect(svg).toContain("seen from the tailstock");
    }
  });
});
