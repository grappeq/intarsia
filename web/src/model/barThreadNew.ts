// The step the "Thread on the bar" button adds where a drawn thread was picked in 3D with no step open: that thread. Else as any
// other button adds it. Free of the window.

import type { PlacedModel, Project, Setup, Step, Tool } from "../core/types";
import { threadPicked } from "./barPicking";
import { choiceFor, pickedGrooves, type GrooveAnswer, type GrooveChoice } from "./grooves";
import { addedByButton } from "./turningPanel";
import { newTurningStep } from "./turningNew";

/** `used`: whether the choice made in 3D went into the step, and is to be let go. */
export async function addedBarThread(
  project: Project,
  setup: Setup,
  selection: readonly number[],
  tools: readonly Tool[],
  choice: GrooveChoice | null,
  listOf: (model: PlacedModel) => Promise<GrooveAnswer>,
): Promise<{ step: Step; used?: boolean } | { refused: string }> {
  const chosen = choiceFor(choice, project);
  const model = chosen && project.design?.models?.find((m) => m.id === chosen.model);
  const answer = model ? await listOf(model) : null;
  if (chosen && answer && "list" in answer) {
    // The thread picked last, of those that are picked whole.
    const last = pickedGrooves(answer.list, chosen.picked).reverse();
    const thread = last.map((groove) => answer.list.threads.find((one) => one.grooves.includes(groove) && threadPicked(answer.list, chosen.picked, one))).find(Boolean);
    if (thread) {
      // As the button makes it of the part alone, so that its cutter is chosen the same way.
      const made = addedByButton("bar_thread", { ...project, design: { ...project.design!, models: [model!] } }, setup, [], tools);
      if ("refused" in made) return made;
      // Its place in the list is by all of the project.
      const placed = newTurningStep("bar_thread", project, setup, chosen.model);
      if ("refused" in placed) return placed;
      if (made.step.task.type !== "bar_thread" || placed.step.task.type !== "bar_thread") return made;
      return { step: { ...placed.step, task: { ...made.step.task, model: chosen.model, drawn: thread.at } }, used: true };
    }
  }
  return addedByButton("bar_thread", project, setup, selection, tools);
}
