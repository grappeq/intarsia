// The pictures over the words of a part row's "?" (model/cardTips.ts), and the card that holds both. Fixed drawings, not the
// user's part; the numbers on them are the row's own. A picture is 280 by 130 and hidden from a screen reader: the words say it all.

import type { ReactNode } from "react";
import type { CardTip, PictureName } from "../model/cardTips";
import type { Figures } from "../model/cardGroups";
import type { HelpEntry } from "./help";
import "./cardTips.css";

/** Words in a picture. `look`: "on" lies on material, which is light in both themes, "hot" names what the picture is about. */
function T(props: { x: number; y: number; look?: "on" | "hot"; anchor?: "start" | "middle" | "end"; children: ReactNode }) {
  return (
    <text x={props.x} y={props.y} className={props.look} textAnchor={props.anchor ?? "middle"}>
      {props.children}
    </text>
  );
}

/** The bit, from the side, its end at (x, y). */
const bit = (x: number, y: number, h = 46) => <rect className="B" x={x - 8} y={y - h} width={16} height={h} />;

/** A measure between two heights at `x`, a tick at each end. */
const rise = (x: number, a: number, b: number) => <path className="D" d={`M${x - 5} ${a}H${x + 5}M${x} ${a}V${b}M${x - 5} ${b}H${x + 5}`} />;

/** A cross over what cannot be done. */
const cross = (x: number, y: number) => <path className="X" d={`M${x - 10} ${y}l20 14M${x + 10} ${y}l-20 14`} />;

/** The material from above with an outline cut into it, and the part left in the middle. */
const fromAbove = (inside: ReactNode) => (
  <>
    <rect className="S" x={1} y={1} width={278} height={128} />
    <rect className="G" x={50} y={24} width={180} height={82} rx={8} />
    {inside}
  </>
);

const STAIRS = "M40 44H80V57.6H120V71.2H160V84.8H200V98.4H240V112Z";

const PICTURES: Record<PictureName, (f: Figures) => ReactNode> = {
  "hole-under": () => (
    <>
      <path className="P" d="M40 58H240V112H156V80H124V112H40Z" />
      <path className="H" d="M124 112V80H156V112Z" />
      {bit(140, 54, 50)}
      {cross(140, 60)}
      <T x={168} y={30} anchor="start">bit</T>
      <T x={140} y={126} look="hot">hole</T>
    </>
  ),
  "hole-closed": () => (
    <>
      <rect className="P" x={40} y={58} width={200} height={54} />
      <rect className="H" x={122} y={74} width={36} height={22} />
      {bit(140, 54, 50)}
      <path className="K" d="M170 85H190" />
      <T x={194} y={90} look="hot" anchor="start">hole</T>
    </>
  ),
  "hole-covered": () => (
    <>
      <path className="P" d="M40 112V44H146V60H120V84H122V112ZM158 112V84H240V112Z" />
      <path className="H" d="M122 84H158V112H122Z" />
      <path className="P" d="M40 44H146V60H40Z" />
      {bit(152, 40, 36)}
      <T x={90} y={36}>in the way</T>
      <T x={140} y={126} look="hot">hole</T>
    </>
  ),
  "hole-slant": () => (
    <>
      <rect className="P" x={40} y={58} width={200} height={54} />
      <path className="H" d="M112 58H138L178 112H152Z" />
      {bit(125, 54, 50)}
      <path className="K" d="M125 58V112" strokeDasharray="4 4" />
      <T x={172} y={78} look="hot" anchor="start">hole</T>
    </>
  ),
  "hole-other": () => (
    <>
      <rect className="P" x={40} y={58} width={200} height={54} />
      <rect className="H" x={124} y={58} width={32} height={30} />
      {bit(140, 50, 46)}
      {cross(140, 50)}
      <T x={140} y={106}>hole not cut</T>
    </>
  ),
  "hole-bottom": () => (
    <>
      <path className="P" d="M40 40H124V84H90V112H40ZM156 40H240V112H190V84H156Z" />
      <path className="H" d="M124 40H156V84H190V112H90V84H124Z" />
      <T x={140} y={30} look="hot">hole</T>
      <T x={140} y={127}>no floor to stop at</T>
    </>
  ),
  barThread: (f) => (
    <>
      <rect className="P" x={30} y={40} width={220} height={50} />
      <path className="H" d="M60 40l12 50M84 40l12 50M108 40l12 50M132 40l12 50M156 40l12 50M180 40l12 50" />
      <T x={140} y={28} look="hot">thread</T>
      <path className="K" d="M34 100V108H248V100" />
      {f.from !== undefined && <T x={34} y={125} anchor="start">{`${f.from} mm`}</T>}
      {f.to !== undefined && <T x={248} y={125} anchor="end">{`${f.to} mm`}</T>}
    </>
  ),
  grooves: (f) => (
    <>
      <rect className="P" x={30} y={40} width={220} height={50} />
      <path className="H" d="M34 40h202l12 13H46ZM34 77h202l12 13H46Z" />
      <T x={140} y={70}>your part, from the side</T>
      <T x={140} y={28} look="hot">{f.count === 1 ? "1 groove" : f.count ? `${f.count} grooves` : "grooves"}</T>
      <path className="K" d="M34 100V108H248V100" />
      {f.from !== undefined && <T x={34} y={125} anchor="start">{`${f.from} mm`}</T>}
      {f.to !== undefined && <T x={248} y={125} anchor="end">{`${f.to} mm`}</T>}
    </>
  ),
  slopes: (f) => (
    <>
      <path className="H" d={STAIRS} />
      <path className="P" d="M40 112V44L240 112Z" />
      {rise(120, 57.6, 71.2)}
      <T x={134} y={56} look="hot" anchor="start">{f.amount ? `${f.amount} left` : "left"}</T>
      <T x={84} y={100}>your part</T>
    </>
  ),
  "slope-faces": () => (
    <>
      <path className="P" d="M30 110V66H86L126 34H168Q214 38 222 82H250V110Z" />
      <path className="D thick" d="M86 66L126 34M168 34Q214 38 222 82" />
      <T x={96} y={38} look="hot" anchor="end">slope</T>
      <T x={218} y={46} look="hot" anchor="start">curve</T>
      <T x={140} y={96}>your part</T>
    </>
  ),
  curves: () => (
    <>
      <path className="P" d="M20 112L70 62L140 40L210 62L260 112Z" />
      <path className="D" d="M20 112Q30 84 70 62Q102 41 140 40Q178 41 210 62Q250 84 260 112" />
      <T x={140} y={24} look="hot">curve in your file</T>
      <T x={140} y={80}>what the app uses</T>
      <T x={140} y={104}>gap drawn far too large</T>
    </>
  ),
  others: (f) => (
    <>
      <circle className="H" cx={110} cy={72} r={50} />
      <path className="P" d="M72 40A50 50 0 1 0 148 40Z" />
      {rise(110, 22, 40)}
      <T x={172} y={26} look="hot" anchor="start">{f.amount ? `${f.amount} left` : "left"}</T>
      <path className="K" d="M168 24L118 30" />
      <T x={172} y={46} anchor="start">over the flat</T>
      <T x={110} y={82}>your part</T>
      <T x={172} y={108} anchor="start">the bar, end on</T>
    </>
  ),
  "over-outline": (f) => (
    <>
      <path className="H" d="M40 40H240V92H40Z" />
      <path className="P" d="M40 54H110V66H170V54H240V78H170V66H110V78H40Z" />
      {rise(70, 40, 54)}
      <T x={82} y={30} look="hot" anchor="start">{f.amount ? `${f.amount} left` : "left"}</T>
      <T x={140} y={112}>your part inside, from the side</T>
    </>
  ),
  held: (f) =>
    fromAbove(
      <>
        <rect className="P" x={64} y={38} width={152} height={54} rx={3} />
        <path className="H" d="M126 24h28v14h-28ZM126 92h28v14h-28Z" />
        <T x={140} y={69}>your part</T>
        <T x={140} y={17} look="on">{f.count ? `held in ${f.count} ${f.count === 1 ? "place" : "places"}` : "held here"}</T>
        <T x={8} y={121} look="on" anchor="start">from above</T>
      </>,
    ),
  neck: (f) => (
    <>
      <path className="S" d="M10 34H70V96H10Z" />
      <path className="P" d="M106 34H250V96H106Z" />
      <path className="H" d="M70 58H106V72H70Z" />
      <T x={88} y={26} look="hot">{f.amount ? `neck ${f.amount}` : "neck"}</T>
      <T x={40} y={118}>bar</T>
      <T x={178} y={118}>your part</T>
    </>
  ),
  "cut-free": () => (
    <>
      <path className="S" d="M10 34H80V96H10Z" />
      <path className="P" d="M112 44H250V106H112Z" />
      <path className="D" d="M96 26V112" strokeDasharray="4 4" />
      <T x={45} y={118}>bar</T>
      <T x={181} y={124}>your part</T>
      <T x={104} y={18} anchor="start">cut through</T>
    </>
  ),
  "cut-loose": () =>
    fromAbove(
      <>
        <g transform="rotate(7 140 65)">
          <rect className="P" x={68} y={40} width={144} height={50} rx={3} />
          <T x={140} y={69}>loose</T>
        </g>
        <T x={140} y={17} look="on">cut right through</T>
        <T x={8} y={121} look="on" anchor="start">from above</T>
      </>,
    ),
  "cut-into": (f) => (
    <>
      <path className="P" d="M30 112V50H100V88H180V50H250V112Z" />
      <path className="H" d="M100 72H180V88H100Z" />
      <path className="K" d="M100 72H180" strokeDasharray="4 3" />
      {bit(128, 88, 76)}
      {rise(188, 72, 88)}
      {f.amount && <T x={197} y={44} look="hot" anchor="start">{f.amount}</T>}
      <T x={140} y={106}>your part</T>
    </>
  ),
  drawn: (f) => (
    <>
      <path className="P" d="M30 112V50H100V72H180V50H250V112Z" />
      <path className="H" d="M100 50H180V72H100Z" />
      <T x={140} y={38}>your drawing</T>
      {rise(188, 50, 72)}
      {f.amount && <T x={197} y={40} look="hot" anchor="start">{f.amount}</T>}
      <T x={140} y={98}>your part</T>
    </>
  ),
  overlap: () => (
    <>
      <rect className="P" x={30} y={30} width={130} height={70} />
      <rect className="P" x={120} y={55} width={130} height={60} />
      <rect className="H" x={120} y={55} width={40} height={45} />
      <T x={75} y={70}>a part</T>
      <T x={205} y={95}>another</T>
      <T x={140} y={20} look="hot">shared</T>
    </>
  ),
  "to-cut": () => (
    <>
      <rect className="S" x={1} y={1} width={278} height={128} />
      <rect className="G" x={40} y={28} width={90} height={74} rx={6} />
      <rect className="D dashed" x={160} y={40} width={80} height={50} rx={6} />
      <T x={85} y={69}>cut</T>
      <T x={200} y={70} look="on">not yet</T>
    </>
  ),
  "other-side": () => (
    <>
      <path className="P" d="M40 40H240V100H170V76H110V100H40Z" />
      <path className="H" d="M110 100V76H170V100Z" />
      {bit(140, 34, 30)}
      <T x={60} y={28}>side 1</T>
      <T x={140} y={122} look="hot">seen from the other side</T>
    </>
  ),
  between: (f) => (
    <>
      <path className="S" d="M20 20H260V110H20Z" />
      <path className="G" d="M90 20H190V58H90ZM90 74H190V110H90Z" />
      <path className="H" d="M90 58H190V74H90Z" />
      {rise(200, 58, 74)}
      <T x={208} y={50} look="on" anchor="start">{f.amount ?? "left"}</T>
      <T x={140} y={45}>one side</T>
      <T x={140} y={98}>other side</T>
    </>
  ),
  "not-checked": () => (
    <>
      <rect className="P" x={60} y={30} width={160} height={70} rx={4} />
      <text className="hot big" x={140} y={76} textAnchor="middle">
        ?
      </text>
      <T x={140} y={120}>not looked at</T>
    </>
  ),
  "left-level": (f) => (
    <>
      <rect className="P" x={40} y={70} width={200} height={42} />
      <rect className="H" x={40} y={56} width={200} height={14} />
      {rise(120, 56, 70)}
      <T x={134} y={46} look="hot" anchor="start">{f.amount ? `${f.amount} left` : "left"}</T>
      <T x={140} y={96}>your part</T>
    </>
  ),
  "left-drill": (f) => (
    <>
      <path className="P" d="M40 40H110V90H170V40H240V112H40Z" />
      <path className="H" d="M110 90V74L140 90L170 74V90Z" />
      {bit(140, 74, 60)}
      <T x={182} y={74} look="hot" anchor="start">{f.amount ?? "left"}</T>
      <T x={140} y={126}>floor of the hole</T>
    </>
  ),
  "left-edge": (f) => (
    <>
      <rect className="S" x={20} y={20} width={240} height={90} />
      <rect className="P" x={90} y={44} width={100} height={66} />
      <path className="H" d="M90 20H190V44H90Z" />
      <T x={140} y={15} look="hot">{f.amount ?? "material"}</T>
      <T x={140} y={82}>your part</T>
      <T x={55} y={70} look="on">uncut</T>
    </>
  ),
  "too-high": (f) => (
    <>
      <rect className="S" x={20} y={70} width={240} height={40} />
      <rect className="P" x={100} y={32} width={80} height={78} />
      <rect className="H" x={100} y={32} width={80} height={38} />
      {f.high && <T x={140} y={22} look="hot">{`part ${f.high}`}</T>}
      {f.lift && <T x={140} y={105}>{`lifted ${f.lift}`}</T>}
      {f.stock && <T x={24} y={125} anchor="start">{`material ${f.stock}`}</T>}
    </>
  ),
  "too-high-lifted": (f) => (
    <>
      <rect className="S" x={20} y={50} width={240} height={60} />
      <rect className="P" x={100} y={34} width={80} height={48} />
      <rect className="H" x={100} y={34} width={80} height={16} />
      {rise(140, 82, 110)}
      <T x={140} y={24} look="hot">above the material</T>
      <T x={140} y={70}>your part</T>
      <T x={150} y={100} look="on" anchor="start">{f.lift ? `lifted ${f.lift}` : "lifted"}</T>
      {f.stock && <T x={24} y={125} anchor="start">{`material ${f.stock}`}</T>}
    </>
  ),
  "past-edge": () => (
    <>
      <rect className="S" x={30} y={10} width={170} height={108} />
      <rect className="P" x={140} y={40} width={110} height={50} />
      <rect className="H" x={200} y={40} width={50} height={50} />
      <T x={70} y={30} look="on">material</T>
      <T x={256} y={30} look="hot" anchor="end">not cut</T>
    </>
  ),
  lifted: (f) => (
    <>
      <rect className="S" x={20} y={40} width={240} height={70} />
      <rect className="P" x={90} y={48} width={100} height={40} />
      {rise(40, 88, 110)}
      {f.lift && <T x={52} y={104} look="on" anchor="start">{f.lift}</T>}
      <T x={140} y={73}>your part</T>
      <T x={140} y={126}>bottom of the material</T>
    </>
  ),
  lost: () => (
    <>
      <rect className="P" x={50} y={30} width={180} height={80} rx={4} />
      <rect className="D dashed" x={120} y={52} width={60} height={36} rx={4} />
      {cross(150, 62)}
      <T x={140} y={22} look="hot">shape gone</T>
    </>
  ),
  overhang: () => (
    <>
      <path className="P" d="M40 112V44H170V66H110V94H240V112Z" />
      <path className="D thick" d="M110 66H170M110 94H170" />
      {bit(150, 40, 36)}
      <T x={180} y={80} look="hot" anchor="start">hidden</T>
      <T x={90} y={36}>bit</T>
    </>
  ),
  bevel: () => (
    <>
      <path className="P" d="M30 40H250V110H30Z" />
      <path className="H" d="M30 40H250L250 70L30 48Z" />
      <T x={140} y={28} look="hot">wider at one end</T>
      <T x={140} y={96}>an edge of your part</T>
    </>
  ),
  "faces-doubted": () => (
    <>
      <circle className="P" cx={80} cy={66} r={40} />
      <circle className="G" cx={80} cy={66} r={16} />
      <circle className="S" cx={200} cy={66} r={40} />
      <circle className="P" cx={200} cy={66} r={16} />
      <T x={140} y={72} look="hot">or</T>
      <T x={80} y={124}>a hole?</T>
      <T x={200} y={124}>a pin?</T>
    </>
  ),
  position: (f) => (
    <>
      <rect className="S" x={30} y={10} width={220} height={100} />
      <rect className="P" x={110} y={32} width={90} height={48} />
      <circle className="H" cx={110} cy={80} r={6} />
      <path className="D" d="M30 80H104M110 86V110" />
      {f.x !== undefined && <T x={70} y={72} look="on">{`X ${f.x}`}</T>}
      {f.y !== undefined && <T x={120} y={103} look="on" anchor="start">{`Y ${f.y}`}</T>}
      <T x={155} y={61}>your part</T>
      <T x={38} y={28} look="on" anchor="start">from above</T>
    </>
  ),
};

/** One picture. */
export function CardPicture({ name, figures }: { name: PictureName; figures: Figures }) {
  return (
    <svg viewBox="0 0 280 130" aria-hidden="true">
      {PICTURES[name](figures)}
    </svg>
  );
}

/** The tip as the help's card takes it: the picture over the words. */
export function cardTipEntry(tip: CardTip): HelpEntry {
  return {
    title: tip.title,
    text: tip.sentences.join(" "),
    picture: tip.picture && <CardPicture {...tip.picture} />,
    body: (
      <>
        <strong>{tip.title}</strong>
        {tip.sentences.map((sentence) => (
          <span key={sentence}>{sentence}</span>
        ))}
        {tip.todo && (
          <span className="card-tip-todo">
            <b>What you can do:</b> {tip.todo}
          </span>
        )}
        {tip.small.length > 0 && (
          <span className="card-tip-small">
            {tip.small.map((line, i) => (
              <span key={i}>{line}</span>
            ))}
          </span>
        )}
      </>
    ),
  };
}
