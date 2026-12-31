// What the panel and the card of a thread on the bar ask of the core: the pegs of a part, and what a step comes to.

import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import type { BarThreadFacts, PegList, PlacedModel, Project } from "../core/types";
import { factsKey } from "./barThread";
import { createAsker, type Told } from "./factsAsker";
import { grooveKey, type PartAnswer } from "./grooves";
import { barThreadFacts, pegLists } from "./live";

/** The pegs of a part, null while they are not known. */
export function usePegs(project: Project, model: PlacedModel | undefined): PartAnswer<PegList> | undefined {
  const looks = useSyncExternalStore(pegLists.hear, pegLists.looks);
  const key = model && project.base.held === "axis" ? grooveKey(project, model) : "";
  useEffect(() => {
    if (model && key) void pegLists.ask(project, model);
    // `key` stands for the project and the model; `looks` for what was forgotten.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, looks]);
  return model ? pegLists.get(project, model) : undefined;
}

type Asked = { project: Project; model: PlacedModel; stepId: string };

export interface StepFacts {
  /** The last answer about this step and its drawn thread, or null with none yet. */
  told: Told<Asked, BarThreadFacts> | null;
  /** The answer is not to the question there is now: it is being worked out. */
  working: boolean;
}

export function useBarFacts(project: Project, model: PlacedModel | undefined, stepId: string, drawn: unknown): StepFacts {
  const [told, setTold] = useState<Told<Asked, BarThreadFacts> | null>(null);
  const asker = useRef<ReturnType<typeof createAsker<Asked, BarThreadFacts>> | null>(null);
  const key = model ? factsKey(project, stepId) : "";
  const subject = JSON.stringify([stepId, model?.id, drawn]);
  useEffect(() => {
    asker.current ??= createAsker<Asked, BarThreadFacts>((ask) => barThreadFacts(ask.project, ask.model, ask.stepId), setTold);
    if (model) asker.current.want({ key, subject, ask: { project, model, stepId } });
    // `key` stands for the project, the model and the step.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, subject]);
  useEffect(() => () => asker.current?.stop(), []);
  const mine = told && told.question.subject === subject ? told : null;
  return { told: mine, working: !!model && mine?.question.key !== key };
}
