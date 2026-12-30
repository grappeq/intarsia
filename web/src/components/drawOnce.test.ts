import { describe, expect, it } from "vitest";
import { drawOnce } from "./drawOnce";

function made() {
  const frames = new Map<number, () => void>();
  let [drawn, ids] = [0, 0];
  const draws = drawOnce(() => drawn++, (then) => (frames.set(ids, then), ids++), (id) => frames.delete(id));
  const frame = () => {
    const due = [...frames.values()];
    frames.clear();
    due.forEach((then) => then());
  };
  return { draws, frame, drawn: () => drawn };
}

describe("the draws of a 3D view", () => {
  it("are one a frame however many ask", () => {
    const { draws, frame, drawn } = made();
    for (let i = 0; i < 3; i++) draws.ask();
    expect(drawn()).toBe(0);
    frame();
    frame();
    expect(drawn()).toBe(1);
    draws.ask();
    frame();
    expect(drawn()).toBe(2);
  });

  it("are made at once where that is asked, in the place of the one due", () => {
    const { draws, frame, drawn } = made();
    draws.ask();
    draws.now();
    expect(drawn()).toBe(1);
    frame();
    expect(drawn()).toBe(1);
  });

  it("end with the view", () => {
    const { draws, frame, drawn } = made();
    draws.ask();
    draws.stop();
    frame();
    expect(drawn()).toBe(0);
  });
});
