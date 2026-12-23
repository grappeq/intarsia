// The views of the bar's front and back faces at the point of the list shown (model/walls.ts), from the worker that holds the timeline
// last made. Asked a moment after the point stands still, since a look at an angle takes the core a quarter of a second, and never
// given for another project, point or lie than they were asked for.

import { useEffect, useMemo, useState } from "react";
import { core } from "../core/client";
import type { Project, TimelineStep } from "../core/types";
import { lieKey, type Rot } from "../model/lie";
import { askLook } from "../model/lookViews";
import { wallAsks, wallsNow, wallsSeen, type Lying, type WallSide, type WallView } from "../model/walls";

export interface Walls {
  lying: Lying;
  views: Partial<Record<WallSide, WallView>>;
  /** What the views are, for the line under the stock view; empty where they are the bar as it stands. */
  note: string;
}

type Answer = { project: Project; at: number; key: string; walls: Walls };

export function useWalls(project: Project, steps: readonly TimelineStep[], at: number, lie: Rot | null, size: readonly [number, number, number] | null): Walls | undefined {
  const [answer, setAnswer] = useState<Answer | null>(null);
  const asks = useMemo(() => wallAsks(steps, at, project, lie), [steps, at, project, lie]);
  const key = size && lie && asks.length > 0 ? `${lieKey(lie)};${size.join(",")};${asks.map((a) => `${a.side}:${a.look}`).join(",")}` : "";
  useEffect(() => {
    if (!key || !lie || !size) return;
    let current = true;
    const timer = setTimeout(async () => {
      const answers: (WallView | null)[] = [];
      for (const ask of asks) {
        if (!current) return;
        answers.push(await askLook((name, ...args) => core.call(name, ...args) as never, project, at, ask.look));
      }
      if (current) setAnswer({ project, at, key, walls: { lying: { lie, size }, ...wallsSeen(asks, answers) } });
    }, 150);
    return () => {
      current = false;
      clearTimeout(timer);
    };
    // `key` holds what of `lie`, `size` and `asks` the question is made of.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [project, at, key]);
  return wallsNow(answer, project, at, key);
}
