// Writing a part's shapes anew through the core: for another side up,
// another body, another margin, or a part that has none, such as one of a
// project kept before parts had shapes: never by itself, always asked for. The core
// takes a while, and the user goes on meanwhile: what it finds is written
// into the project as it is when the answer comes, or dropped when it no
// longer fits. Free of the window, the reader, the store and the core, which
// it is given, so that it can be tested.

import type { FoundShape, PlacedModel, Project } from "../core/types";
import { normaliseDesign } from "../state/model";
import { movedFound, sameStanding, shapesOf, withFeatures } from "./features";

/** What writing a part's shapes works with. */
export interface Writing {
  /** The open project as it is now. */
  project(): Project;
  /** How far open areas run into the waste, mm: `featureMargin` of the user's tool list. */
  margin(): number;
  /** The core's shapes of a part placed as `model` says. */
  find(model: PlacedModel, margin: number): Promise<FoundShape[]>;
  /** Changes the open project as one step to undo, and answers with it as it then is. */
  change(update: (project: Project) => Project): Promise<Project>;
}

/** What came of writing a part's shapes. */
export type Written =
  /** Written: how many were found, and the ids of those that steps use and that were not found again, kept and marked lost. */
  | { how: "written"; model: PlacedModel; shapes: number; lost: number[] }
  /** The part was changed meanwhile in a way the shapes do not fit, or taken away, or another project was opened: nothing was written. */
  | { how: "dropped" }
  /** The shapes could not be worked out, or the change could not be made: nothing was changed. */
  | { how: "failed"; why: string };

const said = (error: unknown) => (error instanceof Error ? error.message : String(error));

/**
 * The project with a part changed and its shapes written, from shapes found for the part placed as `wanted`, which is `change` made to
 * the part as it was, `before`. The project is taken as it is now: when the part is gone, or is of another file or body or stands on
 * another side than `before`, the shapes are not its, and null is given. When it was only moved, turned or lifted meanwhile, `change`
 * is made to it as it is now, and the shapes are carried to where that puts it. Only that part's shapes are written. The same project
 * when nothing would change.
 */
export function withFound(project: Project, before: PlacedModel, wanted: PlacedModel, found: readonly FoundShape[], change: (model: PlacedModel) => PlacedModel = (model) => model): Project | null {
  const now = project.design?.models?.find((model) => model.id === before.id);
  if (!project.design || !now || !sameStanding(now, before)) return null;
  let next: PlacedModel;
  try {
    next = change(now);
  } catch {
    return null;
  }
  if (!sameStanding(next, wanted)) return null;
  // A part's shapes are in the stock's millimetres: a drawing that an older app scaled or mirrored has that worked into its own first.
  const drawing = normaliseDesign(project.design);
  const placed = { ...drawing, models: drawing.models!.map((model) => (model.id === now.id ? next : model)) };
  const design = withFeatures(placed, now.id, movedFound(found, wanted, next), project.steps);
  return JSON.stringify(design) === JSON.stringify(project.design) ? project : { ...project, design };
}

/**
 * Works out a part's shapes through the core and writes them, with `change` made to the part in the same step: stood on another side,
 * made to be another body, or nothing, to write them anew as they are. The shapes are found first, for the part as `change` makes it,
 * and written into the project as it is when they come (`withFound`).
 */
export async function rewriteShapes(to: Writing, modelId: number, change?: (model: PlacedModel) => PlacedModel): Promise<Written> {
  const project = to.project();
  const before = project.design?.models?.find((model) => model.id === modelId);
  if (!before) return { how: "failed", why: `There is no part ${modelId}.` };
  let wanted: PlacedModel;
  let found: FoundShape[];
  try {
    wanted = change ? change(before) : before;
    found = await to.find(wanted, to.margin());
  } catch (error) {
    return { how: "failed", why: said(error) };
  }
  // Said by the last working of the change, which is the one made.
  let fits = false;
  const after = await to.change((now) => {
    const next = now.id === project.id ? withFound(now, before, wanted, found, change) : null;
    fits = next !== null;
    return next ?? now;
  });
  const model = after.design?.models?.find((one) => one.id === modelId);
  if (!fits || !model || !after.design) return { how: "dropped" };
  const shapes = shapesOf(after.design, modelId);
  return { how: "written", model, shapes: shapes.filter((region) => !region.feature?.lost).length, lost: shapes.filter((region) => region.feature?.lost).map((region) => region.id) };
}

/** What was asked of a part's shapes, for what is said when it comes to nothing: another side, another body, or the shapes anew. */
export type Asked = "side" | "body" | "shapes";

/**
 * The notice for a writing of shapes that came to nothing, or null for one that was written: short, and saying that the part
 * stays as it was.
 */
export function writtenNotice(written: Written, name: string, asked: Asked): { kind: "info" | "error"; text: string } | null {
  if (written.how === "written") return null;
  const what = asked === "side" ? "side not changed" : asked === "body" ? "body not changed" : "shapes not written";
  return written.how === "failed" ? { kind: "error", text: `${name}: ${what}. ${written.why}` } : { kind: "info", text: `${name}: ${what}; the part changed meanwhile.` };
}
