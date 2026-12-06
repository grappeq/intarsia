// How a placed part is named to the user or to an agent: by its name, and where two or more parts of the project share a name (two
// copies of one file on a board), by where each lies, in the words the part's row in the layers uses for its place. Free of the window.

/** What a part's name and place come to here. */
export interface Named {
  id: number;
  name: string;
  /** Where it lies: from the left (X) and from the front (Y), mm. */
  at: [number, number];
}

const round1 = (n: number) => Math.round(n * 10) / 10;

/** Where a part lies, as the card says its place: "50 mm from the left, 30 mm from the front". */
export function placeWords(part: Pick<Named, "at">): string {
  return `${round1(part.at[0])} mm from the left, ${round1(part.at[1])} mm from the front`;
}

/** Whether another part of the project has this part's name. */
export function shareName(models: Pick<Named, "id" | "name">[], id: number): boolean {
  const name = models.find((m) => m.id === id)?.name;
  return name !== undefined && models.some((m) => m.id !== id && m.name === name);
}

/**
 * A part's name for a line: the name as `say` writes it (with quotes, shortened, or plain), and where the part is that has a name that
 * another part has too: `"bracket.step", the one 50 mm from the left, 30 mm from the front`. A part that is gone is `fallback`.
 */
export function partWords(models: Named[], id: number, fallback: string, say: (name: string) => string = (name) => name): string {
  const part = models.find((m) => m.id === id);
  if (!part) return fallback;
  return shareName(models, id) ? `${say(part.name)}, the one ${placeWords(part)}` : say(part.name);
}
