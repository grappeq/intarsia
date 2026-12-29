// The page of an edge, or of the bar at a slant, in place of the drawing while shapes are picked for such a side: the material as it
// stands seen from above, zoomed to fill the width, with the part's shapes seen from there, and the levels of an outline, picked for a
// step as in the drawing. Nothing is drawn or edited on it yet.

import { Fragment, useMemo, useSyncExternalStore } from "react";
import type { Design, DesignRegion, Face } from "../core/types";
import { pageFrame, pageName, pageOf, pagePath, pageSize, slantSize } from "../model/edgeView";
import { angleNews, angleWhy } from "../model/angleShapes";
import { regionOwners, stepColor, stockColor } from "../state/model";
import { layerOf, layersOf } from "../state/layers";
import { ofShown, slantShown, type ShownFace } from "../model/shapeFaces";
import { drawnArea, shapeHidden } from "../model/tiedLook";
import { isLevelPicked, levelLabel, levelsOf, pointedLevel, pointedWhole, pointingAt, stepPicked, type Picked } from "../model/levels";
import { drawOrder, ringArea } from "../model/drawOrder";
import { alongOf, stretchPoints } from "../model/stretch";
import { useApp, useDispatch } from "../state/store";
import { inkOn } from "../util/colour";
import { SlantMarks } from "./SlantMarks";
import "./edgePage.css";

/** The ink of the shapes' lines on the stock, as the drawing has it. */
const INK_DARK = "#3a2c18";
const INK_LIGHT = "#f3e7d0";

/** The part's shapes of `face` the page shows: those of that edge, on a layer that is not hidden, a plain edge only while a step that cuts them is open. */
export function shapesOnPage(design: Design, face: ShownFace, open: { type: string } | undefined): DesignRegion[] {
  const hidden = new Set(layersOf(design).filter((layer) => layer.hidden).map((layer) => layer.id));
  return design.regions.filter((region) => region.feature && ofShown(region.feature, face) && !hidden.has(layerOf(region)) && !shapeHidden(region.feature, open, false, face));
}

/** The outline of the part whose shape `id` is among the shapes this page shows: two clicks on a shape take that whole, never the outline of another face. */
export function wholeOnPage(shapes: readonly DesignRegion[], id: number): number | null {
  const model = shapes.find((region) => region.id === id)?.feature?.model;
  if (model === undefined) return null;
  return shapes.find((region) => region.feature?.model === model && region.feature.kind === "outline" && !region.feature.lost)?.id ?? null;
}

/** A shape's path on the page: a bevel or a rounding along part of a rim, and an open line, are lines that nothing fills, as in the drawing. */
export function shapeOnPage(region: DesignRegion, depth: number): { d: string; line: boolean } {
  const along = alongOf(region.feature);
  if (along) return { d: pagePath([stretchPoints(region.outer, along)], depth).replace(/Z$/, ""), line: true };
  if (region.open) return { d: pagePath([region.outer], depth).replace(/Z$/, ""), line: true };
  return { d: pagePath([region.outer, ...region.holes], depth), line: false };
}

/** The page's shapes in the order they are drawn: the largest first, so that a shape inside another is on top and takes the click. */
export function orderedOnPage(shapes: readonly DesignRegion[]) {
  const outlines = new Map(shapes.filter((r) => r.feature?.kind === "outline" && !r.feature.lost).map((r) => [r.feature!.model, ringArea(r.outer)]));
  return drawOrder(shapes.map((region) => ({ region, depth: 0, area: drawnArea(ringArea(region.outer), region.feature, outlines), part: region.feature?.model, feature: region.feature })));
}

/** The page of an edge, or with `slant` that of the bar turned so: its size the core's, none until it has said it. */
export function EdgePage({ design, face, slant }: { design: Design; face: Face; slant?: { angle: number; size: [number, number, number] | null } }) {
  const { project, selection, selectedLevels, activeStepId, hovered, lists } = useApp();
  const dispatch = useDispatch();
  const stock = stockColor(project, lists);
  const bar = project.base.held === "axis" ? (project.base.bar ?? "rectangular") : undefined;
  const shown = slant ? slantShown(slant.angle) : face;
  const page = !slant
    ? pageOf(face, [design.width * design.scale, design.height * design.scale, project.base.thickness])
    : slant.size
      ? { width: slant.size[0], depth: slant.size[1], thickness: slant.size[2] }
      : null;
  useSyncExternalStore(angleNews.subscribe, angleNews.version);
  const why = slant ? (design.models ?? []).map((model) => angleWhy(project, model.id, slant.angle)).filter((line): line is string => line !== null) : [];
  const active = project.steps.find((step) => step.id === activeStepId);
  const shapes = useMemo(() => shapesOnPage(design, shown, active ? { type: active.task.type } : undefined), [design, shown, active?.task.type]); // eslint-disable-line react-hooks/exhaustive-deps
  const owners = useMemo(() => regionOwners(project.steps), [project.steps]);
  const picked: Picked = active ? stepPicked(active) : { ids: selection, levels: selectedLevels };
  // A part's levels are picked one by one with nothing open or a Pocket, the one step that takes them, as in the drawing.
  const levelsShown = !active || active.task.type === "pocket";
  // Largest first, so that a shape inside another is on top; an outline's levels go over it and under what lies on it.
  const ordered = useMemo(() => orderedOnPage(shapes), [shapes]);
  const ink = inkOn(stock, INK_DARK, INK_LIGHT);
  const name = slant ? `The page of the bar turned to ${slant.angle}°` : pageName(face, bar !== undefined).replace(/^t/, "T");
  if (!page) return <div className="edge-page"><p className="edge-page-size muted">The bar's size at {slant!.angle}° is being worked out.</p></div>;
  const frame = pageFrame(page);
  return (
    <div className="edge-page">
      <svg
        className="canvas edge-page-svg"
        viewBox={`${frame.x} ${frame.y} ${frame.w} ${frame.h}`}
        role="group"
        aria-label={`${name}, from above as the material stands. Click a shape to select it.`}
        style={{ "--shape-edge": ink } as React.CSSProperties}
      >
        <rect className="page" x={0} y={0} width={page.width} height={page.depth} style={{ fill: stock }} />
        {ordered.map(({ region }) => {
          const id = region.id;
          const owner = owners.get(id);
          const levels = levelsShown ? levelsOf(region) : [];
          // An outline of which only some levels are picked is not marked itself: its levels are.
          const on = picked.ids.includes(id) && !(levelsShown && picked.levels[String(id)] !== undefined);
          const marked = pointedWhole(hovered, id);
          const partName = region.feature && design.models?.find((m) => m.id === region.feature!.model)?.name;
          const label = slant ? `Shape ${id}, seen with the bar at ${slant.angle}°` : `Shape ${id} of the ${face} ${bar === undefined ? "edge" : "face"}`;
          const click = (add: boolean) => dispatch({ type: "clickRegion", id, add });
          const point = (key?: string) => (active ? pointingAt((t) => dispatch({ type: "hoverTarget", target: t }), key === undefined ? { shape: id } : { shape: id, key }) : {});
          const { d, line } = shapeOnPage(region, page.depth);
          return (
            <Fragment key={id}>
              <path
                data-region={id}
                d={d}
                fillRule="evenodd"
                className={`region${line ? " line" : ""}${on ? (active ? " active used" : " selected") : ""}${owner ? " owned" : ""}${marked ? " hovered" : ""}${region.feature?.lost ? " lost" : ""}`}
                style={owner && !on && !line ? { fill: stepColor(owner, project.steps) } : undefined}
                tabIndex={0}
                role="button"
                aria-label={label}
                aria-pressed={on}
                {...point()}
                onClick={(e) => click(e.shiftKey)}
                onDoubleClick={() => {
                  // Two clicks anywhere on a part take it whole: its outline, with all its levels.
                  const whole = wholeOnPage(shapes, id);
                  if (whole !== null) dispatch({ type: "clickWholePart", shape: whole, sure: true });
                }}
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    click(e.shiftKey);
                  }
                }}
              >
                <title>{label}</title>
              </path>
              {levels.map((area) => {
                const key = area.key!;
                const levelOn = isLevelPicked(picked, { shape: id, key });
                const levelText = levelLabel({ area, shape: id, partName, thickness: page.thickness, picked: levelOn });
                const pick = (e: { shiftKey: boolean; ctrlKey: boolean; metaKey: boolean }) => dispatch({ type: "clickLevel", shape: id, key, add: e.shiftKey, take: e.ctrlKey || e.metaKey });
                return (
                  <path
                    key={key}
                    data-region={id}
                    data-level={key}
                    d={pagePath([area.outer, ...(area.holes ?? [])], page.depth)}
                    fillRule="evenodd"
                    className={`region level${levelOn ? (active ? " active used" : " selected") : ""}${pointedLevel(hovered, id, key) ? " hovered" : ""}`}
                    tabIndex={0}
                    role="button"
                    aria-label={levelText}
                    aria-pressed={levelOn}
                    {...point(key)}
                    onClick={pick}
                    onDoubleClick={() => dispatch({ type: "clickWholePart", shape: id, sure: true })}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        pick(e);
                      }
                    }}
                  >
                    <title>{levelText}</title>
                  </path>
                );
              })}
              {/* The outline's own line, over its levels, takes the part whole. */}
              {levels.length > 0 && (
                <path
                  className={`level-edge${marked ? " hovered" : ""}`}
                  data-region={id}
                  d={pagePath([region.outer, ...region.holes], page.depth)}
                  onClick={(e) => dispatch({ type: "clickWholePart", shape: id, add: e.shiftKey, take: e.ctrlKey || e.metaKey })}
                >
                  <title>{`${label}. Click its line, or double-click the part, for the whole part.`}</title>
                </path>
              )}
            </Fragment>
          );
        })}
        {slant && <SlantMarks angle={slant.angle} depthMm={page.depth} across={Math.max(frame.w, frame.h)} />}
      </svg>
      <p className="edge-page-size muted">
        {slant?.size ? slantSize(slant.size, bar!) : pageSize(page, bar)}
      </p>
      {why.length > 0 && (
        <div className="edge-page-why">
          {why.map((line) => (
            <p key={line} className="hint warn">{line}</p>
          ))}
        </div>
      )}
      {slant && why.length === 0 && shapes.length === 0 && (design.models ?? []).length > 0 && <p className="edge-page-size muted">No shapes at {slant.angle}° yet.</p>}
    </div>
  );
}
