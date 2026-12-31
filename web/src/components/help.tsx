// What the app explains on demand, in one place: each entry is what a "?"
// beside a field shows, a line or two with a small picture where a picture
// says more. A line that is always on screen reports something; what explains
// belongs here.

import type { ReactNode } from "react";

export interface HelpEntry {
  title: string;
  text: string;
  picture?: ReactNode;
  /** The picture over the words, each line of them on its own: for a picture too wide to stand beside them. */
  stacked?: boolean;
  /** A card of its own layout in place of the title and text: the picture over the full width, then this (cardTipPictures.tsx). */
  body?: ReactNode;
}

/** A picture's frame: 160 by 90, drawn with the colours of the page. */
function Frame(props: { children: ReactNode }) {
  return (
    <svg viewBox="0 0 160 90" aria-hidden="true">
      {props.children}
    </svg>
  );
}

/** A measure between two heights at `x`: a line with a tick at each end, and its name beside it, level with its middle. `onMaterial` where it lies on material, which is as light in the dark theme as in the light one. */
function Rise(props: { x: number; from: number; to: number; label?: string; left?: boolean; onMaterial?: boolean }) {
  const { x, from, to } = props;
  return (
    <>
      <path className={`help-dim${props.onMaterial ? " on-material" : ""}`} d={`M${x - 3} ${from}H${x + 3}M${x} ${from}V${to}M${x - 3} ${to}H${x + 3}`} />
      {props.label && (
        <text className={`help-text${props.onMaterial ? " on-material" : ""}`} x={props.left ? x - 7 : x + 7} y={(from + to) / 2} textAnchor={props.left ? "end" : "start"} dominantBaseline="central">
          {props.label}
        </text>
      )}
    </>
  );
}

/** A measure between two places at `y`: a line with a tick at each end, and its name over its middle, under it, or to its right. */
function Span(props: { y: number; from: number; to: number; label?: string; place?: "above" | "below" | "right"; onMaterial?: boolean }) {
  const { y, from, to, place = "above" } = props;
  const at =
    place === "right"
      ? ({ x: to + 7, y, dominantBaseline: "central" } as const)
      : place === "below"
        ? ({ x: (from + to) / 2, y: y + 7, textAnchor: "middle", dominantBaseline: "hanging" } as const)
        : ({ x: (from + to) / 2, y: y - 7, textAnchor: "middle" } as const);
  return (
    <>
      <path className={`help-dim${props.onMaterial ? " on-material" : ""}`} d={`M${from} ${y - 3}V${y + 3}M${from} ${y}H${to}M${to} ${y - 3}V${y + 3}`} />
      {props.label && (
        <text className={`help-text${props.onMaterial ? " on-material" : ""}`} {...at}>
          {props.label}
        </text>
      )}
    </>
  );
}

/** Words in a picture, centred on a point. */
function Word(props: { x: number; y: number; children: string; onMaterial?: boolean; anchor?: "start" | "middle" | "end" }) {
  return (
    <text className={`help-text${props.onMaterial ? " on-material" : ""}`} x={props.x} y={props.y} textAnchor={props.anchor ?? "middle"} dominantBaseline="central">
      {props.children}
    </text>
  );
}

/** From the side: the tool rises to the travel height, crosses over a clamp, and comes down. */
const TRAVEL = (
  <Frame>
    <rect className="help-stock" x="0" y="58" width="160" height="32" />
    <rect className="help-steel" x="68" y="44" width="22" height="14" rx="2" />
    <path className="help-level" d="M8 24H128" />
    <path className="help-path" d="M30 58V24H112V58" />
    <path className="help-dim" d="M133 24H139M136 24V58M133 58H139" />
    <text className="help-text" x="62" y="40">
      clamp
    </text>
  </Frame>
);

/** From the side, in a pocket half cut: fast down to the height above the material, then at the plunge feed. */
const PLUNGE = (
  <Frame>
    <path className="help-stock" d="M0 40H44V64H112V40H160V90H0Z" />
    <path className="help-level" d="M44 52H112" />
    <path className="help-path fast" d="M72 6V52" />
    <path className="help-path" d="M72 52V76" />
    <path className="help-dim" d="M119 52H125M122 52V64M119 64H125" />
    <text className="help-text" x="78" y="26">
      fast
    </text>
    <text className="help-text on-material" x="78" y="76">
      plunge feed
    </text>
  </Frame>
);

/** From the side: the tool goes down along its path at a slope, then back level. */
const RAMP = (
  <Frame>
    <rect className="help-stock" x="0" y="34" width="160" height="56" />
    <path className="help-path fast" d="M24 8V34" />
    <path className="help-path" d="M24 34L136 58H24" />
    <path className="help-dim" d="M70 34A46 46 0 0 1 69 43.6" />
    <text className="help-text" x="30" y="22">
      down along the path
    </text>
  </Frame>
);

/** In section: a thin layer left on the wall beside the tool. */
const FINISH = (
  <Frame>
    <path className="help-stock" d="M0 16H64V66H160V90H0Z" />
    <rect className="help-left" x="64" y="16" width="9" height="50" />
    <rect className="help-steel" x="73" y="0" width="26" height="66" />
    <text className="help-text" x="104" y="34">
      left on
    </text>
    <text className="help-text" x="104" y="46">
      the wall
    </text>
  </Frame>
);

/** In section through an inward corner of an insert in its pocket, face down: cut to the pocket's wall a little past its depth, and left round above that. */
const SHARP = (
  <Frame>
    <path className="help-stock" d="M0 80H96V52H160V90H0Z" />
    <path className="help-plug" d="M0 6H118V44H93V80H0Z" />
    <path className="help-dim" d="M123 44H129M126 44V52" />
    <text className="help-text" x="133" y="50">
      extra
    </text>
    <text className="help-text" x="123" y="26">
      round
    </text>
    <text className="help-text on-material" x="100" y="70">
      sharp
    </text>
  </Frame>
);

/** The tabs' three numbers: from above, a cut round a part with bridges across it, one's width and the spacing of two; from the side, the bridge left at the bottom of the cut, and its thickness. */
const TABS = (
  <span className="help-pictures">
    <Frame>
      <rect className="help-stock" x="0" y="0" width="160" height="90" />
      <rect className="help-cut wide" x="20" y="26" width="120" height="50" rx="8" />
      <path className="help-bridge" d="M50 26H60M100 26H110M50 76H60M100 76H110" />
      <Span y={13} from={50} to={60} label="width" place="right" onMaterial />
      <Span y={42} from={55} to={105} label="spacing" place="below" onMaterial />
      <Word x={80} y={66} onMaterial>
        from above
      </Word>
    </Frame>
    <Frame>
      <path className="help-stock" d="M0 30H68V58H92V30H160V70H0Z" />
      <rect className="help-steel" x="68" y="0" width="24" height="58" />
      <Rise x={101} from={58} to={70} label="thickness" onMaterial />
      <Word x={6} y={81} anchor="start">
        from the side
      </Word>
    </Frame>
  </span>
);

/**
 * From above, what lies beyond an inlay's shapes: the blank they are carved
 * into or the board they are cut from, that far beyond their box on every
 * side; or, for a plug cut out of a larger board, the board left beyond the cut.
 */
function beyond(which: "blank" | "board" | "border") {
  if (which === "border")
    return (
      <Frame>
        <rect className="help-stock" x="2" y="2" width="156" height="86" />
        <rect className="help-cut" x="24" y="24" width="112" height="42" rx="2" />
        <circle className="help-plug" cx="64" cy="47" r="10" />
        <rect className="help-plug" x="84" y="37" width="30" height="20" rx="3" />
        <Span y={45} from={138} to={158} onMaterial />
        <Rise x={80} from={68} to={88} onMaterial />
        <Word x={8} y={11} anchor="start" onMaterial>
          board
        </Word>
        <Word x={30} y={32} anchor="start" onMaterial>
          plug
        </Word>
      </Frame>
    );
  return (
    <Frame>
      <rect className="help-stock" x="21" y="8" width="117" height="74" />
      <rect className="help-box" x="43" y="30" width="73" height="30" />
      <circle className="help-plug" cx="58" cy="45" r="15" />
      <rect className="help-plug" x="86" y="32" width="30" height="26" rx="4" />
      <Span y={45} from={116} to={138} onMaterial />
      <Rise x={79.5} from={60} to={82} onMaterial />
      <Word x={26} y={16} anchor="start" onMaterial>
        {which}
      </Word>
    </Frame>
  );
}

/** In section, a part inside its stock: the material above it shaded, and one pocket measured from its own top to its own floor. */
const PART_DEPTHS = (
  <Frame>
    <path className="help-cleared" d="M16 12H144V64H122V38H98V54H46V26H16Z" />
    <path className="help-stock" d="M16 80V26H46V54H98V38H122V64H144V80Z" />
    <rect className="help-level" x="16" y="12" width="128" height="68" />
    <Rise x={82} from={26} to={54} label="depth" left />
    <Word x={72} y={68} onMaterial>
      the part
    </Word>
    <Word x={20} y={19} anchor="start">
      stock
    </Word>
  </Frame>
);

/** In section, a part standing in its stock with a ring cleared beside it, the tool in the ring and the ring's width measured. */
const CLEAR_ROUND = (
  <Frame>
    <path className="help-stock rest" d="M0 26H34V62H126V26H160V84H0Z" />
    <path className="help-stock" d="M54 26H106V84H54Z" />
    <rect className="help-steel" x="108" y="0" width="16" height="62" />
    <Span y={16} from={34} to={54} label="this far" />
    <Word x={80} y={56} onMaterial>
      the part
    </Word>
  </Frame>
);

/**
 * In section, a V-carved plug in its pocket, relieved at its point: the face
 * as it is judged, a little below the surface where sanding takes it, or the
 * line the relief stays below.
 */
function face(which: "sanded" | "relief") {
  const y = which === "sanded" ? 41 : 58;
  return (
    <Frame>
      <path className="help-stock" d="M4 34H48L80 84L112 34H156V90H4Z" />
      <path className="help-plug" d="M18 8H142V28H116L89 70H71L44 28H18Z" />
      <circle className="help-glue" cx="80" cy="77" r="3" />
      {which === "sanded" && <rect className="help-cleared strong" x="4" y="34" width="152" height="7" />}
      <path className="help-level hot on-material" d={`M4 ${y}H156`} />
      <Rise x={144} from={34} to={y} onMaterial />
      <Word x={10} y={which === "sanded" ? 52 : 68} anchor="start" onMaterial>
        {which === "sanded" ? "sanded" : "relief"}
      </Word>
    </Frame>
  );
}

/** In section, a tool one pass deep in the material, the pass's depth measured. */
const STEPDOWN = (
  <Frame>
    <path className="help-stock" d="M0 28H62V50H160V90H0Z" />
    <rect className="help-steel" x="62" y="0" width="26" height="50" />
    <path className="help-level" d="M88 28H160" />
    <Rise x={99} from={28} to={50} label="stepdown" />
  </Frame>
);

/** From above, two passes side by side in an area being cleared, the distance between them measured. */
const STEPOVER = (
  <Frame>
    <rect className="help-stock" x="0" y="0" width="160" height="90" />
    <rect className="help-floor" x="14" y="22" width="132" height="46" rx="14" />
    <path className="help-path on-material" d="M28 36H132M28 54H116" />
    <circle className="help-steel" cx="116" cy="54" r="13" />
    <Rise x={40} from={36} to={54} label="stepover" onMaterial />
  </Frame>
);

/** In section, a V-bit clearing a flat floor: only its tip cuts, so each pass leaves a narrow groove and a ridge stands between two of them. */
const STEPOVER_V = (
  <Frame>
    <path className="help-stock" d="M0 49L7 56H13L25 44L37 56H43L55 44L67 56H73L85 44L97 56H103L115 44L127 56H133L145 44L157 56H160V90H0Z" />
    <path className="help-steel" d="M11 0L67 56H73L129 0Z" />
    <Span y={70} from={70} to={100} label="stepover" place="below" onMaterial />
    <Rise x={115} from={44} to={56} onMaterial />
    <path className="help-dim" d="M122 48L136 34" />
    <Word x={140} y={28}>
      ridge
    </Word>
  </Frame>
);

/** The ruler of a cutting row: five stops from gentle to aggressive, the default one drawn tall, and the row's own cut marked above. */
const HOW_HARD = (
  <Frame>
    <path className="help-dim" d="M20 46H140M20 40V52M80 40V52M110 40V52M140 40V52M50 34V56" />
    <path className="help-steel" d="M96 28L102 38H90Z" />
    <Word x={96} y={20}>
      this row
    </Word>
    <Word x={6} y={68} anchor="start">
      gentle
    </Word>
    <Word x={156} y={68} anchor="end">
      aggressive
    </Word>
    <Word x={50} y={24}>
      default
    </Word>
  </Frame>
);

/** From the side, an end mill: its shank, the body below it down to the tip, and the part of the body that has flutes. */
const SHOULDER = (
  <Frame>
    <rect className="help-steel" x="62" y="0" width="36" height="26" />
    <rect className="help-steel" x="70" y="26" width="20" height="58" />
    <path className="help-flute" d="M70 52H90M70 62L90 56M70 70L90 64M70 78L90 72M70 84L90 80" />
    <Rise x={58} from={26} to={84} label="shoulder" left />
    <Rise x={102} from={52} to={84} label="flutes" />
    <Word x={105} y={13} anchor="start">
      shank
    </Word>
  </Frame>
);

/** In section, a narrow ridge of the plug: filling its pocket to the bottom, and cut back to leave room for glue. */
const RELIEF = (
  <Frame>
    <path className="help-stock" d="M2 34H16L40 76L64 34H78V88H2Z" />
    <path className="help-plug" d="M8 18H72V34H62L40 76L18 34H8Z" />
    <text className="help-text" x="40" y="11" textAnchor="middle">
      without
    </text>
    <g transform="translate(80 0)">
      <path className="help-stock" d="M2 34H16L40 76L64 34H78V88H2Z" />
      <path className="help-plug" d="M8 14H72V34H64L46 64H34L16 34H8Z" />
      <circle className="help-glue" cx="40" cy="69" r="3" />
      <text className="help-text" x="40" y="9" textAnchor="middle">
        relieved
      </text>
    </g>
  </Frame>
);

/** In section: the floor a V-bit's tip leaves, with a ridge between each pass and the next. */
const RIDGES = (
  <Frame>
    <path className="help-stock" d="M0 50Q20 62 40 50Q60 62 80 50Q100 62 120 50Q140 62 160 50V90H0Z" />
    <path className="help-steel" d="M28 0L58 54H62L92 0Z" />
    <path className="help-dim" d="M97 50H109M103 50V56M97 56H109" />
    <text className="help-text" x="114" y="44">
      ridge
    </text>
  </Frame>
);

/** How far in from the wall each pass of a 45° chamfer reaches at the surface: what the core plans for a 2.5 mm bevel on a 0.5 mm stepdown, drawn 24 to the mm. */
const PASS_REACH = [7, 19, 28, 34, 40, 45, 49, 53, 57, 60];

/** In section: the material a chamfer's passes take, each a band; deep at first, thinner as the bevel widens. */
const PASSES = (
  <Frame>
    <path className="help-stock" d="M0 22H52L112 82V90H0Z" />
    {PASS_REACH.map((u, k) => {
      const v = k === 0 ? 0 : PASS_REACH[k - 1];
      return <path key={u} className={`help-band${k % 2 ? " alt" : ""}`} d={`M${112 - u} 22L112 ${22 + u}V${22 + v}L${112 - v} 22Z`} />;
    })}
    <path className="help-level" d="M112 22V90" />
    <text className="help-text" x="117" y="34">
      first
    </text>
    <text className="help-text" x="117" y="80">
      last
    </text>
  </Frame>
);

/** In section: a pocket already cut, and the contour's cut going on down from its floor. */
const START = (
  <Frame>
    <path className="help-stock" d="M0 16H30V46H84V90H110V46H130V16H160V90H0Z" />
    <rect className="help-steel" x="84" y="0" width="26" height="72" />
    <path className="help-level" d="M30 46H130" />
    <path className="help-dim" d="M137 16H143M140 16V46M137 46H143" />
    <text className="help-text" x="36" y="34">
      gone already
    </text>
  </Frame>
);

/** In section, a facing over a glued-in plug: its start measured up from the stock's surface to the plug's top, its depth down from the surface to where it ends. */
const FACING_SPAN = (
  <Frame>
    <path className="help-stock" d="M0 46H160V90H0Z" />
    <rect className="help-cleared" x="46" y="22" width="66" height="36" />
    <rect className="help-plug" x="56" y="22" width="40" height="24" />
    <path className="help-level" d="M0 46H160" />
    <path className="help-level" d="M112 22H126" />
    <path className="help-level hot on-material" d="M46 58H126" />
    <Rise x={122} from={22} to={46} label="start" />
    <Rise x={122} from={46} to={58} label="depth" onMaterial />
    <text className="help-text" x="4" y="41">
      surface
    </text>
  </Frame>
);

/** In section: a pocket already cut, and the edge of a deeper opening in its floor bevelled. */
const EDGE_START = (
  <Frame>
    <path className="help-stock" d="M0 16H30V46H74L84 56V90H110V56L120 46H130V16H160V90H0Z" />
    <path className="help-steel" d="M64 0H84V36L74 50L64 36Z" />
    <path className="help-level" d="M30 46H130" />
    <path className="help-dim" d="M137 16H143M140 16V46M137 46H143" />
    <text className="help-text" x="36" y="34">
      gone already
    </text>
  </Frame>
);

/** Seen from above, a square with a hole offset both ways: outwards its outline grows and its hole shrinks, inwards the other way. */
const OFFSET = (
  <Frame>
    <path className="help-stock" fillRule="evenodd" d="M14 18h48v48H14zM30 34v16h16V34z" />
    <rect className="help-path" x="8" y="12" width="60" height="60" rx="6" />
    <rect className="help-path" x="36" y="40" width="4" height="4" />
    <path className="help-stock" fillRule="evenodd" d="M98 18h48v48H98zM114 34v16h16V34z" />
    <rect className="help-path" x="104" y="24" width="36" height="36" />
    <rect className="help-path" x="108" y="28" width="28" height="28" rx="6" />
    <text className="help-text" x="16" y="86">
      outwards
    </text>
    <text className="help-text" x="102" y="86">
      inwards
    </text>
  </Frame>
);

/** From above, a pocket cleared by a small tool: off, its rings over all of it; on, only the four corners that the larger tool left (marked), where it goes. */
const POCKET_REST = (
  <span className="help-pictures">
    <Frame>
      <rect className="help-stock" x="0" y="0" width="160" height="90" />
      <rect className="help-floor" x="20" y="8" width="120" height="60" />
      <path className="help-path on-material" d="M24 12H136V64H24ZM32 20H128V56H32ZM40 28H120V48H40ZM48 38H112" />
      <Word x={80} y={79} onMaterial>
        off: the whole pocket
      </Word>
    </Frame>
    <Frame>
      <rect className="help-stock" x="0" y="0" width="160" height="90" />
      <rect className="help-floor" x="20" y="8" width="120" height="60" />
      <path className="help-left" d="M20 8h18a18 18 0 0 0-18 18zM140 8v18a18 18 0 0 0-18-18zM20 68v-18a18 18 0 0 0 18 18zM140 68h-18a18 18 0 0 0 18-18z" />
      <path className="help-path on-material" d="M24 24V12H36M124 12H136V24M24 52V64H36M124 64H136V52" />
      <Word x={80} y={79} onMaterial>
        on: the corners left
      </Word>
    </Frame>
  </span>
);

/** From the side, as the ramp angle's picture is: off, the tool goes down back and forth along a short line; on, down round a circle, turn after turn. */
const HELIX = (
  <span className="help-pictures">
    <Frame>
      <rect className="help-stock" x="0" y="34" width="160" height="56" />
      <path className="help-path fast" d="M36 8V34" />
      <path className="help-path on-material" d="M36 34L124 42L36 50L124 58L36 66" />
      <text className="help-text" x="44" y="22">
        off: back and forth
      </text>
    </Frame>
    <Frame>
      <rect className="help-stock" x="0" y="34" width="160" height="56" />
      <path className="help-path fast" d="M56 8V34" />
      <path className="help-path on-material" d="M56 34A24 6 0 0 0 104 38A24 6 0 0 0 56 42A24 6 0 0 0 104 46A24 6 0 0 0 56 50A24 6 0 0 0 104 54A24 6 0 0 0 56 58A24 6 0 0 0 104 62A24 6 0 0 0 56 66" />
      <text className="help-text" x="64" y="22">
        on: round a circle
      </text>
    </Frame>
  </span>
);

export const HELP = {
  // Clearances and tabs: keyed as the setup's own fields are.
  safeHeight: { title: "Travel height", text: "How high above the stock the tool moves between cuts. Raise it to clear clamps.", picture: TRAVEL },
  plungeClearance: { title: "Plunge from", text: "The tool drops fast to this height above material already cut, then goes down at the plunge feed.", picture: PLUNGE },
  rampAngle: {
    title: "Ramp angle",
    text: "An end mill goes down into the material along its path at this slope. 0 plunges straight down. V-bits and corner-rounding bits are not affected. With Ramp angle by material on, this is the angle for a material that has none of its own: in a project made before the built-in angles, that includes a built-in material with none of yours.",
    picture: RAMP,
  },
  rampByMaterial: { title: "Ramp angle by material", text: "Each file ramps at the angle set for the material it cuts, under Settings, Materials. Each material has a built-in angle until you give it one: hardwood, softwood, plastic and epoxy tooling 5°, bakelite 4°, PCB, carbon fibre and synthetic stone 3°, aluminium, brass and copper 2°, titanium 1°. Off, every file ramps at the ramp angle." },
  helix: { title: "Helix where there is room", text: "An end mill that goes down into an area it clears goes down round a circle, at the ramp angle, without turning back. Where the circle does not fit, it ramps along a line as before, and the file's notes say in how many places. Contours are not touched.", picture: HELIX },
  materialRampAngle: { title: "Ramp angle", text: "How steeply an end mill goes down into this material, in degrees from level, 0 to 45. The grey number is the built-in angle: a number you type replaces it, and blank brings it back. A material of your own has none until you give it one, and then the setup's own ramp angle is used. Projects made before the built-in angles keep ramping at the setup's angle." },
  finishAllowance: { title: "Left for a finishing pass", text: "Left on walls and edges while cutting down, and taken off at the end: in one light pass, or a stepdown at a time where it is more than a tenth of the tool's width. 0 for none.", picture: FINISH },
  finishRidge: { title: "Ridge height", text: "How high a ridge may stand between two passes of the ball. Lower is smoother and takes longer." },
  finishStepover: { title: "Stepover", text: "How far apart the passes lie, seen from above. It follows from the ridge and the ball; on slopes they lie closer." },
  finishEverything: { title: "Flat floors and upright walls too", text: "Goes over everything inside the shapes. Off, flat floors and upright walls are left to the end mill." },
  throughCut: { title: "Cut past the bottom", text: "How far into the spoilboard the tool goes where a cut goes right through." },
  cutOutBorder: { title: "Board around a cut-out plug", text: "Left on every side, beyond the cut.", picture: beyond("border") },
  insertFitExtra: {
    title: "Sharp corners: extra depth",
    text: "The long end mill that cuts these inserts out leaves their inward corners too round for the pocket. The short end mills sharpen them from the face down to the pocket's depth plus this much. Further up the corners stay round, above the surface.",
    picture: SHARP,
  },
  tabs: {
    title: "Tabs",
    text: "Bridges of material that hold a part to the stock until you cut it free. None: no tabs. Evenly: one about every spacing on each outline, at least three where there is room and two or none where there is less; on a free edge a tab moves to just past its end. By hand: only the tabs you place; an outline with none has none. A tab is never thicker than half the stock. The width is the narrowest, mid-cut: at the walls a tab is wider by the tool's diameter.",
    picture: TABS,
  },

  // The depths, gaps and blank of an inlay, and a chamfer's bevel: named in fieldLabels.ts.
  engagement: { title: "Plug goes in by", text: "How deep the plug goes into the pocket." },
  glueGap: { title: "Glue gap", text: "Room left under the plug at the bottom of the pocket, for glue." },
  sawGap: { title: "Gap for the saw", text: "Space left between the surface and the plug's backer once the plug is glued in: where the saw goes to cut the backer off." },
  allowance: { title: "Gap all round", text: "The gap all round between insert and pocket: half comes off the insert, half is added to the pocket." },
  plugBoard: { title: "Plug board thickness", text: "The board the plug is cut from. Thicker than the pocket depth plus the gap for the saw, so that a backer is left." },
  insertThickness: { title: "Insert thickness", text: "The insert is cut right through a board this thick." },
  plugThickness: { title: "Blank thickness", text: "The thickness of the blank the plug is carved into. Thicker than how far the plug goes in plus the gap for the saw, so that a backer is left." },
  boardMargin: { title: "Board beyond the shapes", text: "The insert board is the shapes' outer size plus this much on every side.", picture: beyond("board") },
  blankMargin: { title: "Blank beyond the shapes", text: "The blank is the shapes' outer size plus this much on every side.", picture: beyond("blank") },
  facingMargin: { title: "Face beyond the shapes", text: "How far past the box round its shapes the facing reaches, on every side." },
  tipClearance: { title: "Tip clearance", text: "How far out from the edge the V-bit's tip runs. More takes the bit deeper, so it cuts higher up its flutes, and needs more room beside the edge." },
  bevelWidth: { title: "Bevel width", text: "The width of the bevel seen from above." },
  plainWidth: {
    title: "Width for plain edges",
    text: "How wide this chamfer bevels the part's plain edges, its sharp rims, seen from above: each one that has no width of its own typed in its row. A corner-rounding bit rounds them to its radius instead.",
  },
  pocketRest: {
    title: "Only what is left",
    text: "The tool goes only where material still stands when the list gets to this step: what the steps above left. Change a step above and it is worked out again. A skin of material a few tenths of a millimetre thin along a wall is not seen; the file says how thin.",
    picture: POCKET_REST,
  },

  // A V-carve inlay.
  relief: {
    title: "Relieving the plug",
    text: "Where a shape is narrow, and into every corner, the plug comes to a point that fills the pocket to the bottom: no room for glue, and the point holds the plug up. Relieving cuts those points back by the glue gap.",
    picture: RELIEF,
  },
  floorRidge: { title: "Ridges on the floor", text: "Between the V-bit's passes on a flat floor. Lower is smoother and takes longer.", picture: RIDGES },
  reliefKeep: { title: "Keep relief below the face", text: "Lower relieves more of a narrow ridge, and may show after sanding.", picture: face("relief") },
  trimDepth: { title: "Sanded off after glue-up", text: "About what you sand off once the plug is in. The fit check judges the face this far below the surface.", picture: face("sanded") },

  // Other operations, and steps done by hand.
  chamferPasses: {
    title: "Passes",
    text: "No pass goes deeper than the cutting row's stepdown, or takes more material than a full groove that deep: the cut the row is set for. The edge widens as it deepens, so the passes get shallower going down. A bevel wider than the bit's flank is cut in layers from the top, stepping out to the edge. A deeper stepdown in the row gives fewer passes.",
    picture: PASSES,
  },
  contourStart: {
    title: "Start depth",
    text: "Where the cut begins, below the surface: the first pass goes down from here, and nothing is cut above it. For a cut on the floor of a pocket, or one that goes on where another stopped. The material above must be gone where the tool runs. 0 starts at the surface.",
    picture: START,
  },
  pocketStart: {
    title: "Start depth",
    text: "Where the clearing begins, below the surface: the first pass goes down from here, and nothing is cut above it. For a deeper pocket in the floor of another, or one that goes on where another stopped. The material above must be gone over the shapes. 0 starts at the surface.",
    picture: START,
  },
  drillStart: {
    title: "Start depth",
    text: "Where the holes begin, below the surface: the drill comes down fast to here, and the depth is still measured from the surface. For holes in the floor of a pocket. The material above must be gone over each hole. 0 starts at the surface.",
    picture: START,
  },
  threadStart: {
    title: "Start depth",
    text: "Where the holes begin, below the surface: the tool comes down fast to here. For holes in the floor of a pocket. The material above must be gone over each hole. 0 starts at the surface.",
    picture: START,
  },
  threadHole: {
    title: "Drilled hole",
    text: "How wide the hole was drilled. Left alone it is the thread's usual drill. A narrower hole leaves more to cut, a wider one a shallower thread.",
  },
  threadHolesThere: {
    title: "The holes are already there",
    text: "For holes made outside the app: the stock is not asked for them, and the file's notes say to make sure each is there. Off: the holes are looked for in the stock, and a step before must have drilled them.",
  },
  threadLooser: {
    title: "Looser by",
    text: "Added to the thread's width to tune the fit: the last pass goes out by half of it. Cut one thread, try a screw in it, and set what it wants.",
  },
  threadSpring: {
    title: "Last pass twice",
    text: "The last pass is run again at the same width, to cut what a cutter that bent away from the wall left. It costs seconds.",
  },
  threadPasses: {
    title: "Passes",
    text: "How many passes go round the hole, each taking the same area of the groove, so the first is the deepest. Empty takes the number of the tool's row.",
  },
  drillPause: {
    title: "Wait between pecks",
    text: "After each lift out of the hole the tool waits this long before it goes back down, in whole seconds, with the spindle running. Chips fall off a small drill meanwhile, and lubricant runs back into the hole. 0 for no wait.",
  },
  chamferStart: {
    title: "Edge depth",
    text: "How deep the edge lies below the surface, as the edge of an opening in the floor of a pocket: the bevel is cut as it would be at the top, that much lower. The material above it must be gone on both sides of the edge. 0 for the top edge of the stock.",
    picture: EDGE_START,
  },
  facingStart: {
    title: "Start above the surface",
    text: "Where the first pass begins, measured from the stock's surface. Above 0: on material standing on the surface, such as a glued-in plug. Under 0: below the surface, where the material above is already gone. 0: at the surface.",
    picture: FACING_SPAN,
  },
  inlayStart: {
    title: "Start depth",
    text: "How deep the surface the pocket is cut into lies, such as the floor of an earlier pocket or facing: the pocket is cut as it would be at the top, that much lower, and the plug or insert is cut as before. The material above must be gone over the plug's blank, or over loose inserts. 0 for the stock's surface.",
    picture: START,
  },
  fromModel: {
    title: "Depths from the part",
    text: "Alike shapes, or levels of the part's outline, share a row: each is cut from From down to To, as the part has them. The part's number is grey, one typed has a blue frame, and Part's gives it back. A From lower than the surface leaves material above the cut; a To short of the part's floor leaves material on it, and at or past the stock's thickness cuts right through; for a hole ending in a point it is where the point ends. The side view under the drawing cuts across the picked row to scale, with the first bit: drag its From and To lines, or move them with the arrow keys. A width typed in a chamfer's row bevels that edge as wide; wider than the part's is asked for, not a cut into the part. A Pocket on the outline clears all the material above the part, level by level, or only the levels picked, and never below its surface. A shape inside another starts on that one's floor, so cut the one round it first, in this step or an earlier one. When the part is moved, turned or lifted, its depths go with it; a depth typed stays as typed. The X at the end of a row takes its shapes, or its levels, out; \"+ N alike\" picks the part's other shapes like it. In the drawing and in 3D, a shape the open step cannot cut lets the pointer through to what lies under it.",
    picture: PART_DEPTHS,
  },
  toModelChoice: {
    title: "How the pocket clears",
    text: "Its flat levels: the pocket clears the part's flat levels, or the ones you pick. Down to the part: it clears all the material above the part, level by level, slopes and curves too, as stairs. Held to slopes (hatched in the drawing) without the outline, it clears only over them and up to the bit's width beside. A slope is cut down to the part only. It never cuts through the stock.",
  },
  toModelLeave: {
    title: "Leave on the part",
    text: "Material left on the part, above it and beside its walls, for a finishing step later. 0 clears right down to the part.",
  },
  toModelStart: {
    title: "Start at",
    text: "How far below the stock's surface the levels begin. The material above it is taken to be gone already. 0 for the surface.",
  },
  toModelDeepest: {
    title: "No deeper than",
    text: "The deepest level, mm below the stock's surface, though the part goes deeper. More than where it starts. Empty: as deep as the part goes.",
  },
  margin: {
    title: "Clear round the part",
    text: "A ring round the part's outline, cleared down to the part's lowest level open to the side, or with some levels picked, beside those of them open to the side, down to the lowest, so that the tool runs on past the open edges. At least the tool's radius. 0 keeps the tool within the outline, as where another part or a clamp lies beside it.",
    picture: CLEAR_ROUND,
  },
  facingDepth: { title: "Depth below the surface", text: "How far under the stock's surface the facing goes. A new facing over a part starts with the depth of the part's top. Under 0, it stops that far above the surface and leaves the material proud.", picture: FACING_SPAN },
  facingStopPast: {
    title: "Past by",
    text: "How far past the edge of the area the tool's centre goes, more than 0 and at most 50 mm. The tool cuts this and its own radius beyond the area: with a 6 mm tool and 1 mm, 4 mm. For a clean edge all round, where the material beyond may be cut.",
  },
  byHand: { title: "A step done by hand", text: "Its place in the list is what counts: the steps below it find the stock as this one leaves it. Drag it in the list to move it." },
  turnDepths: { title: "Depths after a turn", text: "Z0 is on the top face, so a cut after the turn is as deep as the project's thickness says. A blank that is thicker or thinner moves it by the difference." },

  // A tool's sheet.
  stepover: { title: "Stepover", text: "How far apart the passes lie where the tool clears an area. Less cuts lighter, leaves a smoother floor and takes longer.", picture: STEPOVER },
  stepdown: { title: "Stepdown", text: "How deep each pass goes. A deeper cut is made in several passes of this depth.", picture: STEPDOWN },
  shoulder: { title: "Shoulder", text: "From the tip to where the body widens to the shank. Left blank, it is the flute length.", picture: SHOULDER },
  stepoverV: {
    title: "Stepover of a V-bit",
    text: 'How far apart its passes lie on a flat floor, where only the tip cuts. Wider leaves higher ridges between the passes. An inlay brings the passes closer where it must, to keep the ridges under its "Ridges on the floor, at most".',
    picture: STEPOVER_V,
  },
  howHard: {
    title: "How hard",
    text: "Where the row's cut sits among the feeds model's five stops, from gentle to aggressive, by what it removes in one turn of the spindle. The tall tick is the default stop, where its suggestions start.",
    picture: HOW_HARD,
  },
  rowFor: {
    title: "For",
    text: 'The material a row is for, and the kind of cut. Each material has one plain row, "any cut", safe for every cut. A further row can be kept for one profile, such as a finishing pass. Profiles are made under Settings.',
  },
  stockAndSource: {
    title: "Stock and source",
    text: "Yours alone. A project keeps its own copy of the tools it uses, and that copy leaves out the count, the price, the source and the logs.",
  },
  toolNumber: { title: "Number", text: "The tool's number in the libraries written for other programs. A project numbers its tools itself." },
  toolGoesTo: {
    title: "Goes to",
    text: "Which of the Makera apps' libraries the tool is written into. Untick both for a tool the apps have built in: it then goes to Fusion 360 only.",
  },
  toolsYouOwn: {
    title: "The tools you own",
    text: "Every cut is made with one of your tools, at the speeds you give it for the material. A flat inlay needs an end mill. A V-carve inlay needs a V-bit, and an end mill saves it time.",
  },

  // Settings: the columns of the materials and profiles.
  materialKey: { title: "Key", text: "What files call the material. It never changes, also when the material is renamed." },
  materialMakera: { title: "Makera material", text: "The material of the Makera app that this one is written as. A material with none beside it is left out of the libraries written for that app." },
  materialFeedsAs: {
    title: "Suggest feeds as for",
    text: "Which material the feeds model takes it for, so that a tool's sheet can suggest starting values and place its rows. It changes nothing else.",
  },
  
  offset: {
    title: "Offset",
    text: "New shapes this far outside or inside the selected ones, on the layer drawn on. The originals stay. Outwards the outline grows and holes shrink; inwards the outline shrinks and holes grow. Corners it moves away from come out round. A shape too thin for the distance inwards leaves nothing.",
    picture: OFFSET,
  },
  profileStart: { title: "Suggested feeds start at", text: "The level the suggestion on a tool's sheet begins at for this profile's rows. It changes no row and no file." },
  profileCut: { title: "Cut", text: "How this profile's rows are cut, which shapes what is suggested for them. It changes no row and no file." },
  
  // Settings and the bar on the 4th axis: what a short line beside a field leaves out.
  axisHousingSides: { title: "Housing, from the tool's middle", text: "How far it reaches to each side. Not typed: 35 and 45, or half of Housing width under Collet." },
  axisBack: { title: "The back", text: "The tool goes there before each change of tool." },
  colletHousing: { title: "Housing above the collet", text: "Empty: as wide as the collet on the bed. On the 4th axis the two sides typed there count first, then half of this, then the Carvera Air's." },
  jawReadings: { title: "Where the caliper is held", text: "Across two opposite jaws, at each place the picture shows.\nA little less is usual: the grips are hollow. More: the jaws stand out further than the app counts. Check the jaw's sizes in the machine's settings.", stacked: true },
  barBetween: { title: "Between the jaws", text: "From one chuck's jaw tips to the other's. What the chucks hold is not counted." },

  // A lathe profile and a parting off.
  turnStretch: { title: "The stretch cut", text: "Measured from the part's end by the chuck. Empty: the part's own end. Drag the handles, or type." },
  turnAllowance: { title: "Left for the finish", text: "What the roughing leaves for the last pass, on radii and on shoulders." },
  turnRidge: { title: "Ridge on slopes", text: "The most the finish leaves standing on a cone or a dome. Lower is smoother and takes longer." },
  grooveRidge: { title: "Ridge between passes", text: "The most that may stand between ways side by side. Lower is smoother and takes longer." },
  barStarts: { title: "Starts", text: "How many grooves run side by side. With two, the thread goes two pitches along the bar in one turn." },
  barThinner: { title: "Thinner by", text: "Cuts the thread this much thinner across. Try it first at 0; a nut that binds wants a little more." },
  barRidge: { title: "Ridge between passes", text: "The most that may stand between passes side by side in the groove. Lower is smoother and takes longer." },
  grooveTwice: { title: "Last pass twice", text: "The last pass of each way is run again, to cut what a mill that bent away left." },
  partNeck: { title: "Neck across", text: "How thick the bar is left at the part's end. 0 cuts right through; by the chuck only where the far end holds the part. At the far end, -1 to 0 cuts that far past the middle." },
} satisfies Record<string, HelpEntry>;

export type HelpTopic = keyof typeof HELP;
