// "Clearances" in the two 3D views of a bar on the 4th axis: the switch (the flat drawing's too, `reachView`), the bit, the legend
// and the line, and the layer as it is hung on a view's scene. Beside them, the switches "Show chucks" (`chucksView`) and "Show first top" (`firstTopView`).

import { useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";
import { coreWords } from "../agent/axis";
import { core } from "../core/client";
import type { BarClearances, Project } from "../core/types";
import type { AxisView } from "../model/axisView";
import { barLayer, barSection, CLEAR_COLOURS, LEGEND_WORDS, type BarLayer, type Section } from "../model/barLayer";
import { clearancesAsk, clearancesKey, noteStepShown } from "../state/barClearances";
import { chucksView, useChucksShown } from "../state/chucksView";
import { firstTopView, useFirstTopShown } from "../state/firstTopView";
import { resolveTool } from "../state/model";
import { bitShown, pickBit } from "../state/reachBit";
import { reachView, useReachSwitchedOn } from "../state/reachView";
import { useApp } from "../state/store";
import { useBitKept } from "../state/useBarReach";
import { buildBarLayer, clearBarLayer, labelHeight, seeThrough } from "./barLayerScene";
import "./clearances.css";

/** A layer as a view's scene holds it. */
export interface Hung {
  /** The group of the scene `buildBarScene` keeps for it. */
  into: THREE.Group;
  el: HTMLElement;
  render: () => void;
  /** The stock where it is drawn opaque: seen through while something inside it is marked. */
  stock?: THREE.Object3D;
}

export interface Clearances {
  /** Whether the switch is offered: the view draws a bar on the axis. */
  offered: boolean;
  on: boolean;
  tool: string | null;
  tools: { id: string; name: string }[];
  choose: (id: string | null) => void;
  layer: BarLayer | null;
  /** Puts the layer on a scene as it is made; what is returned places its words at each draw, and takes it down. */
  hang: (hung: Hung) => { place: (camera: THREE.Camera) => void; remove: () => void };
}

/** `project`: the one the view draws. `axis`: its holding, null where the view draws no bar. `lie`: how the view draws it. */
export function useClearances(project: Project, axis: AxisView | null, lie: string): Clearances {
  const app = useApp();
  const { tools, activeStepId, arranging } = app;
  const on = useReachSwitchedOn();
  const offered = axis !== null && project.base.held === "axis";
  useBitKept();
  const open = arranging ? undefined : app.project.steps.find((step) => step.id === activeStepId);
  useEffect(() => {
    if (open) noteStepShown(app.project.id, open);
    // A step is noted when it is opened, not at each change of it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [app.project.id, open?.id]);
  const { toolId, at } = bitShown(project, tools);
  const tool = resolveTool(toolId, tools, project);
  const { ask, upShown } = clearancesAsk(project, tool, at, lie);
  const key = offered && on ? clearancesKey(project, ask) : null;
  const [answered, setAnswered] = useState<{ key: string; clear: BarClearances | null; error: string | null } | null>(null);
  useEffect(() => {
    if (key === null) return;
    let gone = false;
    core.call("clearancesOnBar", project, ask).then(
      (clear) => !gone && setAnswered({ key, clear, error: null }),
      (e: unknown) => !gone && setAnswered({ key, clear: null, error: coreWords(e instanceof Error ? e.message : String(e)) }),
    );
    return () => {
      gone = true;
    };
    // Only what the question reads is watched: it is in the key.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  // Never an answer to another question than the one there is now.
  const said = key !== null && answered?.key === key ? answered : null;
  const layer: BarLayer | null = said?.clear
    ? barLayer(said.clear, !!tool, upShown || project.base.bar === "round")
    : said?.error
      ? { never: [], rings: [], lines: null, deep: [], labels: [], legend: [], line: said.error }
      : null;

  const first = { depth: project.design ? project.design.height * project.design.scale : 0, thickness: project.base.thickness };
  const section: Section | null = axis ? barSection(project.base.bar === "round", axis, lie, first) : null;
  const drawn = JSON.stringify(layer && section && { layer, section });
  const now = useRef(drawn);
  now.current = drawn;
  const hung = useRef<(() => void) | null>(null);
  useEffect(() => hung.current?.(), [drawn]);

  const hang = useMemo(
    () =>
      ({ into, el, render, stock }: Hung) => {
        const through = stock && seeThrough(stock);
        const words = document.createElement("div");
        words.className = "dim-labels bar-clear-labels";
        el.appendChild(words);
        let tags: { tag: HTMLElement; at: THREE.Vector3 }[] = [];
        const fill = () => {
          clearBarLayer(into);
          words.replaceChildren();
          tags = [];
          const data = JSON.parse(now.current) as { layer: BarLayer; section: Section } | null;
          through?.(!!data?.layer.deep.length);
          if (!data) return;
          into.add(buildBarLayer(data.layer, data.section));
          tags = data.layer.labels.map(({ x, side, text, kind }) => {
            const tag = document.createElement("span");
            tag.className = `dim-label bar-clear-label ${kind}`;
            tag.textContent = text;
            words.appendChild(tag);
            return { tag, at: new THREE.Vector3(x, 0, side * labelHeight(data.section)) };
          });
        };
        fill();
        hung.current = () => {
          fill();
          render();
        };
        const seen = new THREE.Vector3();
        return {
          place(camera: THREE.Camera) {
            const { clientWidth: w, clientHeight: h } = el;
            for (const { tag, at } of tags) {
              seen.copy(at);
              into.localToWorld(seen).project(camera);
              const inFront = seen.z > -1 && seen.z < 1;
              tag.style.display = inFront ? "" : "none";
              if (!inFront) continue;
              // Kept within the view, so that a word by an end is not cut off.
              const half = tag.offsetWidth / 2 + 4;
              const x = Math.min(Math.max(((seen.x + 1) / 2) * w, half), Math.max(half, w - half));
              tag.style.transform = `translate(${x}px, ${((1 - seen.y) / 2) * h}px) translate(-50%, -50%)`;
            }
          },
          remove() {
            hung.current = null;
            clearBarLayer(into);
            words.remove();
          },
        };
      },
    [],
  );

  return {
    offered,
    on,
    tool: tool?.id ?? null,
    tools: project.tools.map(({ id, name }) => ({ id, name })),
    choose: (id) => pickBit(project.id, id),
    layer,
    hang,
  };
}

/** The bit the clearances are of. */
export function BitSelect({ shown }: { shown: Clearances }) {
  return (
    <select aria-label="Clearances of the bit" value={shown.tool ?? ""} onChange={(e) => shown.choose(e.target.value || null)}>
      <option value="">No bit</option>
      {shown.tools.map((tool) => (
        <option key={tool.id} value={tool.id}>
          {tool.name}
        </option>
      ))}
    </select>
  );
}

/** The colours of the clearances drawn. */
export function ClearancesLegend({ legend }: { legend: BarLayer["legend"] }) {
  return (
    <ul className="path-legend" aria-label="Colours of the clearances">
      {legend.map((kind) => (
        <li key={kind}>
          <span className={`swatch clear-${kind}`} style={{ "--never": CLEAR_COLOURS.never, "--light": CLEAR_COLOURS.neverLight, "--fit": CLEAR_COLOURS.fit } as React.CSSProperties} />
          {LEGEND_WORDS[kind]}
        </li>
      ))}
    </ul>
  );
}

/** The switches of the view while editing (Parts3D.tsx); the stock's view has them in its row and key. */
export function ClearancesBar({ shown, className = "" }: { shown: Clearances; className?: string }) {
  const chucks = useChucksShown();
  const firstTop = useFirstTopShown();
  if (!shown.offered) return null;
  const { on, layer } = shown;
  return (
    <div className={`clearances-bar ${className}`}>
      <label className="check">
        <input type="checkbox" checked={on} onChange={(e) => reachView.set(e.target.checked)} />
        Clearances
      </label>
      <label className="check">
        <input type="checkbox" checked={chucks} onChange={(e) => chucksView.set(e.target.checked)} />
        Show chucks
      </label>
      <label className="check">
        <input type="checkbox" checked={firstTop} onChange={(e) => firstTopView.set(e.target.checked)} />
        Show first top
      </label>
      {on && <BitSelect shown={shown} />}
      {on && layer && layer.legend.length > 0 && <ClearancesLegend legend={layer.legend} />}
      {on && layer?.line && (
        <p className="clearances-line" role="status">
          {layer.line}
        </p>
      )}
    </div>
  );
}
