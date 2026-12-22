// What the page shows and picks shapes for now (`pickView`), for where no hook can be called: the reducer's. From the open step, the
// sides of the list as it is now (`sidesNow`) and the switch.

import type { Project } from "../core/types";
import { pickView, type PickView } from "../model/pickingFace";
import { sidesNow } from "../model/sidesNow";
import { sidesOf } from "../model/undersideWaits";
import { pickSide } from "./pickSide";

export const pickViewNow = (project: Project, activeStepId: string | null): PickView => pickView(sidesNow(sidesOf(project), project.steps), project.steps, activeStepId, pickSide.get(project.id), false);
