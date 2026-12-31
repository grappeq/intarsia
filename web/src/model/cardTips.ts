// What the "?" of a row of a part's opened row says, in plain words for someone who works material and knows no geometry: a short
// title, a sentence or three, what can be done, and in small words the exact place and any caveat, with the name of the picture that
// goes over them (components/cardTipPictures.tsx). No fact of the row's sentence (`CardRowData.title`) may be lost here: where the
// plain words do not cover a sentence, it is kept whole as the small text. Free of the window.

import type { CardRowData, Figures } from "./cardGroups";

export type PictureName =
  | "hole-under"
  | "hole-closed"
  | "hole-covered"
  | "hole-slant"
  | "hole-other"
  | "hole-bottom"
  | "grooves"
  | "barThread"
  | "slopes"
  | "slope-faces"
  | "curves"
  | "others"
  | "over-outline"
  | "held"
  | "neck"
  | "cut-free"
  | "cut-loose"
  | "cut-into"
  | "drawn"
  | "overlap"
  | "to-cut"
  | "other-side"
  | "between"
  | "not-checked"
  | "left-level"
  | "left-drill"
  | "left-edge"
  | "too-high"
  | "too-high-lifted"
  | "past-edge"
  | "lifted"
  | "lost"
  | "overhang"
  | "bevel"
  | "faces-doubted"
  | "position";

export interface CardTip {
  title: string;
  sentences: string[];
  /** "What you can do: …", where there is something. */
  todo?: string;
  /** The exact place, caveats and the core's own sentences, small and muted, one to a line. */
  small: string[];
  picture?: { name: PictureName; figures: Figures };
}

/** Where the material is held: on the 4th axis some things to do are not the same. */
export interface TipContext {
  axis: boolean;
}

const capital = (words: string) => words.replace(/^./, (c) => c.toUpperCase());

/** "Deepest at …" is "thickest" for material left. */
const thickest = (place: string | undefined) => (place === undefined ? undefined : capital(place.replace(/^deepest /, "thickest ")));

const lines = (...all: (string | undefined)[]): string[] => all.filter((line): line is string => !!line);

/** Why a hole is not reached, by the core's sentence (`holes.rs`); "other" claims no reason. */
export type HoleReason = "under" | "closed" | "covered" | "slant" | "other";

export function holeReason(sentence: string): HoleReason {
  if (sentence.includes("opens downward")) return "under";
  if (sentence.includes("lies closed inside")) return "closed";
  if (sentence.includes("is covered above in part")) return "covered";
  if (sentence.includes("° to upright")) return "slant";
  return "other";
}

/** `one` and `many` name the holes of a reason where there are holes of others beside them. */
const HOLE_WORDS: Record<HoleReason, { title: string; sentence: string; picture: PictureName; one: string; many: string; todo?: (axis: boolean) => string }> = {
  under: {
    title: "This hole opens underneath",
    sentence: "It opens downward, under the part. The bit comes from above, so it cannot get in.",
    picture: "hole-under",
    one: "opens underneath",
    many: "open underneath",
    todo: () => "add a Turn step, so that the hole faces up, and cut it after the turn.",
  },
  closed: {
    title: "This hole is closed all round",
    sentence: "It lies inside the part, so no bit can get into it.",
    picture: "hole-closed",
    one: "is closed all round",
    many: "are closed all round",
    todo: () => "nothing by cutting. Check that the model is meant to have it.",
  },
  covered: {
    title: "Something is in the way",
    sentence: "Part of the model lies over this hole, so the bit cannot come straight down into all of it.",
    picture: "hole-covered",
    one: "is covered in part",
    many: "are covered in part",
    todo: () => "if the hole can be reached from another side, add a Turn step that brings that side up.",
  },
  slant: {
    title: "This hole is at a slant",
    sentence: "The bit goes straight down, and this hole does not.",
    picture: "hole-slant",
    one: "is at a slant",
    many: "are at a slant",
    todo: (axis) =>
      axis
        ? "if the hole leans across the bar, add a Turn step under “4th axis” that turns the bar until the hole points up, and cut it there."
        : "if the hole opens straight out of a side of the part, add a Turn step that brings that side up. If not, turn the part with Rotate, under Edit, until the hole points straight up.",
  },
  other: {
    title: "A hole is not reached",
    sentence: "A bit coming from above does not cut it.",
    picture: "hole-other",
    one: "is not cut from above",
    many: "are not cut from above",
  },
};

/** Holes not reached: the words and picture of the most common reason, each hole's own sentence in the small text. */
function holeTip(sentences: readonly string[], { axis }: TipContext): CardTip {
  const reasons = sentences.map(holeReason);
  const count = (reason: HoleReason) => reasons.filter((r) => r === reason).length;
  const most = reasons.reduce((best, r) => (count(r) > count(best) ? r : best), reasons[0] ?? "other");
  const words = HOLE_WORDS[most];
  const n = sentences.length;
  const many = n > 1;
  const mixed = count(most) < n;
  // Of several reasons each has its own: what suits the most common may be wrong for another.
  const each = [...new Set(reasons)]
    .sort((a, b) => count(b) - count(a))
    .flatMap((reason) => {
      const todo = HOLE_WORDS[reason].todo?.(axis);
      return todo ? [`${count(reason)} ${count(reason) === 1 ? HOLE_WORDS[reason].one : HOLE_WORDS[reason].many}: ${todo}`] : [];
    });
  return {
    title: many ? `${n} holes are not reached` : words.title,
    sentences: many
      ? [mixed ? `The most common reason, for ${count(most)} of them, is shown.` : "All for the same reason.", `${words.title}. ${words.sentence}`]
      : [words.sentence],
    todo: mixed ? each.join(" ") || undefined : words.todo?.(axis),
    small: [...sentences],
    picture: { name: words.picture, figures: {} },
  };
}

/** The tip of a row, or null where the row has no "?": it has no sentence, and is not the grooves no step cuts. */
export function cardTip(row: CardRowData, context: TipContext): CardTip | null {
  const figures = row.figures ?? {};
  const said = row.title;
  if (row.help === "grooves") return groovesTip(figures);
  if (row.help === "bar-thread") return threadTip(figures);
  if (!said) return null;
  const sentences = said.split("\n");
  const { axis } = context;
  const amount = figures.amount;
  const upTo = amount ? `up to ${amount}` : "some";
  const step = figures.step ?? "A step";
  const picture = (name: PictureName) => ({ name, figures });
  /** A tip whose small words are the row's own sentence, whole. */
  const kept = (title: string, words: string[], more: { todo?: string; picture?: PictureName } = {}): CardTip => ({
    title,
    sentences: words,
    todo: more.todo,
    small: sentences,
    picture: more.picture && picture(more.picture),
  });
  /** A tip whose plain words say all the row's sentence does: the small text is the place and the side. */
  const placed = (title: string, words: string[], more: { todo?: string; picture?: PictureName; place?: string; extra?: string } = {}): CardTip => ({
    title,
    sentences: words,
    todo: more.todo,
    small: lines(more.place, figures.seen && `${figures.seen}.`, more.extra),
    picture: more.picture && picture(more.picture),
  });
  const lower = axis ? "lower the part, under Edit." : "press “Sit on the material's bottom” in Move's row, under Edit.";
  const writeAnew = "select the part under Edit, open “Its file ▾” above the drawing, and press “Write the shapes anew”.";

  switch (row.help) {
    case "hole-not-reached":
      return holeTip(sentences, context);
    case "hole-bottom-unknown":
      return {
        title: sentences.length > 1 ? "The bottoms of these holes are not known" : "The bottom of this hole is not known",
        sentences: ["The hole is open at its bottom, so the app gives no bottom for it."],
        small: sentences,
        picture: picture("hole-bottom"),
      };
    case "cut-loose":
      return kept("Your part comes loose", [`${step} cuts your part free of the stock, and nothing holds it at the end of the list.`, "It is loose once cut, and the tool can throw it."], {
        todo: figures.tabs ? "check that this step leaves tabs, and that they are thick enough to hold your part, before you run it." : "change that step, or leave tabs on a cut before it, so that something holds your part. Do it before you run it.",
        picture: "cut-loose",
      });
    case "cut-into": {
      const by = figures.by ?? "step";
      if (by === "unknown" || by === "perhaps") {
        return kept("Your part is cut into", [`The stock stands ${upTo} below your part: material the part needs is gone.`, by === "perhaps" ? "It may be what was cut while the bar turned." : "No step is known to have done it."], {
          todo: "click the line to see it in the stock, and check the steps before you run them.",
          picture: "cut-into",
        });
      }
      return kept(by === "facing" ? "A facing cuts into your part" : "A step cuts into your part", [`${by === "facing" && !figures.step ? "A facing" : step} takes ${upTo} of material that your part needs.`], {
        todo: "check that step’s depth, or keep it off this place. Look before you run its file.",
        picture: "cut-into",
      });
    }
    case "cut-as-drawn":
      return kept("Cut as you drew it", [`${step} takes ${upTo} out of your part, as drawn. This is not a fault.`], { picture: "drawn" });
    case "overlap":
      return kept("Parts share the same material", [`Seen from above, this part takes up the same material as ${(figures.count ?? 1) > 1 ? "others" : "another"}.`], {
        todo: "move one of them clear, with Move under Edit.",
        picture: "overlap",
      });
    case "to-cut":
      return kept("Not all of it is cut yet", [`${row.text.replace(/\.$/, "")}.`], {
        todo: row.source.of === "line" && row.source.line.go ? "add a step for what is not cut. A click on the line picks the shapes in the drawing." : "add a step for what is not cut.",
        picture: "to-cut",
      });
    case "from-side":
      return kept("The other side shows more to cut", ["The first side does not see these: only a bit coming from another side reaches them."], {
        todo: "add steps for them after the Turn step. A click on the line shows them.",
        picture: "other-side",
      });
    case "between-sides":
      return kept("Material stays between two sides", [`The cuts from two sides do not meet, so ${upTo} still joins your part to the stock.`, ...(figures.perhaps ? ["Some of it may be cut through."] : [])], {
        todo: "cut one side deeper, so that the two cuts meet.",
        picture: "between",
      });
    case "not-checked":
      return kept("Not checked", ["The app did not check this, so it is not a finding that nothing is wrong."], { picture: "not-checked" });
    case "part-not-checked":
      return kept("This part is not checked", ["Your part was not compared with the stock, so nothing is known of it, good or bad."], {
        todo: row.source.of === "unchecked" && row.source.bring ? "bring its STEP file with “Bring the file…”." : undefined,
        picture: "not-checked",
      });
    case "left-level":
      return placed("Material is left on flat faces", [`${capital(upTo)} still stands over your part's level faces.`, "It may be what no step has cut yet, or what a round bit leaves in corners."], {
        todo: "if it is more than you want to sand off, add a step for it, or use a smaller bit.",
        picture: "left-level",
        place: thickest(row.place) && `${thickest(row.place)}.`,
      });
    case "left-sloped":
      return placed(
        "Material is left on slopes",
        [`${capital(upTo)} still stands over sloped or curved faces.`, `A pocket down to the part cuts a slope like stairs.${axis ? "" : " “Finish to the model” smooths them, except in corners too tight for its ball end mill."}`],
        {
          todo: axis ? undefined : "clear with a pocket down to the part, then add “Finish to the model”.",
          picture: "slopes",
          place: thickest(row.place) && `${thickest(row.place)}.`,
          extra: axis ? "“Finish to the model” is not built yet for material on the 4th axis." : undefined,
        },
      );
    case "left-drill":
      return placed("A drill leaves a cone", [`A drill's point is a cone, so it leaves ${upTo} at the corner of the hole's flat floor.`], {
        todo: "go over the floor of the hole with a flat end mill.",
        picture: "left-drill",
        place: row.place && `${capital(row.place)}.`,
      });
    case "left-edge":
      return placed("Uncut material round the edge", [`${capital(upTo)} stands over your part here.`, "The outline is not cut yet, so most of it is the stock around the part."], {
        todo: "cut the outline first: what is left after that is what counts.",
        picture: "left-edge",
        place: thickest(row.place) && `${thickest(row.place)}.`,
      });
    case "other-steps":
      return placed("Turning cannot cut a flat or a hole", [`Turning only makes round shapes. On a flat or in a hole of your part it leaves ${upTo}. This is not a fault.`], {
        todo: "cut the flat or the hole with a step of its own.",
        picture: "others",
        place: row.place && `${capital(row.place)}.`,
      });
    case "over-outline":
      return kept("Material left further out than your part", [`Turning leaves ${upTo} standing further out than your part.`], { picture: "over-outline" });
    case "held":
      return placed(
        "The stock still holds your part",
        [
          "The material beside the outline is not cut down to the part's bottom all round, so your part is still held there.",
          ...(figures.count ? [`It is held in ${figures.count} ${figures.count === 1 ? "place" : "places"}.`] : []),
        ],
        { todo: "nothing, if these are your tabs. Cut through them by hand when the job is done.", picture: "held", extra: figures.hidden ? "The part's layer is hidden, so they cannot be lit." : undefined },
      );
    case "still-joined": {
      const n = figures.count ?? 0;
      return placed(
        "Your part is still held",
        [
          `After the last step, material still runs from your part to the rest of the stock in ${n} ${n === 1 ? "place" : "places"}.`,
          "Tabs are as meant. Other material left beside the part holds it too.",
          ...(figures.perhaps ? [n === 1 ? "It may be cut through." : "Some of these places may be cut through."] : []),
        ],
        { todo: "open the line to see each place and how thick it is.", picture: "held" },
      );
    }
    case "held-neck":
      return kept("A thin neck holds your part", [`A neck ${amount ? `${amount} across ` : ""}is left at that end of your part.`], { todo: "stop the spindle, then saw through the neck.", picture: "neck" });
    case "cut-free":
      return kept("Your part is cut off", ["The cut goes right through, so your part comes free."], { picture: "cut-free" });
    case "nothing-differs":
      // Of one side, its own words: another side may have something to say.
      return { title: /^line-side\d+-clean$/.test(row.id) ? row.text : "Nothing differs from your part", sentences, small: [] };
    case "higher-than-stock":
      if (figures.fitsLowered) {
        return kept("Your part stands too high in the material", ["It is lifted off the bottom, so its top comes out above the material. Lowered, it would fit."], {
          todo: lower,
          picture: "too-high-lifted",
        });
      }
      return kept("Your part is higher than the material", ["It does not fit: it stands higher than the material is thick."], {
        todo: "use thicker material, or lay the part another way up so that it stands lower.",
        picture: "too-high",
      });
    case "cannot-lay-over":
      if (figures.fitsLowered) {
        return kept("This part cannot be turned over", ["It is lifted off the bottom, so its top comes out above the material, and it cannot be laid on its other face. Lowered, it would fit."], {
          todo: lower,
          picture: "too-high-lifted",
        });
      }
      return kept("This part cannot be turned over", ["It stands higher than the material is thick, so it cannot be laid on its other face."], {
        todo: "use thicker material, or lay the part another way up so that it stands lower.",
        picture: "too-high",
      });
    case "past-edge":
      return kept("Your part reaches past the edge", ["The box round your part goes past the edge of the material. What of the part lies outside is not cut."], {
        todo: "move the part inward under Edit, or use a wider piece of material.",
        picture: "past-edge",
      });
    case "underside-not-cut":
      return kept("Your part is lifted off the bottom", ["A cut through the material leaves some of it under your part, and its underside is not cut in this setup."], {
        // On the bar a part is off the bottom as it lies on the axis: nothing is to be put down there.
        todo: axis ? "add a Turn step under “4th axis” that brings the underside up, and cut it there." : "if you did not mean that, press “Sit on the material's bottom” in Move's row, under Edit.",
        picture: "lifted",
      });
    case "lost-shapes": {
      const n = figures.count ?? 1;
      return kept("A step has lost shapes", [`${n} ${n === 1 ? "shape that a step uses is" : "shapes that a step uses are"} not in your part as it is now. Nothing cuts ${n === 1 ? "it" : "them"}.`], {
        todo: "open that step, take the lost shapes out of it, and pick the shapes again.",
        picture: "lost",
      });
    }
    case "face-not-reached":
      return kept("Some faces cannot be reached from above", ["Faces that look down, or lie under something higher, are out of reach of a bit coming from above."], {
        todo: "add a Turn step that brings another side up, if the bit can reach them from there.",
        picture: "overhang",
      });
    case "uneven-bevel":
      return { title: "A bevel that is not even", sentences: ["A chamfer cuts a bevel or rounding along part of an edge only where it is one even strip. Here it is not, so it is not cut."], small: [], picture: picture("bevel") };
    case "faces-doubted":
      return kept("The file disagrees with itself", ["At a round wall the file's faces say one thing and its triangles another. The app believes the triangles."], {
        todo: "check that wall on your part before you cut.",
        picture: "faces-doubted",
      });
    case "slopes": {
      const { count, all } = figures;
      const goes = row.source.of === "mark" && !!row.source.mark.go;
      return kept("Sloped and curved faces", [count && all ? `${count} of this part's ${all} shapes are slopes: faces that slope or curve rather than lie flat.` : "Your part has faces that slope or curve rather than lie flat."], {
        todo: goes ? (axis ? "click the line to pick them in the drawing." : "click the line to pick them in the drawing, for a pocket held down to the part.") : undefined,
        picture: "slope-faces",
      });
    }
    case "curves-simplified":
      return { title: "Curves made a little simpler", sentences: ["The file has more detail than the app can work with, so its curves were simplified a little.", "They are still within 0.01 mm of your file."], small: [], picture: picture("curves") };
    case "position":
      return { title: "Where your part lies", sentences: ["X and Y are measured from the material's lower left corner to the lower left corner of the box round your part."], todo: "to move it, select the part under Edit.", small: [], picture: picture("position") };
    case "holes-not-told-apart":
      return { title: "Holes not told apart yet", sentences: ["The part's shapes were written before the app told round holes apart by how they end: through, flat or to a point."], todo: writeAnew, small: [] };
    case "no-plain-edges":
      return { title: "No plain edges yet", sentences: ["The part's shapes were written before the app found plain edges: sharp rims that a chamfer can bevel."], todo: writeAnew, small: [] };
    case "no-slopes":
      return { title: "No slopes yet", sentences: ["The part's shapes were written before the app found slopes, which a pocket down to the part can be held to."], todo: writeAnew, small: [] };
    case "faces-set-aside":
      return kept("The file's faces were not used", ["The part's holes are told from its triangles alone."]);
    case "core-notes":
      return kept("Notes on this part", ["What the app noted when it read the part:"]);
    // What has no sentence, and what has its own place for it, gets the row's own words.
    case "writing":
    case "file-unread":
    case "unreached-faces":
    case "every-face-reached":
    case "more-sides":
    case "way-up":
    case "height":
    case "other":
      return kept(row.text, []);
  }
}

function threadTip(figures: Figures): CardTip {
  return {
    title: "Nothing cuts this thread yet",
    sentences: ["Your part has a thread drawn that no step in your list cuts."],
    todo: "open a Thread on the bar step, or add one under “4th axis”, and choose it in the list.",
    small: figures.from !== undefined && figures.to !== undefined ? [`From ${figures.from} to ${figures.to} mm, measured along the bar from your part's end by the chuck.`] : [],
    picture: { name: "barThread", figures },
  };
}

function groovesTip(figures: Figures): CardTip {
  const n = figures.count ?? 1;
  const one = n === 1;
  return {
    title: one ? "Nothing cuts this groove yet" : "Nothing cuts these grooves yet",
    sentences: [`Your part has ${n} ${one ? "groove" : "grooves"} of one kind that no Grooves step in your list cuts.`],
    todo: "open a Grooves step, or add one under “4th axis”, and click them on the part. One step holds one kind of groove.",
    small: figures.from !== undefined && figures.to !== undefined ? [`From ${figures.from} to ${figures.to} mm, measured along the bar from your part's end by the chuck.`] : [],
    picture: { name: "grooves", figures },
  };
}
