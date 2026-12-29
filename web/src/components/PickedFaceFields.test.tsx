// The fields of a lathe profile on picked faces, rendered to text: no window is needed for that.
import { describe, expect, it, vi } from "vitest";

// The page's stores give no snapshot for a server: in a render to text they give the one they have.
vi.mock("react", async (original) => {
  const react = await original<typeof import("react")>();
  return { ...react, useSyncExternalStore: <T,>(hear: (on: () => void) => () => void, get: () => T) => react.useSyncExternalStore(hear, get, get) };
});
vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import { renderToStaticMarkup } from "react-dom/server";
import type { LatheStep } from "../core/types";
import { PickedFaceFields } from "./PickedFaceFields";

type Moves = NonNullable<LatheStep["faces"]>["moves"];
const panel = (moves: Moves) => {
  const task = { type: "lathe", model: "m", clearingToolIds: [], allowance: 0.2, ridge: 0.013, neck: 2, faces: { moves, picked: [] } } as unknown as Parameters<typeof PickedFaceFields>[0]["task"];
  return renderToStaticMarkup(<PickedFaceFields task={task} built={undefined} onChange={() => {}} />);
};

describe("the fields of a lathe profile on picked faces", () => {
  it.each<Moves>(["along", "round"])("have the ridge with the mill moving %s the bar", (moves) => {
    const html = panel(moves);
    expect(html).toContain("Ridge on curves");
    expect(html).toContain('value="0.013"');
  });

  it("wait for a click on the part, with no button to press first and no numbers of a file not made", () => {
    const html = panel("along");
    expect(html).toContain("Click faces on the part");
    expect(html).not.toContain("Pick faces");
    expect(html).not.toContain("Clear");
    expect(html).not.toContain("Bar turns");
  });
});
