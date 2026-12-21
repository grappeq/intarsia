import { describe, expect, it } from "vitest";
import { afterArrow, FIRST_LIE, lieAfter } from "../model/lie";
import { SWING_MS } from "../model/turnPicture";
import { planSwing, queued, type Swing, type Tail } from "./turnSwing";

describe("arrows clicked while the picture swings", () => {
  const has = { about: "y", angle: 180 } as const;
  const now = lieAfter(FIRST_LIE, has);

  it("keeps every click, each turning the lie the ones before it come to", () => {
    let tail: Tail = null;
    let queue: Swing[] = [];
    for (const arrow of ["tipAway", "spinLeft", "rollLeft"] as const) {
      const planned = planSwing(tail, FIRST_LIE, now, has, arrow);
      tail = planned.tail;
      queue = queued(queue, planned.swing);
    }
    expect(queue.map((s) => s.arrow)).toEqual(["tipAway", "spinLeft", "rollLeft"]);
    // Each starts from where the one before ended, and writes a turn that makes the lie after it.
    expect(queue[0].from).toEqual(now);
    expect(queue[1].from).toEqual(afterArrow(now, "tipAway"));
    expect(queue[2].from).toEqual(afterArrow(afterArrow(now, "tipAway"), "spinLeft"));
    for (const s of queue) expect(lieAfter(FIRST_LIE, s.fields)).toEqual(afterArrow(s.from, s.arrow));
    // The turn undone by Undo after each is the one written before it.
    expect(queue[0].was).toEqual(has);
    expect(queue[1].was).toEqual(queue[0].fields);
    expect(tail!.lie).toEqual(lieAfter(FIRST_LIE, queue[2].fields));
  });

  it("takes a quarter of a second", () => {
    expect(SWING_MS).toBeGreaterThanOrEqual(200);
    expect(SWING_MS).toBeLessThanOrEqual(300);
  });
});
