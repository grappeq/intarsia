// What the page shows and picks shapes for now (`pickView`), for where no hook can be called: the reducer's. From the open step, the
// sides the core last said and the switch.

import type { Project } from "../core/types";
import { pickView, type PickView } from "../model/pickingFace";
import { sidesOf } from "../model/undersideWaits";
import { pickSide } from "./pickSide";

export const pickViewNow = (project: Project, activeStepId: string | null): PickView => pickView(sidesOf(project), project.steps, activeStepId, pickSide.get(project.id), false);
