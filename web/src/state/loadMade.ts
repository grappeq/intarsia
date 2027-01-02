// Adding a cuboid or a cylinder as a task with its bar, as bringing a file in is (loadPart.ts), for the page's own control and for
// an agent alike. Free of the window.

import { madeAs, type At } from "../model/addMade";
import type { Brought, Bringing } from "../model/bring";
import type { MadeShape } from "../model/madeShape";
import { loadPart } from "./loadPart";
import { tasks, type Actor, type Tasks } from "./tasks";

/** `addMade`, shown as a task that can be called off. */
export async function loadMade(shape: MadeShape, to: Bringing, by: Actor = "user", at?: At, list: Tasks = tasks): Promise<Brought> {
  const { file, as } = madeAs(shape, to.project(), at);
  return loadPart(file, to, by, list, as);
}
