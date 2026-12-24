// What to do before a file is run, as a row of small marks: one for each
// kind of thing, with a card that shows it in a picture and says it.

import type { ReactNode } from "react";
import { Tip } from "./HelpTip";
import { BEFORE_AXIS, beforeAxisOf, CHECKS, NOTES, OTHER_CHECK, OTHER_NOTE, byKind, splitChecks } from "./noteKinds";

/** A picture's frame, as the help cards have it: 160 by 90. */
function Frame(props: { children: ReactNode }) {
  return (
    <svg viewBox="0 0 160 90" aria-hidden="true">
      {props.children}
    </svg>
  );
}

/** A mark's symbol: 16 by 16, drawn in the mark's colour. */
function Glyph({ d }: { d: string }) {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <path d={d} />
    </svg>
  );
}

/** From the side: the board on a spoilboard, the tool going down past the board's bottom. */
const SPOILBOARD = (
  <Frame>
    <rect className="help-steel" x="10" y="58" width="140" height="18" />
    <path className="help-stock" d="M10 36H72V58H10Z" />
    <path className="help-stock" d="M88 36H150V58H88Z" />
    <path className="help-path" d="M80 12V63" />
    <text className="help-text" x="16" y="71">
      spoilboard
    </text>
  </Frame>
);

/** From above: the piece the cut frees, held to the board around it by strips of tape. */
const TAPE = (
  <Frame>
    <rect className="help-stock" x="10" y="8" width="140" height="74" />
    <rect className="help-path" x="48" y="24" width="64" height="42" rx="3" />
    <rect className="help-tape" x="34" y="32" width="92" height="9" />
    <rect className="help-tape" x="34" y="50" width="92" height="9" />
  </Frame>
);

/** From the side: a clamp on the board's edge, and the tool kept a distance from it. */
const CLAMPS = (
  <Frame>
    <rect className="help-stock" x="20" y="52" width="130" height="28" />
    <path className="help-steel" d="M6 40H40V52H18V84H6Z" />
    <path className="help-path" d="M84 14V52" />
    <path className="help-dim" d="M40 30V38M40 34H84M84 30V38" />
    <text className="help-text" x="46" y="28">
      clear
    </text>
  </Frame>
);

/** From above: the plug on its board, with material left around it on every side. */
const BOARD = (
  <Frame>
    <rect className="help-stock" x="12" y="8" width="136" height="74" />
    <rect className="help-plug" x="40" y="26" width="80" height="38" />
    <path className="help-dim" d="M12 41V49M12 45H40M40 41V49" />
  </Frame>
);

interface Kind {
  title: string;
  /** What the app's sentence for it begins with. */
  begins: RegExp;
  glyph: string;
  picture?: ReactNode;
}

export const KINDS: Kind[] = [
  // Of a bar on the 4th axis: first, as the core says them.
  ...BEFORE_AXIS,
  { title: "Spoilboard", begins: /^Put a spoilboard/, glyph: "M2 5h12v3H2zM1 11h14v3H1z", picture: SPOILBOARD },
  // In its place for a bar on the 4th axis, which has nothing under it.
  { title: "Loose once through", begins: /^This cut comes out into air under the bar/, glyph: "M2 3h12v4H2zM8 9v5M5.5 11.5L8 14l2.5-2.5" },
  { title: "Tape", begins: /^Hold .* down with tape/, glyph: "M2 11l9-9 3 3-9 9z", picture: TAPE },
  { title: "Clamps", begins: /^Keep clamps/, glyph: "M11 2H4v12h7M11 2v3M11 14v-3M8 8h5", picture: CLAMPS },
  { title: "Board size", begins: /^Use a board of at least/, glyph: "M2 3h12v10H2zM5 6h6v4H5z", picture: BOARD },
  { title: "Work origin", begins: /^(?:Check that the (?:board|stock) is|Cut the (?:board|stock) to exactly)/, glyph: "M8 2v12M2 8h12M8 8m-2 0a2 2 0 1 0 4 0a2 2 0 1 0-4 0" },
  // What the core says once the machine's holder is set: how far to seat each bit in the collet.
  { title: "Stick-out", begins: /^".* must stick out /, glyph: "M4 2h8v4H4zM8 6v8M6.5 14h3" },
  { title: "Edge first", begins: /^Run this after .* ha(?:s|ve) been cut/, glyph: "M5 13V3M2 6l3-3 3 3M11 3v10M8 10l3 3 3-3" },
  // A step tied to the model whose shapes start below the surface, as those of a part inside another do: what is above them is
  // cut first. What drawn steps say of the material above their start stays where it was, under "Before cutting".
  { title: "Material above first", begins: /^Run this after the material above/, glyph: "M2 13h12M4 9h8M6 5h4M8 2v2" },
  // A step tied to the model that takes away material another step's file counts on being gone: that step's file is run first.
  { title: "Material taken away first", begins: /^Run this after .* (?:is|are) done: (?:it takes|they take) away material/, glyph: "M2 13h12M4 9h8M8 2v7M5.5 6.5L8 9l2.5-2.5" },
];
export const OTHER: Kind = { title: "Before cutting", begins: /./, glyph: "M8 3v6M8 12v.5" };

/** A row of marks under a name, one for each kind of thing, with a card that says it. */
function Marks<K extends { title: string; glyph: string; picture?: ReactNode }>(props: { name: string; className: string; texts: string[]; kinds: K[]; other: K; names?: string[] }) {
  if (props.texts.length === 0) return null;
  return (
    <span className={`${props.className}s`}>
      {props.name}
      {byKind(props.texts, props.kinds, props.other, false, props.names).map(({ kind, sentences }) => (
        <Tip
          key={kind.title}
          className={props.className}
          label={`${props.name}: ${kind.title}`}
          mark={<Glyph d={kind.glyph} />}
          entry={{ title: kind.title, text: sentences.join(" "), picture: kind.picture }}
        />
      ))}
    </span>
  );
}

/** `names`: the steps' names a joined file says each thing after. */
export function BeforeCut({ texts, names, roundBar }: { texts: string[]; names?: string[]; roundBar?: boolean }) {
  const kinds = roundBar ? [...beforeAxisOf(true), ...KINDS.slice(BEFORE_AXIS.length)] : KINDS;
  return <Marks name="Before cutting" className="before-mark" texts={texts} kinds={kinds} other={OTHER} names={names} />;
}

/** What may not come out as drawn or meant, as marks. */
export function CheckMarks({ texts, names }: { texts: string[]; names?: string[] }) {
  return <Marks name="Check" className="check-mark" texts={texts} kinds={CHECKS} other={OTHER_CHECK} names={names} />;
}

/** What may not come out as drawn or meant: what is of the parts as lines, written out, and the rest as marks. */
export function ChecksHere({ texts, names }: { texts: string[]; names?: string[] }) {
  const { lines, marks } = splitChecks(texts, names);
  return (
    <>
      <CheckMarks texts={marks} names={names} />
      <CheckLines texts={lines} />
    </>
  );
}

/** What the file does as asked, as quiet marks. */
export function NoteMarks({ texts }: { texts: string[] }) {
  return <Marks name="Notes" className="note-mark" texts={texts} kinds={NOTES} other={OTHER_NOTE} />;
}

/**
 * What may not come out as drawn or meant, one line for each kind, open to
 * read: its mark and title, the whole line a card with what the file says.
 * One of no known kind is its own sentence.
 */
export function CheckLines({ texts }: { texts: string[] }) {
  if (texts.length === 0) return null;
  return (
    <ul className="check-lines">
      {byKind(texts, CHECKS, OTHER_CHECK, true).map(({ kind, title, sentences }) => (
        <li key={title}>
          {kind === OTHER_CHECK ? (
            <span className="check-line">
              <span className="check-mark" aria-hidden="true">
                <Glyph d={kind.glyph} />
              </span>
              {title}
            </span>
          ) : (
            <Tip
              className="check-line"
              label={`Check: ${title}. ${sentences.join(" ")}`}
              mark={
                <>
                  <span className="check-mark" aria-hidden="true">
                    <Glyph d={kind.glyph} />
                  </span>
                  {title}
                </>
              }
              entry={{ title, text: sentences.join(" ") }}
            />
          )}
        </li>
      ))}
    </ul>
  );
}
