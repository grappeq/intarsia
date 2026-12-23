// An edge's own flat page, in place of the drawing while shapes are picked for a side that has an edge up: the material as it stands seen
// from above, zoomed to fill the width, with the part's shapes of that edge, picked for a step as the underside's are. Nothing is drawn
// or edited on it yet: one short line under it says so.

import { useMemo } from "react";
import type { Design, DesignRegion, Face } from "../core/types";
import { pageFrame, pageName, pageOf, pagePath, pageSize } from "../model/edgeView";
import { regionOwners, stepColor, stockColor } from "../state/model";
import { layerOf, layersOf } from "../state/layers";
import { faceOfShape } from "../model/shapeFaces";
import { shapeHidden } from "../model/tiedLook";
import { pointedWhole, pointingAt, stepPicked } from "../model/levels";
import { useApp, useDispatch } from "../state/store";
import { inkOn } from "../util/colour";
import "./edgePage.css";

/** The ink of the shapes' lines on the stock, as the drawing has it. */
const INK_DARK = "#3a2c18";
const INK_LIGHT = "#f3e7d0";

/** The part's shapes of `face` the page shows: those of that edge, on a layer that is not hidden, a plain edge only while a step that cuts them is open. */
export function shapesOnPage(design: Design, face: Face, open: { type: string } | undefined): DesignRegion[] {
  const hidden = new Set(layersOf(design).filter((layer) => layer.hidden).map((layer) => layer.id));
  return design.regions.filter((region) => region.feature && faceOfShape(region.feature) === face && !hidden.has(layerOf(region)) && !shapeHidden(region.feature, open, false, face));
}

export function EdgePage({ design, face }: { design: Design; face: Face }) {
  const { project, selection, activeStepId, hovered, lists } = useApp();
  const dispatch = useDispatch();
  const stock = stockColor(project, lists);
  const bar = project.base.held === "axis" ? (project.base.bar ?? "rectangular") : undefined;
  const page = pageOf(face, [design.width * design.scale, design.height * design.scale, project.base.thickness]);
  const frame = pageFrame(page);
  const active = project.steps.find((step) => step.id === activeStepId);
  const shapes = useMemo(() => shapesOnPage(design, face, active ? { type: active.task.type } : undefined), [design, face, active?.task.type]); // eslint-disable-line react-hooks/exhaustive-deps
  const owners = useMemo(() => regionOwners(project.steps), [project.steps]);
  const picked = active ? stepPicked(active).ids : selection;
  const ink = inkOn(stock, INK_DARK, INK_LIGHT);
  return (
    <div className="edge-page">
      <svg
        className="canvas edge-page-svg"
        viewBox={`${frame.x} ${frame.y} ${frame.w} ${frame.h}`}
        role="group"
        aria-label={`${pageName(face, bar !== undefined).replace(/^t/, "T")}, from above as the material stands. Click a shape to select it.`}
        style={{ "--shape-edge": ink } as React.CSSProperties}
      >
        <rect className="page" x={0} y={0} width={page.width} height={page.depth} style={{ fill: stock }} />
        {shapes.map((region) => {
          const owner = owners.get(region.id);
          const on = picked.includes(region.id);
          const marked = pointedWhole(hovered, region.id);
          const label = `Shape ${region.id} of the ${face} ${bar === undefined ? "edge" : "face"}`;
          const click = (add: boolean) => dispatch({ type: "clickRegion", id: region.id, add });
          return (
            <path
              key={region.id}
              data-region={region.id}
              d={pagePath([region.outer, ...region.holes], page.depth)}
              fillRule="evenodd"
              className={`region${on ? (active ? " active used" : " selected") : ""}${owner ? " owned" : ""}${marked ? " hovered" : ""}${region.feature?.lost ? " lost" : ""}`}
              style={owner && !on ? { fill: stepColor(owner, project.steps) } : undefined}
              tabIndex={0}
              role="button"
              aria-label={label}
              aria-pressed={on}
              {...(active ? pointingAt((t) => dispatch({ type: "hoverTarget", target: t }), { shape: region.id }) : {})}
              onClick={(e) => click(e.shiftKey)}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  click(e.shiftKey);
                }
              }}
            >
              <title>{label}</title>
            </path>
          );
        })}
      </svg>
      <p className="edge-page-size muted">
        {pageSize(page, bar)}
      </p>
    </div>
  );
}
