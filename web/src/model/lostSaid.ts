// What the core says of a shape, or a level, that a step holds and its part has no longer. It names the part's "new STEP file",
// which is one way of losing it: a turn is another, and no file is new then. Free of the window.

/** The core's line, said so that it holds however the shape was lost. */
export const asLostNow = (line: string): string => line.replace("not in the part's new STEP file", "not on the part as it now is");
