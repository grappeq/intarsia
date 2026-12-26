// The ridge's picture, rendered to text: no window is needed for that.
import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { FinishDiagram } from "./FinishDiagram";

describe("the picture of the ridge between two passes", () => {
  it("is marked with the step's ridge and stepover", () => {
    const svg = renderToStaticMarkup(<FinishDiagram ridge={0.01} stepover={0.3458} />);
    expect(svg).toContain(">0.01</text>");
    expect(svg).toContain(">0.346</text>");
    expect(svg).toContain("ridges 0.01 mm high, passes 0.346 mm apart");
  });

  it("has no stepover to mark without one", () => {
    const svg = renderToStaticMarkup(<FinishDiagram ridge={0.02} stepover={undefined} />);
    expect(svg).toContain(">0.02</text>");
    expect(svg.match(/<text/g)).toHaveLength(1);
    expect(svg).not.toContain("apart");
  });
});
