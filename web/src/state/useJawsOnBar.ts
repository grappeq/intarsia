// What the core says of the chucks' jaws on a project's bar (`jawsOnBar`), for the face that holds it and for each face the jaw has.

import { useEffect, useState } from "react";
import { core } from "../core/client";
import type { HeldOn, JawsOnBar, Project } from "../core/types";
import { hasJaws } from "./axisJaws";
import { heldAsked, heldKey } from "./heldCache";

export interface JawsAsked {
  now: JawsOnBar;
  byFace: Partial<Record<HeldOn, JawsOnBar>>;
}

/** The bar as if it were held on `on`. */
export const onFace = (project: Project, on: HeldOn): Project => {
  const { heldOn: _was, ...base } = project.base;
  return { ...project, base: on === "tip" ? base : { ...base, heldOn: on } };
};

/** `faces`: ask for each face of the jaw too. */
async function ask(project: Project, faces: boolean): Promise<JawsAsked | null> {
  const asked = heldAsked(project);
  const now = await core.call("jawsOnBar", asked);
  if (!now) return null;
  const byFace: JawsAsked["byFace"] = {};
  if (faces)
    await Promise.all(
      now.faces.map(async (on) => {
        const answer = await core.call("jawsOnBar", onFace(asked, on));
        if (answer) byFace[on] = answer;
      }),
    );
  return { now, byFace };
}

/**
 * Null on the bed, with chucks said to have no jaws and before the first answer; while a change is being asked the answer before it stays. The
 * answer says which face it is of (`now.heldOn`).
 */
export function useJawsOnBar(project: Project, faces = false): JawsAsked | null {
  const stands = project.base.held === "axis" && hasJaws(project.machine.axis);
  const key = stands ? `${project.id} ${heldKey(project)}` : null;
  const [said, setSaid] = useState<{ id: string; answer: JawsAsked | null } | null>(null);
  useEffect(() => {
    if (key === null) return;
    let gone = false;
    ask(project, faces).then(
      (answer) => !gone && setSaid({ id: project.id, answer }),
      () => !gone && setSaid({ id: project.id, answer: null }),
    );
    return () => {
      gone = true;
    };
    // Only what `jawsOnBar` reads is watched: it is in the key.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, faces]);
  return stands && said?.id === project.id ? said.answer : null;
}
