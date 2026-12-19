import { stepAfterWords } from "../model/between";
import { useApp } from "../state/store";

/** Under a step's Depth: that it stops short of the cut from another side, and the depth that would meet it. Nothing otherwise. */
export function ShortOfNote({ stepId }: { stepId: string }) {
  const { timeline, project } = useApp();
  const { short } = stepAfterWords(timeline, project, stepId);
  return short === null ? null : <p className="after-note warn">{`▲ ${short}`}</p>;
}

/** Under a step's Tabs: how many are cut into by a later side, and what is left. A ▲ only where nothing is left of a tab. */
export function TabsHeldNote({ stepId }: { stepId: string }) {
  const { timeline, project } = useApp();
  const { tabs } = stepAfterWords(timeline, project, stepId);
  return tabs === null ? null : <p className={`after-note${tabs.warn ? " warn" : ""}`}>{`${tabs.warn ? "▲ " : ""}${tabs.text}`}</p>;
}
