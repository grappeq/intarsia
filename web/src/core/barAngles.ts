// The angles a core gives beside a tool path, for a step that turns the bar in its cuts. Free of the window.

/** `turned` as `{ turned }`, two numbers for each piece of `path`; nothing where the core gives none: a step that does not turn the bar, and a core older than it. */
export function turnedOf(turned: Float32Array | undefined, path: Float32Array): { turned?: Float32Array } {
  return turned && turned.length > 0 && turned.length * 9 === path.length * 2 ? { turned } : {};
}

/** The same of step `step` of a core's timeline, whose path is `path`. */
export function turnedInList(timeline: { turned?: (step: number) => Float32Array }, step: number, path: Float32Array): { turned?: Float32Array } {
  return typeof timeline.turned === "function" ? turnedOf(timeline.turned(step), path) : {};
}
