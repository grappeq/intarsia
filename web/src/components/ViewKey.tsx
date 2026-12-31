// The key of the colours of the stock's 3D view, a card over the corner of the picture: a section for each layer that is on.

import { useMemo } from "react";
import { legendEntries, legendRamp, legendScale } from "./against";
import { kindsShown, type ShownMaps } from "./againstKinds";
import { BitSelect, ClearancesLegend, type Clearances } from "./Clearances";
import { PROBLEM_COLOR, rapidColor } from "./pathColours";
import "./viewKey.css";

export interface ViewKeyProps {
  /** While the difference is coloured: the maps drawn, the stock's colour and the smallest difference said, mm. */
  against?: { maps: ShownMaps; everyCutChecked: boolean; stock: string; least: number };
  /** The clearances, where the view draws them. */
  clearances: Clearances;
  /** While the path is shown. */
  path?: { tools: { number: number; name: string; color: string }[]; rapids: boolean; through: boolean; stock: string };
  folded: boolean;
  onFold: (folded: boolean) => void;
}

/** The difference's section: only the colours that are in the picture, and the cut into the part always. */
function AgainstSection({ against }: { against: NonNullable<ViewKeyProps["against"]> }) {
  const { maps, everyCutChecked, stock, least } = against;
  // The maps are made anew as they are asked for, so what they are made of is watched.
  const top = "top" in maps ? maps.top : null;
  const below = "top" in maps ? maps.below : null;
  const needsBelow = "top" in maps && maps.needsBelow;
  const round = "round" in maps ? maps.round.against : null;
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const { present, none } = useMemo(() => kindsShown(maps, everyCutChecked), [top, below, needsBelow, round, everyCutChecked]);
  return (
    <>
      <h4>Against the part</h4>
      <ul className="path-legend" aria-label="Colours of the difference from the part">
        {legendEntries(stock)
          .filter((entry) => entry.kind === "fault" || present.has(entry.kind))
          .map((entry) => {
            const nothing = entry.kind === "fault" && none;
            return (
              <li key={entry.kind} className={nothing ? "muted" : undefined}>
                <span className="swatch" style={{ background: entry.colour }} />
                {nothing ? `${entry.label}: none` : entry.label}
              </li>
            );
          })}
        <li>
          <span className="swatch ramp" style={{ background: `linear-gradient(90deg, ${legendRamp().from}, ${legendRamp().to})` }} />
          {legendScale(least)}
        </li>
      </ul>
    </>
  );
}

/** What the clearances say in words, as why no part fits: said with the key folded too. */
const ClearancesLine = ({ shown }: { shown: Clearances }) =>
  shown.layer?.line ? (
    <p className="clearances-line" role="status">
      {shown.layer.line}
    </p>
  ) : null;

export function ViewKey({ against, clearances, path, folded, onFold }: ViewKeyProps) {
  const clear = clearances.offered && clearances.on;
  const lines = path && (path.tools.length > 0 || path.through);
  if (!against && !clear && !lines) return null;
  return (
    <div className={`view-key${folded ? " folded" : ""}`} role="group" aria-label="Key of the colours">
      <button type="button" className="link view-key-fold" aria-expanded={!folded} onClick={() => onFold(!folded)}>
        {folded ? "Open" : "Fold"}
      </button>
      {folded ? (
        <>
          <h4>Colours</h4>
          {clear && <ClearancesLine shown={clearances} />}
        </>
      ) : (
        <>
          {against && <AgainstSection against={against} />}
          {clear && (
            <>
              <h4>
                Clearances of <BitSelect shown={clearances} />
              </h4>
              {clearances.layer && clearances.layer.legend.length > 0 && <ClearancesLegend legend={clearances.layer.legend} />}
              <ClearancesLine shown={clearances} />
            </>
          )}
          {path && lines && (
            <>
              <h4>Tool path</h4>
              <ul className="path-legend" aria-label="Colours of the tool path">
                {path.tools.map((t) => (
                  <li key={t.number}>
                    <span className="swatch" style={{ background: t.color }} />T{t.number} {t.name}
                  </li>
                ))}
                {path.rapids && (
                  <li>
                    <span className="swatch" style={{ background: rapidColor(path.stock) }} />
                    In the air
                  </li>
                )}
                {path.through && (
                  <li className="rapid-through">
                    <span className="swatch point" style={{ background: PROBLEM_COLOR }} />
                    Rapid through material
                  </li>
                )}
              </ul>
            </>
          )}
        </>
      )}
    </div>
  );
}
