// What the notice says after a step's file is saved from its menu. Free of the window.

/**
 * The step's warnings as the list has them, then those the saved file has beyond them: a file of one step says each of its lines
 * after the step's name, and says some that the list does not, as that a step above which turns the bar is not in it.
 */
export function savedNotes(stepName: string, ofTheList: readonly string[], ofTheFile: readonly string[]): string[] {
  const named = `${stepName}: `;
  const own = ofTheFile.map((line) => (line.startsWith(named) ? line.slice(named.length) : line));
  return [...new Set([...ofTheList, ...own])];
}
