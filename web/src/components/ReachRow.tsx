// "Show the reach of": the bit whose depth is drawn in the bar's side picture, the layer itself, and the one line under it.

import { coreWords } from "../agent/axis";
import { inTwoChucks } from "../state/barBetween";
import { resolveTool } from "../state/model";
import { bitShown, countedFor, pickBit, reachAsk } from "../state/reachBit";
import { reachLayer, reachLine, sentences, type Frame } from "../state/reachLayer";
import { useApp } from "../state/store";
import { useBarReach, useBitKept } from "../state/useBarReach";
import { Tip } from "./HelpTip";
import "./reach.css";

export function useReachShown() {
  const { project, tools } = useApp();
  useBitKept();
  const { toolId, at } = bitShown(project, tools);
  const tool = resolveTool(toolId, tools, project);
  const answered = useBarReach(project, tool ? reachAsk(project, tool, at) : null);
  const reach = answered?.reach ?? null;
  const said = answered?.error != null ? { line: coreWords(answered.error), detail: null, refused: true } : reach && reachLine(reach, inTwoChucks(project));
  return {
    toolId,
    reach,
    said,
    counted: countedFor(project, at),
    choose: (id: string | null) => pickBit(project.id, id),
  };
}

export type ReachShown = ReturnType<typeof useReachShown>;

/** The layer inside the picture's own drawing, over the bar and the jaws. */
export function ReachLayer({ shown, frame }: { shown: ReachShown; frame: Frame }) {
  if (!shown.reach) return null;
  const { rects, lines, labels } = reachLayer(shown.reach, frame);
  return (
    <g className="reach-layer">
      {rects.map(({ kind, ...box }, i) => (
        <rect key={i} {...box} className={kind} />
      ))}
      {lines.map((l, i) => (
        <line key={i} x1={l.x0} x2={l.x1} y1={l.y} y2={l.y} />
      ))}
      {labels.map((l, i) => (
        <text key={i} x={l.x} y={l.y} textAnchor="middle" style={{ fontSize: frame.font, strokeWidth: frame.font * 0.25 }}>
          {l.text}
        </text>
      ))}
    </g>
  );
}

export function ReachRow({ shown }: { shown: ReachShown }) {
  const { project } = useApp();
  const { said } = shown;
  return (
    <>
      <label className="field reach-pick">
        <span className="field-label">Show the reach of</span>
        <select value={shown.toolId ?? ""} onChange={(e) => shown.choose(e.target.value || null)}>
          <option value="">None</option>
          {project.tools.map((tool) => (
            <option key={tool.id} value={tool.id}>
              {tool.name}
            </option>
          ))}
        </select>
      </label>
      {said && (
        <div className={said.refused ? "hint warn bar-line reach-line" : "hint reach-line"} role="status">
          {[...(said.refused ? [] : [shown.counted]), ...sentences(said.line)].map((fact, i, all) => (
            <p key={fact}>
              {fact} {i === all.length - 1 && said.detail && <Tip entry={{ title: "Reach of this bit", text: said.detail }} />}
            </p>
          ))}
        </div>
      )}
    </>
  );
}
