// The switch over the flat drawing of a side after a turn: the drawing as drawn, or where everything lies on the machine seen from
// above. Looks as the "Picking for" switch beside it does.

import { shownAs, useShownAs, type ShownAs as Choice } from "../state/shownAs";

const CHOICES: [Choice, string][] = [
  ["drawn", "As drawn"],
  ["lies", "As it lies"],
];

export function ShownAs() {
  const on = useShownAs();
  return (
    <div className="picking-for" role="group" aria-label="Shown">
      <span className="picking-for-label">Shown</span>
      <span className="seg picking-for-segments">
        {CHOICES.map(([choice, words]) => (
          <button key={choice} type="button" aria-pressed={choice === on} onClick={() => shownAs.set(choice)}>
            {words}
          </button>
        ))}
      </span>
    </div>
  );
}
