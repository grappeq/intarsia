import { detailsActions, type PartLine } from "../model/partCard";
import { runGo } from "./runGo";
import { unreachedMark } from "../model/unreachedRows";
import { useUnreached } from "../model/useUnreached";
import { hasSlantTurn } from "../model/slant";
import { partAsk } from "../model/partRow";
import { useApp, useDispatch } from "../state/store";
import { Tip } from "./HelpTip";

/** What no side reaches of a part, after its line: "▲ No side reaches: 145 mm²". Nothing for a list with no turn, and while it is not known. */
function Unreached({ model }: { model: number }) {
  const { project, timeline } = useApp();
  const placed = project.design?.models?.find((one) => one.id === model);
  const mark = unreachedMark(useUnreached(project, placed, timeline), hasSlantTurn(project));
  return mark ? <span className="mark warn unreached-short">{mark} </span> : null;
}

/**
 * One short line for each part: its name, a fault where there is one (▲), else what is still to cut, else that nothing differs, or
 * that there is no verdict yet with the button that works the stock out; a link that goes to the stock or the drawing as the card's own
 * does, and "Details", which shows the drawing with the part's row in the layers open. `prefix` begins a verdict, where it is of another point than the one shown.
 */
export function PartLines({ lines, workOut, busy = false, prefix = "" }: { lines: PartLine[]; workOut?: () => void; busy?: boolean; prefix?: string }) {
  const { arranging, activeStepId, project } = useApp();
  const dispatch = useDispatch();
  if (lines.length === 0) return null;
  // The layers take the ask once they are drawn, over the drawing: they unfold, and open the part's row and bring it into view.
  const details = (model: number) => {
    detailsActions().forEach(dispatch);
    partAsk.ask(model);
  };
  return (
    <ul className="part-lines" aria-label="The parts, as the stock leaves them">
      {lines.map((line) => {
        if (line.model < 0) {
          return (
            <li key="more" className="muted">
              {line.text}
            </li>
          );
        }
        const said = line.action === undefined ? prefix : "";
        const text = (line.tone === "check" ? "▲ " : "") + said + line.text;
        const className = line.tone === "check" ? "mark warn" : line.tone === "quiet" ? "muted" : "";
        const to = line.go;
        return (
          <li key={line.model}>
            <strong>{line.name}</strong>{" "}
            {to ? (
              <button type="button" className={`link ${className}`.trim()} onClick={() => runGo(to, { arranging, activeStepId }, dispatch, project.id)}>
                {text}
              </button>
            ) : (
              <span className={className}>{text}</span>
            )}
            {line.title && <Tip entry={{ title: line.text, text: line.title }} label={`About: ${line.text}`} />}{" "}
            <Unreached model={line.model} />
            {line.unsaid && (
              <span className={line.unsaid.tone === "check" ? "mark warn" : "muted"}>
                {line.unsaid.tone === "check" ? "▲ " : ""}
                {line.unsaid.text}
                {line.unsaid.title && <Tip entry={{ title: line.unsaid.text, text: line.unsaid.title }} label={`About: ${line.unsaid.text}`} />}{" "}
              </span>
            )}
            {line.action !== undefined && workOut && (
              <button type="button" className="link" disabled={busy} onClick={workOut}>
                {busy ? "Working…" : line.action}
              </button>
            )}{" "}
            <button type="button" className="link" onClick={() => details(line.model)}>
              Details
            </button>
          </li>
        );
      })}
    </ul>
  );
}
