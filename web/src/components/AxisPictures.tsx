// A picture for each group of the 4th-axis settings: which length each field means. Drawn with the app's own colours
// (`axisPictures.css`), with no numbers on them: the fields say those.

import type { FarEnd } from "../core/types";
import "./axisPictures.css";

/** A dimension line with its two arrow heads, across or down. */
function Dim({ x0, y0, x1, y1 }: { x0: number; y0: number; x1: number; y1: number }) {
  const across = y0 === y1;
  const head = (x: number, y: number, to: 1 | -1) => (across ? `M${x} ${y}l${7 * to}-3v6z` : `M${x} ${y}l-3 ${7 * to}h6z`);
  return (
    <>
      <line x1={x0} y1={y0} x2={x1} y2={y1} className="dim" />
      <path className="dimf" d={head(x0, y0, 1) + head(x1, y1, -1)} />
    </>
  );
}

const Frame = ({ box, label, children }: { box: string; label: string; children: React.ReactNode }) => (
  <svg viewBox={box} role="img" aria-label={label}>
    {children}
  </svg>
);

/** The module from the front: the chuck at the left, the bar, and what is at the far end. */
export function ModulePicture({ farEnd }: { farEnd: FarEnd }) {
  const far = farEnd === "tailstock" ? "the tailstock" : farEnd === "chuck" ? "a second chuck" : "nothing";
  return (
    <div className="axis-pic wide">
      <Frame box="0 0 330 150" label={`The module from the front: the chuck on the left, the bar, and ${far} on the right`}>
        <line x1="22" y1="14" x2="22" y2="136" className="ref" />
        <text className="sm" x="6" y="147">
          X0
        </text>
        <rect className="body" x="44" y="42" width="40" height="76" rx="2" />
        <path className="jaw" d="M84 50h24v9h-8v9h-8v6h-8zM84 110h24v-9h-8v-9h-8v-6h-8z" />
        <rect className="bar" x="92" y="68" width={farEnd === "none" ? 140 : 176} height="24" />
        <rect className="off" x="108" y="42" width="7" height="76" />
        <line x1="108" y1="36" x2="108" y2="124" className="wall" />
        {farEnd === "tailstock" && <path className="body" d="M268 80l14-9v-27h26v72h-26v-27z" />}
        {farEnd === "chuck" && (
          <>
            <rect className="body" x="276" y="42" width="40" height="76" rx="2" />
            <path className="jaw" d="M276 50h-24v9h8v9h8v6h8zM276 110h-24v-9h8v-9h8v-6h8z" />
          </>
        )}
        <line x1="34" y1="80" x2="322" y2="80" className="axis" />
        <Dim x0={22} y0={26} x1={108} y1={26} />
        <text x="30" y="21">
          tips from X0
        </text>
        {farEnd === "tailstock" && (
          <>
            <Dim x0={318} y0={44} x1={318} y1={116} />
            <text x="232" y="36">
              tailstock's body
            </text>
          </>
        )}
        <text x="118" y="134">
          kept off
        </text>
        <text className="sm" x="44" y="134">
          chuck
        </text>
      </Frame>
    </div>
  );
}

/** One jaw from the side, and the chuck seen along the axis. */
export function JawPictures() {
  return (
    <div className="axis-duo">
      <figure className="axis-pic">
        <Frame box="0 0 190 176" label="One jaw from the side: steps standing out of the chuck's face, step 1 nearest the axis">
          <rect className="body" x="8" y="22" width="40" height="124" />
          <path className="jaw" d="M48 134h63v-33h-20v-33h-21v-32h-22z" />
          <line x1="4" y1="158" x2="186" y2="158" className="axis" />
          <line x1="48" y1="14" x2="48" y2="150" className="ref" />
          <Dim x0={48} y0={126} x1={111} y1={126} />
          <Dim x0={48} y0={92} x1={91} y1={92} />
          <Dim x0={48} y0={60} x1={70} y1={60} />
          <text x="64" y="121">
            out
          </text>
          <text x="57" y="87">
            out
          </text>
          <Dim x0={150} y0={101} x1={150} y1={134} />
          <Dim x0={150} y0={68} x1={150} y1={101} />
          <Dim x0={150} y0={36} x1={150} y1={68} />
          {[
            [113, 134],
            [113, 101],
            [93, 68],
            [72, 36],
          ].map(([x, y]) => (
            <line key={y} x1={x} y1={y} x2="156" y2={y} className="ext" />
          ))}
          {[121, 88, 56].map((y) => (
            <text key={y} x="156" y={y}>
              wide
            </text>
          ))}
          <text className="sm" x="118" y="121">
            1
          </text>
          <text className="sm" x="98" y="88">
            2
          </text>
          <text className="sm" x="77" y="56">
            3
          </text>
          <text className="sm" x="4" y="12">
            chuck's face
          </text>
          <text className="sm" x="4" y="172">
            axis
          </text>
        </Frame>
        <figcaption>From the side. Step 1 is nearest the axis.</figcaption>
      </figure>
      <figure className="axis-pic">
        <Frame box="0 0 190 176" label="The chuck seen along the axis: four jaws, how thick one is, and how far its inner end is from the axis">
          <circle className="body" cx="92" cy="88" r="56" />
          <rect className="jaw" x="81" y="14" width="22" height="58" />
          <rect className="jaw" x="81" y="104" width="22" height="58" />
          <rect className="jaw" x="108" y="77" width="58" height="22" />
          <rect className="jaw" x="18" y="77" width="58" height="22" />
          <circle className="bar" cx="92" cy="88" r="16" />
          <line x1="10" y1="88" x2="176" y2="88" className="axis" />
          <line x1="92" y1="6" x2="92" y2="170" className="axis" />
          <Dim x0={81} y0={8} x1={103} y1={8} />
          <text x="108" y="12">
            thick
          </text>
          <Dim x0={92} y0={120} x1={108} y1={120} />
          <text x="112" y="124">
            from the axis
          </text>
        </Frame>
        <figcaption>Along the axis.</figcaption>
      </figure>
    </div>
  );
}

/** The circle a chuck and its jaws sweep as they turn. */
export function SweepPicture() {
  return (
    <div className="axis-pic small">
      <Frame box="0 0 120 120" label="The circle the chuck and its jaws sweep as they turn">
        <circle className="body" cx="60" cy="60" r="30" />
        <rect className="jaw" x="54" y="12" width="12" height="34" />
        <rect className="jaw" x="54" y="74" width="12" height="34" />
        <rect className="jaw" x="74" y="54" width="34" height="12" />
        <rect className="jaw" x="12" y="54" width="34" height="12" />
        <circle className="sweep" cx="60" cy="60" r="49" />
        <Dim x0={11} y0={60} x1={109} y1={60} />
      </Frame>
    </div>
  );
}

/** The spindle from the front: the housing, the collet under it, the tool. */
export function SpindlePicture() {
  return (
    <div className="axis-pic wide">
      <Frame box="0 0 330 160" label="The spindle from the front: the collet across, how far it is below the housing, and the housing left and right of the tool's middle">
        <rect className="housing" x="80" y="10" width="160" height="62" rx="3" />
        <path className="collet" d="M134 72h32l-4 40h-24z" />
        <rect className="collet" x="147" y="112" width="6" height="40" />
        <line x1="150" y1="4" x2="150" y2="156" className="ref" />
        <Dim x0={80} y0={38} x1={150} y1={38} />
        <Dim x0={150} y0={38} x1={240} y1={38} />
        <text x="100" y="32">
          left
        </text>
        <text x="182" y="32">
          right
        </text>
        <Dim x0={134} y0={124} x1={166} y1={124} />
        <line x1="134" y1="114" x2="134" y2="130" className="ext" />
        <line x1="166" y1="114" x2="166" y2="130" className="ext" />
        <text x="50" y="128">
          collet, across
        </text>
        <Dim x0={200} y0={72} x1={200} y1={112} />
        <line x1="164" y1="112" x2="206" y2="112" className="ext" />
        <text x="206" y="96">
          below the housing
        </text>
        <text className="sm" x="246" y="22">
          housing
        </text>
        <text className="sm" x="4" y="12">
          from the front
        </text>
      </Frame>
    </div>
  );
}

/** From the collet's flat bottom down to the axis, and the back seen from above. */
export function HeightPictures() {
  return (
    <div className="axis-duo">
      <figure className="axis-pic">
        <Frame box="0 0 160 176" label="Measured from the collet's flat bottom down to the axis, with Z fully up">
          <rect className="housing" x="40" y="8" width="80" height="44" rx="3" />
          <path className="collet" d="M64 52h32l-4 22H68z" />
          <rect className="collet" x="77" y="74" width="6" height="26" />
          <line x1="30" y1="74" x2="140" y2="74" className="ext" />
          <circle className="body" cx="80" cy="140" r="24" />
          <circle className="bar" cx="80" cy="140" r="10" />
          <line x1="22" y1="140" x2="150" y2="140" className="axis" />
          <Dim x0={136} y0={74} x1={136} y1={140} />
          <text className="sm" x="4" y="70">
            collet
          </text>
          <text className="sm" x="4" y="170">
            axis
          </text>
          <text className="sm" x="4" y="20">
            Z up
          </text>
        </Frame>
        <figcaption>Axis below the collet.</figcaption>
      </figure>
      <figure className="axis-pic">
        <Frame box="0 0 160 176" label="The machine from above: the back is a line across the bed behind the module, counted from the machine's back">
          <rect className="bed" x="10" y="18" width="140" height="140" rx="3" />
          <rect className="body" x="22" y="112" width="20" height="26" />
          <rect className="bar" x="42" y="120" width="70" height="10" />
          <rect className="body" x="112" y="114" width="16" height="22" />
          <line x1="14" y1="78" x2="146" y2="78" className="wall" />
          <circle className="collet" cx="76" cy="78" r="5" />
          <Dim x0={134} y0={18} x1={134} y1={78} />
          <text x="108" y="52">
            Y
          </text>
          <text className="sm" x="12" y="13">
            back, Y 0
          </text>
          <text className="sm" x="12" y="172">
            front
          </text>
          <text className="sm" x="16" y="72">
            the back
          </text>
        </Frame>
        <figcaption>From above.</figcaption>
      </figure>
    </div>
  );
}

/**
 * The bar's end seen from the tailstock: the front of the machine is on the left and the back on the right. At A90 a mark on the bar's
 * back side is on top.
 */
export function TurnPicture() {
  return (
    <div className="axis-pic turn">
      <Frame box="0 0 170 122" label="The bar's end seen from the tailstock, the front of the machine on the left and the back on the right: at A90 a mark on the back side comes to the top">
        <circle className="bar" cx="85" cy="70" r="28" />
        <circle className="mark" cx="113" cy="70" r="5" />
        <circle className="mark to" cx="85" cy="42" r="5" />
        <path className="dim" d="M121 70a36 36 0 0 0-36-36" />
        <path className="dimf" d="M85 34l8-4v8z" />
        <text className="sm" x="6" y="73">
          front
        </text>
        <text className="sm" x="164" y="73" textAnchor="end">
          back
        </text>
        <text x="85" y="74" textAnchor="middle">
          A90
        </text>
        <text className="sm" x="85" y="116" textAnchor="middle">
          seen from the tailstock
        </text>
      </Frame>
    </div>
  );
}
