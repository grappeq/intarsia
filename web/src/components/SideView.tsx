// The side view under the drawing, for a pocket, contour or drilling that takes its depths from a part: a cut across the stock
// through the middle of the picked row, to scale. The wood as it stands before the step, the part's floors dashed, what the step
// cuts with the picked row stronger, the first bit standing at the end of the cut, and two lines, From and To, to drag or to move
// with the arrow keys. A drag changes nothing but the picture until it ends; then it types the number as the field does.

import { useEffect, useMemo, useRef, useState } from "react";
import type { Design } from "../core/types";
import { membersOfGroup, pickedRow, withGroupEndOwn, woodAt, type Group } from "../model/groups";
import { pointedLevel, pointedWhole, pointingAt, targetOfMembers, type Target } from "../model/levels";
import { bandLabels, bandsOf, depthAtPointer, dragBegun, draggedTo, dragLimits, floorAreas, floorsOf, grabOffset, holdsOf, LEAST_HEIGHT, nudgedTo, pillShifts, reachWords, scaleFor, woodAlong } from "../model/sideView";
import { fmt } from "../state/model";
import { setSideOpen, useSideOpen, useSideSource, type SideSource } from "../state/sideView";
import { useApp, useDispatch } from "../state/store";
import type { End, Member } from "../model/depths";

const n = (value: number) => fmt(Math.round(value * 1000) / 1000);
/** How far above the stock the picture reaches, px: room for the bit. */
const AIR = 78;
/** How far apart the pills of the two lines are kept, px. */
const PILL_GAP = 28;

/** The side view of the open step, or nothing where the table has none to show. */
export function SideView() {
  const { project, activeStepId, pickedGroup, hovered } = useApp();
  const source = useSideSource();
  const open = useSideOpen();
  const dispatch = useDispatch();
  const design = project.design;
  if (!source || !design || source.stepId !== activeStepId) return null;
  const picked = pickedGroup?.stepId === source.stepId ? pickedGroup.members : [];
  return (
    <SideViewPicture
      design={design}
      source={source}
      picked={picked}
      hovered={hovered}
      open={open}
      onOpen={setSideOpen}
      onPick={(group) => dispatch({ type: "pickGroup", stepId: source.stepId, members: membersOfGroup(group) })}
      onPoint={(target) => dispatch({ type: "hoverTarget", target })}
      onEnd={(group, end, value) => {
        dispatch({ type: "pickGroup", stepId: source.stepId, members: membersOfGroup(group) });
        dispatch({ type: "updateStep", id: source.stepId, update: (j) => withGroupEndOwn(j, group, end, value, source.fresh) });
      }}
    />
  );
}

export interface SideViewPictureProps {
  design: Design;
  source: SideSource;
  picked: readonly Member[];
  hovered: Target | null;
  open: boolean;
  /** The width of the picture, px, where it is not measured (as in a test). */
  width?: number;
  onOpen: (open: boolean) => void;
  onPick: (group: Group) => void;
  onPoint: (target: Target | null) => void;
  /** An end moved to a depth, once: at the end of a drag, or at a key. */
  onEnd: (group: Group, end: End, value: number | undefined) => void;
}

/** The picture itself, given what it shows and what it does: free of the app's state, so that it can be shown in a test. */
export function SideViewPicture(props: SideViewPictureProps) {
  const { design, source, picked, hovered, open } = props;
  const { groups, wood, line, bit, thickness } = source;
  // The picked row; where it is no longer among the rows (undone, an agent's change, a shape taken out), the first with something to cut.
  const shown = pickedRow(groups, picked);
  // The box is found by a callback, so that the width is watched wherever and whenever it first appears.
  const [box, setBox] = useState<HTMLDivElement | null>(null);
  const svg = useRef<SVGSVGElement>(null);
  const [width, setWidth] = useState(props.width ?? 640);
  useEffect(() => {
    if (!box || typeof ResizeObserver === "undefined") return;
    const watch = new ResizeObserver(() => setWidth(Math.max(240, Math.round(box.clientWidth))));
    watch.observe(box);
    setWidth(Math.max(240, Math.round(box.clientWidth)));
    return () => watch.disconnect();
  }, [box]);
  // An end being dragged: only the picture follows it, until it is let go.
  const [drag, setDrag] = useState<{ end: End; value: number } | null>(null);
  const dragged = useRef<{ end: End; value: number } | null>(null);
  // A press on a line: where it went down and how far from the line, and whether it has moved enough to be a drag.
  const pressed = useRef<{ end: End; downY: number; offset: number; begun: boolean } | null>(null);

  const members = useMemo(() => groups.flatMap((g) => g.members), [groups]);
  const first = shown?.members[0];
  const bands = useMemo(() => (line && shown ? bandsOf(line, design, members, shown.members, thickness, source.strip) : []), [line, design, members, shown, thickness, source.strip]);
  const floors = useMemo(() => (line ? floorsOf(line, floorAreas(design, members, thickness)) : []), [line, design, members, thickness]);
  const standing = useMemo(() => (line ? woodAlong(wood?.line, line.length) : null), [line, wood]);
  const wooden = first ? woodAt(wood, first) : null;

  const head = open ? (
    <header className="side-head">
      <h2>{shown ? `Side view: ${shown.name}, ${shown.size}` : "Side view"}</h2>
      <button type="button" className="link" onClick={() => props.onOpen(false)} aria-label="Close the side view">
        Close
      </button>
    </header>
  ) : (
    <header className="side-head">
      <button type="button" className="link" onClick={() => props.onOpen(true)} aria-expanded="false">
        Show the side view
      </button>
    </header>
  );
  if (!open) return <section className="side-view closed" aria-label="Side view of the cut">{head}</section>;
  if (!line || !shown || !first) {
    return (
      <section className="side-view" aria-label="Side view of the cut">
        {head}
        <p className="side-say">Pick a row with an area to cut through.</p>
      </section>
    );
  }

  const { gutter, right, k } = scaleFor(width, line.length);
  const top = AIR;
  const height = Math.max(LEAST_HEIGHT, top + thickness * k + 14);
  const X = (t: number) => gutter + t * k;
  const Y = (depth: number) => top + depth * k;
  const [x0, x1] = [X(0), X(line.length)];
  const start = drag?.end === "start" ? drag.value : shown.start;
  const end = Math.min(drag?.end === "depth" ? drag.value : shown.end, thickness);
  const reachFrom = wooden?.found ? wooden.reachFrom : null;
  const woodTop = wooden?.found ? wooden.woodTop : null;
  // A cut right through goes past the bottom, where the picture ends: the bit has to reach that far.
  const reach = reachWords(drag?.end === "depth" ? drag.value : shown.end, reachFrom, bit?.edge);
  const known = { woodTop, ownStart: shown.ownStart, ownEnd: shown.ownEnd, reachFrom, edge: bit?.edge };
  const pointed = (m: Member) => (m.key === undefined ? pointedWhole(hovered, m.shape) : pointedLevel(hovered, m.shape, m.key));
  const groupOf = (id: string) => groups.find((g) => g.members.some((m) => (m.key === undefined ? String(m.shape) : `${m.shape}/${m.key}`) === id));
  // Where the bit stands: in the middle of the first stretch the picked row cuts.
  const mine = bands.find((b) => b.picked);
  const at = mine ? (X(mine.t0) + X(mine.t1)) / 2 : null;
  // A letter needs about 9 px a character; it stands over its member's widest stretch that no deeper one covers, where it fits.
  const labels = bandLabels(bands, (Math.max(...bands.map((b) => b.label.length), 1) * 9) / k);
  const shifts = pillShifts(Y(start), Y(end), PILL_GAP);

  const move = (to: End, y: number, offset: number) => {
    const rect = svg.current?.getBoundingClientRect();
    if (!rect) return;
    const raw = depthAtPointer(y, offset, rect.top, top, k);
    const value = draggedTo(to, raw, { start: shown.start, end: Math.min(shown.end, thickness), holds: holdsOf(to, known) }, thickness);
    dragged.current = { end: to, value };
    setDrag(dragged.current);
  };
  const finish = (commit: boolean) => {
    const last = dragged.current;
    pressed.current = null;
    dragged.current = null;
    setDrag(null);
    if (commit && last) {
      const was = last.end === "start" ? shown.start : Math.min(shown.end, thickness);
      if (Math.abs(was - last.value) > 1e-6) props.onEnd(shown, last.end, last.value);
    }
  };
  const grip = (which: End, label: string, value: number, shift: number) => {
    const { min, max } = dragLimits(which, shown.start, Math.min(shown.end, thickness), thickness);
    return (
      <div
        key={which}
        className={`side-handle${drag?.end === which ? " dragging" : ""}`}
        style={{ top: Y(value) }}
        role="slider"
        tabIndex={0}
        aria-label={`${label}, mm below the top`}
        aria-orientation="vertical"
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuenow={value}
        aria-valuetext={`${n(value)} mm`}
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture?.(e.pointerId);
          e.currentTarget.focus();
          const lineY = (svg.current?.getBoundingClientRect().top ?? 0) + Y(value);
          pressed.current = { end: which, downY: e.clientY, offset: grabOffset(lineY, e.clientY), begun: false };
        }}
        onPointerMove={(e) => {
          const p = pressed.current;
          if (!p || p.end !== which) return;
          if (!p.begun && dragBegun(p.downY, e.clientY)) p.begun = true;
          if (p.begun) move(which, e.clientY, p.offset);
        }}
        onPointerUp={() => finish(pressed.current?.begun === true)}
        onPointerCancel={() => finish(false)}
        onKeyDown={(e) => {
          const held = { start: shown.start, end: Math.min(shown.end, thickness) };
          let next: number | null = null;
          if (e.key === "ArrowUp" || e.key === "ArrowLeft") next = nudgedTo(which, value, -1, e.shiftKey, held, thickness);
          else if (e.key === "ArrowDown" || e.key === "ArrowRight") next = nudgedTo(which, value, 1, e.shiftKey, held, thickness);
          else if (e.key === "PageUp") next = nudgedTo(which, value, -1, true, held, thickness);
          else if (e.key === "PageDown") next = nudgedTo(which, value, 1, true, held, thickness);
          else if (e.key === "Home") next = min;
          else if (e.key === "End") next = max;
          if (next === null) return;
          e.preventDefault();
          if (Math.abs(next - value) > 1e-6) props.onEnd(shown, which, next);
        }}
      >
        <span className="side-zone" aria-hidden="true" />
        <span className="side-grip" aria-hidden="true" style={{ top: shift - 12 }}>
          {label} {n(value)}
        </span>
      </div>
    );
  };

  return (
    <section className="side-view" aria-label="Side view of the cut">
      {head}
      <p className="side-say" role="status">
        {source.waiting ? (reach ? null : <span>Working out where the material stands…</span>) : !wood ? <span>Where the material stands is not known.</span> : null}
        {reach ? <span className={reach.ok ? "" : "warn"}>{`${reach.text}.`}</span> : null}
        {wooden?.found && wooden.woodTop !== null && wood && (wooden.woodTop > start + 0.005 || wooden.woodTop < -0.005) ? (
          // Said only where the wood stands above where the cut starts: where it stands at the start, the From says it.
          <span>{`${reach ? " " : ""}${wooden.woodTop > 0 ? `Material stands from ${n(wooden.woodTop)} mm` : `Material stands ${n(-wooden.woodTop)} mm above the surface`}${wood.after.length > 0 ? `, after ${wood.after.join(", ")}` : ""}.`}</span>
        ) : null}
      </p>
      <div className="side-box" ref={setBox}>
        <svg ref={svg} className="side-svg" width={width} height={height} viewBox={`0 0 ${width} ${height}`} role="img" aria-label="Side view of the cut, to scale">
          <defs>
            <clipPath id="side-clip">
              <rect x={gutter} y={0} width={Math.max(0, width - gutter - right + 1)} height={height} />
            </clipPath>
          </defs>
          <g clipPath="url(#side-clip)">
            {/* The wood as it stands, from the top of the wood down; or, while that is not known, the stock to its surface, with nothing said of what is cut from it. */}
            {standing ? (
              standing.map((w, i) => <rect key={i} className="side-stock" x={X(w.t0)} y={Y(w.depth)} width={Math.max(0, X(w.t1) - X(w.t0))} height={Math.max(0, (thickness - w.depth) * k)} />)
            ) : (
              <rect className="side-stock" x={x0} y={Y(0)} width={x1 - x0} height={thickness * k} />
            )}
            {/* What is gone above the wood: an outline of it, dashed, on the empty. */}
            {standing && standing.filter((w) => w.depth > 0.005).map((w, i) => <rect key={i} className="side-gone" x={X(w.t0)} y={Y(0)} width={Math.max(0, X(w.t1) - X(w.t0))} height={w.depth * k} />)}
            {floors.map((f, i) => (
              <line key={i} className="side-floor" x1={X(f.t0)} x2={X(f.t1)} y1={Y(f.depth)} y2={Y(f.depth)} />
            ))}
            {bands.map((b, i) => {
              const group = groupOf(b.member);
              const hot = group?.members.some(pointed) ?? false;
              return (
                <g key={i} className={`side-band${b.picked ? " picked" : ""}${hot ? " hot" : ""}`} data-member={b.member} {...(group ? pointingAt(props.onPoint, targetOfMembers(group.members)!) : {})}>
                  <rect x={X(b.t0)} y={Y(Math.min(b.from, thickness))} width={Math.max(0, X(b.t1) - X(b.t0))} height={Math.max(0, (b.to - b.from) * k)} onClick={() => group && props.onPick(group)} />
                </g>
              );
            })}
            {labels.map((l) => (
              <text key={l.member} className={`side-letter${l.picked ? " picked" : ""}`} x={X(l.t)} y={Y(0) - 5} textAnchor="middle">
                {l.text}
              </text>
            ))}
            {bit && bit.edge && at !== null && (
              <g className={`side-bit${reach && !reach.ok ? " short" : ""}`} pointerEvents="none">
                <rect className="shank" x={at - (bit.shank * k) / 2} y={4} width={bit.shank * k} height={Math.max(0, Y(end - bit.edge) - 4)} />
                {bit.ball ? <path className="edge" d={ballEdge(at, bit.diameter * k, Math.max(4, Y(end - bit.edge)), Y(end))} /> : <rect className="edge" x={at - (bit.diameter * k) / 2} y={Math.max(4, Y(end - bit.edge))} width={bit.diameter * k} height={Math.max(0, Y(end) - Math.max(4, Y(end - bit.edge)))} />}
              </g>
            )}
          </g>
          <line className="side-surface" x1={x0} x2={x1} y1={Y(0)} y2={Y(0)} />
          {[
            ["start", start] as const,
            ["depth", end] as const,
          ].map(([which, value]) => (
            <g key={which} className={`side-line ${which}${drag?.end === which ? " dragging" : ""}`} pointerEvents="none">
              <line x1={0} x2={width} y1={Y(value)} y2={Y(value)} />
              <text x={4} y={Y(value) - 5}>
                {n(value)}
              </text>
            </g>
          ))}
        </svg>
        <div className="side-handles">{[grip("start", "From", start, shifts.start), grip("depth", "To", end, shifts.depth)]}</div>
      </div>
    </section>
  );
}

/** A ball end mill's cutting end in section: its edges up to the ball, whose underside is a half circle where it is as tall as it is wide, a part of one where it is not. `width` and the heights in px. */
export function ballEdge(at: number, width: number, top: number, bottom: number): string {
  const [left, right, r] = [at - width / 2, at + width / 2, width / 2];
  const height = Math.max(0, bottom - top);
  if (height >= r) return `M${left} ${top}H${right}V${bottom - r}A${r} ${r} 0 0 1 ${left} ${bottom - r}Z`;
  // Shorter than the ball is deep: the edges end inside it, where it is as wide as `w`.
  const w = 2 * Math.sqrt(Math.max(r * r - (r - height) ** 2, 0));
  return `M${at - w / 2} ${top}H${at + w / 2}A${r} ${r} 0 0 1 ${at - w / 2} ${top}Z`;
}
