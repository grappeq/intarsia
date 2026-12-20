// What a click on a line that leads to shapes does: the actions of `goActions`, and the side the shapes are of is the one shapes are
// picked for, so that the shapes of the underside can be marked. Any other shapes go back to the first side.

import { goActions, type Go } from "../model/partCard";
import { pickSide } from "../state/pickSide";
import type { Action } from "../state/store";

export function runGo(go: Go, now: { arranging: boolean; activeStepId: string | null }, dispatch: (action: Action) => void, project: string): void {
  if (go.to === "shapes") pickSide.set(project, go.side !== undefined && go.side > 1 ? go.side : null);
  goActions(go, now).forEach(dispatch);
}
