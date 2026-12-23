// What the core said of how the material is held, kept once for everyone who asks for the same, as `sidesCache` keeps the sides. Free
// of the window and of the core: the call itself is handed in.

import type { MaterialHeld, Project } from "../core/types";

/** How many answers are kept. */
const KEPT = 8;

/** The part of a project `materialHeld` reads: without the shapes, the parts, the steps and the tools. */
export function heldAsked(project: Project): Project {
  const design = project.design && { ...project.design, regions: [], layers: undefined, models: undefined };
  return { ...project, design, steps: [], tools: [] };
}

/** A text that changes when what `materialHeld` says does. */
export function heldKey(project: Project): string {
  const d = project.design;
  return JSON.stringify([project.base, d ? [d.width, d.height, d.scale] : null, project.machine.axis ?? null]);
}

export class HeldCache {
  private answers = new Map<string, MaterialHeld | undefined>();
  private latest = new Map<string, { seq: number; held: MaterialHeld | undefined }>();
  private asked = new Set<string>();
  private seq = 0;
  private listeners = new Set<() => void>();

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  /** The answer for `key` of project `scope`, else while it is out the last one of the same project, else undefined. */
  peek(scope: string, key: string): MaterialHeld | undefined {
    const id = `${scope}\u0000${key}`;
    return this.answers.has(id) ? this.answers.get(id) : this.latest.get(scope)?.held;
  }

  /** Ask once for `key` of project `scope`. A failed call is kept as no answer. */
  ask(scope: string, key: string, call: () => Promise<MaterialHeld>): void {
    const id = `${scope}\u0000${key}`;
    if (this.asked.has(id)) return;
    this.asked.add(id);
    const seq = ++this.seq;
    const put = (held: MaterialHeld | undefined) => {
      this.answers.set(id, held);
      if (seq > (this.latest.get(scope)?.seq ?? 0)) this.latest.set(scope, { seq, held });
      while (this.answers.size > KEPT) {
        const oldest = this.answers.keys().next().value as string;
        this.answers.delete(oldest);
        this.asked.delete(oldest);
      }
      this.listeners.forEach((l) => l());
    };
    let out: Promise<MaterialHeld>;
    try {
      out = call();
    } catch {
      put(undefined);
      return;
    }
    out.then(put, () => put(undefined));
  }
}

/** The one cache the page shares. */
export const heldCache = new HeldCache();
