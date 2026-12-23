// What is to be done at the Controller before a file of a bar on the 4th axis is run, numbered in the core's order, under the file
// on the export: each line's short name, with a card that says the core's sentence.

import { Tip } from "./HelpTip";
import type { BEFORE_AXIS } from "./noteKinds";
import { fmt } from "../state/model";
import "./givenOut.css";

/** `title` with `strong` in bold, where it has those words. */
function Named({ title, strong }: { title: string; strong: string }) {
  const at = strong === "" ? -1 : title.indexOf(strong);
  if (at < 0) return <>{title}</>;
  return (
    <>
      {title.slice(0, at)}
      <b>{strong}</b>
      {title.slice(at + strong.length)}
    </>
  );
}

export function BeforeRun({ lines, sticksOut }: { lines: { kind: (typeof BEFORE_AXIS)[number]; sentence: string }[]; sticksOut?: number | null }) {
  return (
    <div className="before-run">
      <h4>Before the run, at the Controller</h4>
      <ol>
        {lines.map(({ kind, sentence }) => (
          <li key={kind.title}>
            <Tip className="before-run-line" label={`Before the run: ${kind.title}. ${sentence}`} mark={<Named title={kind.title} strong={kind.strong} />} entry={{ title: kind.title, text: sentence }} />
          </li>
        ))}
      </ol>
      {typeof sticksOut === "number" && <p className="muted">The bar sticks {fmt(sticksOut)} mm out of the jaws</p>}
    </div>
  );
}
