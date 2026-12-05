// A choice between a few ways of cutting, each shown as a small picture of
// what it does, with its name under it.

import type { ReactNode } from "react";
import type { HelpTopic } from "./help";
import { HelpTip } from "./HelpTip";

export interface PictureOption<T extends string> {
  value: T;
  label: string;
  picture: ReactNode;
  /** Why it cannot be chosen as things stand: it is shown greyed out, with this as its tooltip. */
  off?: string;
  /** What it does and what it is for, in a sentence: its tooltip while it can be chosen. */
  tip?: string;
}

/** An option's tooltip: why it is greyed out, or else what it does. */
export function pictureTitle(option: { off?: string; tip?: string }): string | undefined {
  return option.off ?? option.tip;
}

export function PictureChoice<T extends string>(props: { label: string; value: T; options: PictureOption<T>[]; onChange: (value: T) => void; hint?: ReactNode; help?: HelpTopic }) {
  return (
    <div className="field">
      <span className="field-label">
        {props.label}
        {props.help && <HelpTip topic={props.help} />}
      </span>
      <div className="pictures" role="radiogroup" aria-label={props.label}>
        {props.options.map((option) => (
          <button
            key={option.value}
            type="button"
            role="radio"
            aria-checked={option.value === props.value}
            // Not `disabled`: a disabled button shows no tooltip everywhere, and the tooltip says why.
            aria-disabled={option.off !== undefined || undefined}
            title={pictureTitle(option)}
            className="picture"
            onClick={() => option.off === undefined && props.onChange(option.value)}
          >
            {option.picture}
            <span>{option.label}</span>
          </button>
        ))}
      </div>
      {props.hint && <span className="hint">{props.hint}</span>}
    </div>
  );
}

/** A picture's frame: 56 by 40, drawn with the colours of the page. */
function Frame(props: { children: ReactNode }) {
  return (
    <svg viewBox="0 0 56 40" aria-hidden="true">
      {props.children}
    </svg>
  );
}

/** An arrow head at the end of a path that arrives heading `dx`, `dy`. */
function head(x: number, y: number, dx: number, dy: number): string {
  const [px, py] = [-dy, dx];
  return `M ${x} ${y} L ${x - dx * 4 + px * 2.5} ${y - dy * 4 + py * 2.5} L ${x - dx * 4 - px * 2.5} ${y - dy * 4 - py * 2.5} Z`;
}

/** Straight passes back and forth across an area, along X or along Y. */
function passes(x: number, y: number, w: number, h: number, along: "x" | "y", lines: number): string {
  const out: string[] = [];
  for (let i = 0; i < lines; i++) {
    const t = lines === 1 ? 0.5 : i / (lines - 1);
    const forward = i % 2 === 0;
    if (along === "x") {
      const yy = y + t * h;
      out.push(`${i === 0 ? "M" : "L"} ${forward ? x : x + w} ${yy} L ${forward ? x + w : x} ${yy}`);
    } else {
      const xx = x + t * w;
      out.push(`${i === 0 ? "M" : "L"} ${xx} ${forward ? y + h : y} L ${xx} ${forward ? y : y + h}`);
    }
  }
  return out.join(" ");
}

/** The tool's path: straight passes, or rings that follow the outline. */
export const PATTERN_PICTURES = {
  raster: (
    <Frame>
      <rect className="pic-area" x="6" y="6" width="44" height="28" rx="1.5" />
      <path className="pic-path" d={passes(11, 11, 34, 18, "x", 5)} />
    </Frame>
  ),
  offset: (
    <Frame>
      <rect className="pic-area" x="6" y="6" width="44" height="28" rx="1.5" />
      <rect className="pic-path" x="11" y="11" width="34" height="18" rx="1" />
      <rect className="pic-path" x="16" y="15.5" width="24" height="9" rx="1" />
      <path className="pic-path" d="M 21 20 H 35" />
    </Frame>
  ),
};

/** Which way straight passes run: along the longer side whichever that is, along X, or along Y. */
export const DIRECTION_PICTURES = {
  longer: (
    <Frame>
      <rect className="pic-area" x="3" y="11" width="28" height="18" rx="1.5" />
      <path className="pic-path" d={passes(7, 15, 20, 10, "x", 3)} />
      <rect className="pic-area" x="37" y="4" width="16" height="32" rx="1.5" />
      <path className="pic-path" d={passes(41, 8, 8, 24, "y", 3)} />
    </Frame>
  ),
  x: (
    <Frame>
      <rect className="pic-area" x="6" y="3" width="44" height="24" rx="1.5" />
      <path className="pic-path" d={passes(11, 8, 34, 14, "x", 4)} />
      <path className="pic-axis" d="M 14 34 H 40" />
      <path className="pic-axis fill" d={head(42, 34, 1, 0)} />
      <text className="pic-text" x="46" y="37">
        X
      </text>
    </Frame>
  ),
  y: (
    <Frame>
      <rect className="pic-area" x="16" y="3" width="36" height="34" rx="1.5" />
      <path className="pic-path" d={passes(21, 8, 26, 24, "y", 5)} />
      <path className="pic-axis" d="M 8 32 V 12" />
      <path className="pic-axis fill" d={head(8, 10, 0, -1)} />
      <text className="pic-text" x="5" y="8">
        Y
      </text>
    </Frame>
  ),
};

/** A drilled hole in section, with what its depth is measured to marked beside it: down to `level`. */
function drilled(level: number) {
  return (
    <Frame>
      <rect className="pic-stock" x="3" y="8" width="50" height="29" rx="1.5" />
      <path className="pic-cut solid" d="M19 8V23L25 30L31 23V8" />
      <path className="pic-line" d={`M${level === 30 ? 25 : 31} ${level}H40`} />
      <path className="pic-path" d={`M41 8H47M44 8V${level}M41 ${level}H47`} />
    </Frame>
  );
}

/** What a drilling's depth is the depth of: the drill's point, or the hole where it is still full width. */
export const DRILL_DEPTH_PICTURES = {
  point: drilled(30),
  full_width: drilled(23),
};

/** Which edge a chamfer bevels, seen from above: material is filled, what was cut away is not. */
export const CHAMFER_PICTURES = {
  outside: (
    <Frame>
      <rect className="pic-cut" x="3" y="3" width="50" height="34" rx="2" />
      <rect className="pic-stock" x="14" y="9" width="28" height="22" rx="3" />
      <rect className="pic-bevel" x="15.5" y="10.5" width="25" height="19" rx="2" />
    </Frame>
  ),
  inside: (
    <Frame>
      <rect className="pic-stock" x="3" y="3" width="50" height="34" rx="2" />
      <rect className="pic-cut solid" x="14" y="9" width="28" height="22" rx="3" />
      <rect className="pic-bevel" x="12.5" y="7.5" width="31" height="25" rx="4" />
    </Frame>
  ),
};

/** Where a contour's tool runs, seen from above: the cut is the gap in the material, the dashed line the shape's outline. */
export const CONTOUR_PICTURES = {
  outside: (
    <Frame>
      <rect className="pic-stock" x="3" y="3" width="50" height="34" rx="2" />
      <rect className="pic-slot" x="12" y="7" width="32" height="26" rx="5" />
      <rect className="pic-line" x="14" y="9" width="28" height="22" rx="3" />
    </Frame>
  ),
  inside: (
    <Frame>
      <rect className="pic-stock" x="3" y="3" width="50" height="34" rx="2" />
      <rect className="pic-slot" x="16" y="11" width="24" height="18" rx="2" />
      <rect className="pic-line" x="14" y="9" width="28" height="22" rx="3" />
    </Frame>
  ),
  on: (
    <Frame>
      <rect className="pic-stock" x="3" y="3" width="50" height="34" rx="2" />
      <rect className="pic-slot" x="14" y="9" width="28" height="22" rx="3" />
      <rect className="pic-line" x="14" y="9" width="28" height="22" rx="3" />
    </Frame>
  ),
};

/** The cut round a part seen from above, and the tabs left across it: none, four spaced evenly, or three put by hand where wanted. */
export const TABS_PICTURES = {
  none: (
    <Frame>
      <rect className="pic-stock" x="3" y="3" width="50" height="34" rx="2" />
      <rect className="pic-slot" x="12" y="8" width="32" height="24" rx="4" />
    </Frame>
  ),
  evenly: (
    <Frame>
      <rect className="pic-stock" x="3" y="3" width="50" height="34" rx="2" />
      <rect className="pic-slot" x="12" y="8" width="32" height="24" rx="4" />
      <rect className="pic-tab" x="26" y="5" width="4" height="6" />
      <rect className="pic-tab" x="26" y="29" width="4" height="6" />
      <rect className="pic-tab" x="9" y="18" width="6" height="4" />
      <rect className="pic-tab" x="41" y="18" width="6" height="4" />
    </Frame>
  ),
  hand: (
    <Frame>
      <rect className="pic-stock" x="3" y="3" width="50" height="34" rx="2" />
      <rect className="pic-slot" x="12" y="8" width="32" height="24" rx="4" />
      <rect className="pic-tab" x="17" y="5" width="4" height="6" />
      <rect className="pic-tab" x="41" y="24" width="6" height="4" />
      <rect className="pic-tab" x="33" y="29" width="4" height="6" />
      <path className="pic-pointer" d="M37 9.5V19l2.6-2.4 1.9 4 1.6-.8-1.9-3.9h3.5z" />
    </Frame>
  ),
};

/**
 * Where a facing's tool stops, seen from above: the area is the dashed
 * rectangle, what is cut the pale fill in the material, and the tool the circle at
 * the end of a pass, its centre marked. Its radius is 5; past the edge, its
 * centre goes 3 beyond.
 */
function stopped(centreX: number, grow: number, round: number) {
  return (
    <Frame>
      <rect className="pic-stock" x="1" y="1" width="54" height="38" rx="2" />
      <rect className="pic-faced" x={14 - grow} y={10 - grow} width={28 + 2 * grow} height={20 + 2 * grow} rx={round} />
      <rect className="pic-line" x="14" y="10" width="28" height="20" />
      <circle className="pic-tool" cx={centreX} cy="20" r="5" />
      <circle className="pic-axis fill" cx={centreX} cy="20" r="1" />
    </Frame>
  );
}

export const FACING_STOP_PICTURES = {
  inside: stopped(37, 0, 5),
  edge: stopped(42, 5, 5),
  past: stopped(45, 8, 5),
};

/** Where Z0 is, seen from the side: the board's top face, or the bed under it. */
export const ORIGIN_Z_PICTURES = {
  top: (
    <Frame>
      <rect className="pic-stock" x="8" y="13" width="40" height="14" />
      <rect className="pic-area" x="3" y="27" width="50" height="6" />
      <path className="pic-line" d="M3 13H53" />
      <text className="pic-text" x="28" y="9" textAnchor="middle">
        Z0
      </text>
    </Frame>
  ),
  bed: (
    <Frame>
      <rect className="pic-stock" x="8" y="9" width="40" height="14" />
      <rect className="pic-area" x="3" y="23" width="50" height="6" />
      <path className="pic-line" d="M3 23H53" />
      <text className="pic-text" x="28" y="38" textAnchor="middle">
        Z0
      </text>
    </Frame>
  ),
};
