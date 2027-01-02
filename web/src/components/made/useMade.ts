import { host as pageHost } from "../../agent/host";
import type { Design } from "../../core/types";
import { ghostOf } from "../../model/madeGhost";
import { bringingTo } from "../../model/live";
import { madeFault, type MadeKind, type MadeSize } from "../../model/madeShape";
import { addShape } from "../../state/addShape";
import { useEditMode } from "../../state/editMode";
import { loadMade } from "../../state/loadMade";
import { madeNow, typeMade, useMadeState } from "../../state/madeMode";
import { useApp, useDispatch } from "../../state/store";

export function useMade(design: Design, kind: MadeKind) {
  const { project } = useApp();
  const dispatch = useDispatch();
  const { typed, adding } = useMadeState();
  const on = useEditMode() === kind;
  const shape = madeNow(kind, project, typed);
  const fault = madeFault(shape);
  const add = () => {
    const app = pageHost();
    if (!app) return;
    void addShape(shape, {
      now: () => {
        const state = app.state();
        return { project: state.project, selected: `${state.selection}|${state.selectedParts}` };
      },
      load: (made) => loadMade(made, bringingTo(app)),
      select: (part) => dispatch({ type: "setSelection", ids: [], parts: [part] }),
      say: (notice) => dispatch({ type: "notice", notice }),
    });
  };
  return {
    kind,
    on,
    shape,
    fault,
    adding,
    thickness: project.base.thickness,
    // Nothing is shown of what is on its way in: it would jump to the next place as the part lands.
    ghost: on && !adding ? ghostOf(shape, { design, base: project.base }) : null,
    type: (name: MadeSize, value: number) => typeMade(project.id, kind, name, value),
    add,
  };
}

export type Made = ReturnType<typeof useMade>;
