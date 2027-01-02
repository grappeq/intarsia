// Small line drawings: one per kind of step, and those of the editing
// toolbar and its drawing tools. Drawn on a 20 x 20 grid in the colour of the text around them.

import type { ReactNode } from "react";
import type { StepType } from "../core/types";

function Icon({ children, label }: { children: ReactNode; label?: string }) {
  return (
    <svg
      className="icon"
      viewBox="0 0 20 20"
      width="20"
      height="20"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
      strokeLinejoin="round"
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
    >
      {children}
    </svg>
  );
}

/** The material that is left, in a cross-section. */
const SOLID = { fill: "currentColor", fillOpacity: 0.16 };

const STEP_ICONS: Record<StepType, ReactNode> = {
  // Cross-sections through the stock: what the cut leaves.
  vcarve: (
    <>
      <path d="M1.5 5.5H5l5 9 5-9h3.5V18h-17z" {...SOLID} stroke="none" />
      <path d="M1.5 5.5H5l5 9 5-9h3.5" />
      <path d="M6.2 3.2h7.6L10 10z" fill="currentColor" stroke="none" />
    </>
  ),
  flat: (
    <>
      <path d="M1.5 5.5H5V13h10V5.5h3.5V18h-17z" {...SOLID} stroke="none" />
      <path d="M1.5 5.5H5V13h10V5.5h3.5" />
      <rect x="6.6" y="3.2" width="6.8" height="8.2" fill="currentColor" stroke="none" />
    </>
  ),
  pocket: (
    <>
      <path d="M1.5 5.5H5V13h10V5.5h3.5V18h-17z" {...SOLID} stroke="none" />
      <path d="M1.5 5.5H5V13h10V5.5h3.5" />
    </>
  ),
  // From above: the tool on its way round a shape.
  contour: (
    <>
      <rect x="5" y="5" width="10" height="10" rx="2" {...SOLID} stroke="none" />
      <rect x="2.5" y="2.5" width="15" height="15" rx="4" strokeDasharray="2.6 2.6" />
      <circle cx="17.5" cy="10" r="2" fill="currentColor" stroke="none" />
    </>
  ),
  // A cross-section through an edge, bevelled.
  chamfer: (
    <>
      <path d="M2 18V9.5L8.5 3H18v15z" {...SOLID} stroke="none" />
      <path d="M2 18V9.5" />
      <path d="M8.5 3H18" />
      <path d="M2 9.5L8.5 3" strokeWidth="2.6" />
    </>
  ),
  // From above: a hole, with the marks of its centre round it.
  drill: (
    <>
      <rect x="2" y="2" width="16" height="16" rx="2" {...SOLID} stroke="none" />
      <circle cx="10" cy="10" r="3.6" />
      <path d="M10 2.5v2.6M10 14.9v2.6M2.5 10h2.6M14.9 10h2.6" />
    </>
  ),
  // In section: a ball end mill over a curved surface.
  finish: (
    <>
      <path d="M6 1.5v7.5a4 4 0 0 0 8 0V1.5" />
      <path d="M1.5 17.5c5 0 5-4 8.5-4s3.5 4 8.5 4" />
    </>
  ),
  // In section: a hole with the teeth of a thread in its walls.
  thread: (
    <>
      <path d="M1.5 3h5v14h-5zM13.5 3h5v14h-5z" {...SOLID} stroke="none" />
      <path d="M6.5 5l2.4 1.2M6.5 9l2.4 1.2M6.5 13l2.4 1.2M13.5 5l-2.4 1.2M13.5 9l-2.4 1.2M13.5 13l-2.4 1.2" />
    </>
  ),
  // From above: straight passes back and forth over the stock.
  facing: (
    <>
      <rect x="2" y="3" width="16" height="14" rx="1.5" {...SOLID} stroke="none" />
      <path d="M4 6h12v4H4v4h12" />
      <path d="M13.5 12l2.5 2-2.5 2" />
    </>
  ),
  // In section: the plug in its pocket, and the backer coming off above the cut.
  saw: (
    <>
      <path d="M1.5 12.5H5l1.5 3.5h7l1.5-3.5h3.5V18h-17z" {...SOLID} stroke="none" />
      <path d="M1.5 12.5H5l1.5 3.5h7l1.5-3.5h3.5" />
      <path d="M7 12.5V9.6h6v2.9" fill="currentColor" fillOpacity="0.45" stroke="none" />
      <path d="M1.5 8.6h17" strokeDasharray="2 1.6" />
      <path d="M4 2.5h12v3H4z" fill="currentColor" stroke="none" transform="rotate(-7 10 4)" />
    </>
  ),
  // The plate in section, with an arc over it that turns it over: the other face comes up.
  turn: (
    <>
      <path d="M2 11.5h16v3H2z" {...SOLID} stroke="none" />
      <path d="M2 11.5h16" />
      <path d="M4.5 8.2a6 6 0 0 1 11 0" />
      <path d="M15.6 4.4l-.1 3.9-3.6-1.2" />
      <path d="M3 17.5h14" strokeDasharray="2 2" />
    </>
  ),
  // A bar turned to a profile, seen from the side, on its axis.
  lathe: (
    <>
      <path d="M2 5h5v2.5h5V5h6v10h-6v-2.5H7V15H2z" {...SOLID} />
      <path d="M1 10h18" strokeDasharray="3 1.6" />
    </>
  ),
  // A bar seen from the side, with grooves spiralling along it.
  grooves: (
    <>
      <path d="M2 5h16v10H2z" />
      <path d="M4 15 9 5M9 15l5-10M14 15l4-8" />
    </>
  ),
  // A peg seen from the side, with the teeth of a thread along it.
  bar_thread: (
    <>
      <path d="M1 7h5v6H1z" {...SOLID} />
      <path d="M6 6.5h12v7H6zM8 6.5l1.5 7M11 6.5l1.5 7M14 6.5l1.5 7" />
    </>
  ),
  // The same bar with a slot down to a neck.
  part_off: (
    <>
      <path d="M2 5h6v4h3V5h7v10h-7v-4H8v4H2z" {...SOLID} />
      <path d="M9.5 1.5v5" />
    </>
  ),
  // In section: the plug, turned over, going down into its pocket.
  glue: (
    <>
      <path d="M1.5 11.5H5l1.5 4h7l1.5-4h3.5V18h-17z" {...SOLID} stroke="none" />
      <path d="M1.5 11.5H5l1.5 4h7l1.5-4h3.5" />
      <path d="M4 2.5h12v3h-2.2L12.6 9H7.4L6.2 5.5H4z" fill="currentColor" stroke="none" />
    </>
  ),
};

/** The symbol of a kind of inlay or operation. */
export function StepIcon({ type }: { type: StepType }) {
  return <Icon>{STEP_ICONS[type]}</Icon>;
}

/** A corner rounded over instead of bevelled: a chamfer cut with a corner-rounding bit. */
export function FilletIcon() {
  return (
    <Icon>
      <path d="M2 18V10a7 7 0 0 1 7-7h9v15z" {...SOLID} stroke="none" />
      <path d="M9 3h9" />
      <path d="M2 18v-8" />
      <path d="M2 10a7 7 0 0 1 7-7" strokeWidth="2.6" />
    </Icon>
  );
}

const ARRANGE_ICONS = {
  undo: <path d="M7 5L3 9l4 4M3 9h9a5 5 0 0 1 0 10h-2" transform="translate(0 -2)" />,
  redo: <path d="M13 5l4 4-4 4M17 9H8a5 5 0 0 0 0 10h2" transform="translate(0 -2)" />,
  // The modes' icons: Move's goes above Rotate's, Scale's below it.
  // Four ways out from a small square: the Move mode.
  move: (
    <>
      <rect x="7.5" y="7.5" width="5" height="5" rx=".8" fill="currentColor" fillOpacity=".25" />
      <path d="M10 5V1.8M8 3.6l2-1.9 2 1.9M10 15v3.2M8 16.4l2 1.9 2-1.9M5 10H1.8M3.6 8l-1.9 2 1.9 2M15 10h3.2M16.4 8l1.9 2-1.9 2" />
    </>
  ),
  // A cube in a circular arrow: the Rotate mode.
  rotate: (
    <>
      <path d="M10 5.8l3.7 2.1v4.2L10 14.2l-3.7-2.1V7.9z" fill="currentColor" fillOpacity=".25" />
      <path d="M6.3 7.9L10 10l3.7-2.1M10 10v4.2" />
      <path d="M17.5 7.2A8 8 0 1 0 17.5 12.8" />
      <path d="M17.9 2.9v4.4h-4.4" />
    </>
  ),
  // A small square growing into a large one: the Scale mode.
  scale: (
    <>
      <rect x="2.5" y="10.5" width="7" height="7" rx="1" fill="currentColor" fillOpacity=".25" />
      <path d="M2.5 7V4a1.5 1.5 0 0 1 1.5-1.5h12A1.5 1.5 0 0 1 17.5 4v12a1.5 1.5 0 0 1-1.5 1.5h-3" strokeDasharray="2.2 2.6" />
      <path d="M10.5 9.5L15 5M11.5 5H15v3.5" />
    </>
  ),
  // A block and a can: a cuboid and a cylinder added by their sizes.
  cuboid: <path d="M2.5 7.5h11v9h-11zM2.5 7.5l4-4h11l-4 4M17.5 3.5v9l-4 4" />,
  cylinder: (
    <>
      <ellipse cx="10" cy="5" rx="6.5" ry="2.5" />
      <path d="M3.5 5v10c0 1.4 2.9 2.5 6.5 2.5s6.5-1.1 6.5-2.5V5" />
    </>
  ),
  chain: <path d="M8.5 11.5a3 3 0 0 0 4.3 0l3-3a3 3 0 0 0-4.3-4.3l-1 1M11.5 8.5a3 3 0 0 0-4.3 0l-3 3a3 3 0 0 0 4.3 4.3l1-1" />,
  chainOpen: <path d="M13 11.3l2.8-2.8a3 3 0 0 0-4.3-4.3L8.7 7M7 8.7l-2.8 2.8a3 3 0 0 0 4.3 4.3L11.3 13M5 3v2M3 5h2M15 17v-2M17 15h-2" />,
  mirrorX: (
    <>
      <path d="M10 2v16" strokeDasharray="2 2.4" />
      <path d="M7.5 5.5L2.5 14.5h5z" />
      <path d="M12.5 5.5l5 9h-5z" fill="currentColor" fillOpacity="0.3" />
    </>
  ),
  mirrorY: (
    <>
      <path d="M2 10h16" strokeDasharray="2 2.4" />
      <path d="M5.5 7.5l9-5v5z" />
      <path d="M5.5 12.5l9 5v-5z" fill="currentColor" fillOpacity="0.3" />
    </>
  ),
  centreX: (
    <>
      <path d="M10 2v16" />
      <rect x="4" y="5" width="12" height="4" rx="1" fill="currentColor" fillOpacity="0.3" />
      <rect x="6.5" y="11.5" width="7" height="4" rx="1" fill="currentColor" fillOpacity="0.3" />
    </>
  ),
  centreY: (
    <>
      <path d="M2 10h16" />
      <rect x="5" y="4" width="4" height="12" rx="1" fill="currentColor" fillOpacity="0.3" />
      <rect x="11.5" y="6.5" width="4" height="7" rx="1" fill="currentColor" fillOpacity="0.3" />
    </>
  ),
  // The material seen from the side, with a part in the middle of its height.
  centreZ: (
    <>
      <path d="M2 4h16v12H2z" strokeOpacity="0.5" />
      <path d="M2 10h3M15 10h3" />
      <rect x="6.5" y="7" width="7" height="6" rx="0.5" fill="currentColor" fillOpacity="0.3" />
    </>
  ),
  // The stock seen from the side, with a part in it: its top on the stock's top, or its bottom on the stock's bottom.
  flushTop: (
    <>
      <path d="M2 4h16" />
      <path d="M2 4v12h16V4" strokeOpacity="0.5" />
      <rect x="6.5" y="4" width="7" height="6" rx="0.5" fill="currentColor" fillOpacity="0.3" />
    </>
  ),
  sitBottom: (
    <>
      <path d="M2 16h16" />
      <path d="M2 16V4h16v12" strokeOpacity="0.5" />
      <rect x="6.5" y="10" width="7" height="6" rx="0.5" fill="currentColor" fillOpacity="0.3" />
    </>
  ),
  copy: (
    <>
      <rect x="7" y="7" width="10" height="10" rx="1.5" />
      <path d="M13 4.5V4a1.5 1.5 0 0 0-1.5-1.5h-7A1.5 1.5 0 0 0 3 4v7a1.5 1.5 0 0 0 1.5 1.5H5" />
    </>
  ),
  // A shape, and a second outline the same distance all round it, its corners round.
  offset: (
    <>
      <rect x="6.5" y="6.5" width="7" height="7" rx="1" fill="currentColor" fillOpacity="0.3" />
      <rect x="2.5" y="2.5" width="15" height="15" rx="5" strokeDasharray="2.4 2" />
    </>
  ),
  keep: (
    <>
      <rect x="6" y="6" width="8" height="8" rx="1" fill="currentColor" fillOpacity="0.3" />
      <path d="M2.5 6V2.5H6M14 2.5h3.5V6M17.5 14v3.5H14M6 17.5H2.5V14" />
    </>
  ),
  remove: (
    <>
      <path d="M3.5 5.5h13M8 5.5V3.5h4v2M5.5 5.5l.8 11h7.4l.8-11" />
      <path d="M8.5 8.5v5M11.5 8.5v5" />
    </>
  ),
  add: (
    <>
      <path d="M4 3h8l4 4v10H4z" />
      <path d="M10 9v6M7 12h6" />
    </>
  ),
  edit: (
    <>
      <path d="M3 17l1-4.2L13.8 3 17 6.2 7.2 16z" />
      <path d="M11.6 5.2l3.2 3.2" />
    </>
  ),
  // A name being typed: a field, and the text cursor in it.
  rename: (
    <>
      <path d="M9.5 6H4a1.5 1.5 0 0 0-1.5 1.5v5A1.5 1.5 0 0 0 4 14h5.5M15.5 6h.5a1.5 1.5 0 0 1 1.5 1.5v5A1.5 1.5 0 0 1 16 14h-.5" />
      <path d="M12.5 3.5v13M10.5 3.5h4M10.5 16.5h4" />
    </>
  ),
  rectangle: <rect x="2.5" y="5" width="15" height="10" rx="1.5" fill="currentColor" fillOpacity="0.16" />,
  ellipse: <ellipse cx="10" cy="10" rx="7.5" ry="5.5" fill="currentColor" fillOpacity="0.16" />,
  polygon: <path d="M10 2.5l6.5 3.75v7.5L10 17.5l-6.5-3.75v-7.5z" fill="currentColor" fillOpacity="0.16" />,
  line: (
    <>
      <path d="M3.5 15.5l5-9 4 5.5 4-7" fill="none" />
      <circle cx="3.5" cy="15.5" r="1.2" fill="currentColor" />
      <circle cx="16.5" cy="5" r="1.2" fill="currentColor" />
    </>
  ),
  pick: <path d="M5 3l9.5 7.5-4.2.6 2.6 5-1.8.9-2.5-5L5 15z" />,
  // Layers of the drawing: a stack of sheets, and what is done to one.
  layers: (
    <>
      <path d="M10 3l7.5 4-7.5 4-7.5-4z" fill="currentColor" fillOpacity="0.16" />
      <path d="M2.5 10.5l7.5 4 7.5-4M2.5 14l7.5 4 7.5-4" />
    </>
  ),
  toLayer: (
    <>
      <path d="M10 2v8.5M6.5 7L10 10.5 13.5 7" />
      <path d="M2.5 13.5l7.5 4 7.5-4" />
    </>
  ),
  eye: (
    <>
      <path d="M1.5 10s3.2-5.5 8.5-5.5 8.5 5.5 8.5 5.5-3.2 5.5-8.5 5.5S1.5 10 1.5 10z" />
      <circle cx="10" cy="10" r="2.4" />
    </>
  ),
  eyeOff: (
    <>
      <path d="M1.5 10s3.2-5.5 8.5-5.5 8.5 5.5 8.5 5.5-3.2 5.5-8.5 5.5S1.5 10 1.5 10z" strokeOpacity="0.45" />
      <path d="M3.5 3.5l13 13" />
    </>
  ),
  lock: (
    <>
      <rect x="4.5" y="9" width="11" height="8" rx="1.5" fill="currentColor" fillOpacity="0.16" />
      <path d="M7 9V6.5a3 3 0 0 1 6 0V9" />
    </>
  ),
  unlock: (
    <>
      <rect x="4.5" y="9" width="11" height="8" rx="1.5" />
      <path d="M7 9V6.5a3 3 0 0 1 5.7-1.3" />
    </>
  ),
  close: <path d="M5.5 5.5l9 9M14.5 5.5l-9 9" />,
  // A part of a 3D model: a block seen from a corner.
  part: (
    <>
      <path d="M10 2.5l6.5 3.5v8L10 17.5 3.5 14V6z" />
      <path d="M3.5 6L10 9.5 16.5 6M10 9.5v8" />
      <path d="M10 9.5L3.5 6 10 2.5 16.5 6z" fill="currentColor" fillOpacity="0.2" stroke="none" />
    </>
  ),
  plus: <path d="M10 4v12M4 10h12" />,
  grip: (
    <>
      <circle cx="7.5" cy="5" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="12.5" cy="5" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="7.5" cy="10" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="12.5" cy="10" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="7.5" cy="15" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="12.5" cy="15" r="1.2" fill="currentColor" stroke="none" />
    </>
  ),
} as const;

export type ToolIconName = keyof typeof ARRANGE_ICONS;

/** A symbol of the drawing's toolbars. */
export function ToolIcon({ name }: { name: ToolIconName }) {
  return <Icon>{ARRANGE_ICONS[name]}</Icon>;
}

const SYNC_ICONS = {
  folder: <path d="M3 6h5l2 2h7v8H3z" />,
  project: (
    <>
      <path d="M5 3h7l3 3v11H5z" />
      <path d="M12 3v3h3" />
    </>
  ),
  tool: (
    <>
      <path d="M8 3h4v8H8z" />
      <path d="M8 11l2 6 2-6M8 6l4 2" />
    </>
  ),
  settings: (
    <>
      <path d="M4 6h12M4 10h12M4 14h12" />
      <circle cx="8" cy="6" r="1.6" fill="var(--surface)" />
      <circle cx="13" cy="10" r="1.6" fill="var(--surface)" />
      <circle cx="7" cy="14" r="1.6" fill="var(--surface)" />
    </>
  ),
  browser: (
    <>
      <path d="M3 4h14v12H3z" />
      <path d="M3 8h14" />
    </>
  ),
  server: (
    <>
      <path d="M4 4h12v5H4zM4 11h12v5H4z" />
      <path d="M7 6.5h.01M7 13.5h.01" />
    </>
  ),
  right: <path d="M4 10h12M12 6l4 4-4 4" />,
  left: <path d="M16 10H4M8 6l-4 4 4 4" />,
  both: (
    <>
      <path d="M7 7h9v9H7z" />
      <path d="M4 13V4h9" />
    </>
  ),
  trash: (
    <>
      <path d="M4 6h12M8 6V4h4v2" />
      <path d="M6 6l1 11h6l1-11" />
    </>
  ),
  open: <path d="M5 8l5 5 5-5" />,
  closed: <path d="M8 5l5 5-5 5" />,
} as const;

export type SyncIconName = keyof typeof SYNC_ICONS;

/** A symbol of the list of what two places keep differently. */
export function SyncIcon({ name }: { name: SyncIconName }) {
  return <Icon>{SYNC_ICONS[name]}</Icon>;
}
