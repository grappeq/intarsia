// The names the page gives to the fields of an inlay's depths, blank and bevel, each with
// the "?" entry that explains it. One table, so the label and its help cannot drift apart.

import type { HelpTopic } from "./help";

export interface FieldLabel {
  label: string;
  help: HelpTopic;
}

/** The labels of the checkboxes that stand for a setting, named where the agent's notes say them. */
export const SAME_AS_PLUG_BLANK = "Same as the inlay's plug blank";
export const START_ON_MATERIAL_LEFT = "Start on the material left above the surface";

export const FIELD = {
  engagement: { label: "Plug goes in by", help: "engagement" },
  glueGap: { label: "Glue gap", help: "glueGap" },
  sawGap: { label: "Gap for the saw", help: "sawGap" },
  allowance: { label: "Gap all round", help: "allowance" },
  plugBoard: { label: "Plug board thickness", help: "plugBoard" },
  insertThickness: { label: "Insert thickness", help: "insertThickness" },
  plugThickness: { label: "Blank thickness", help: "plugThickness" },
  blankMargin: { label: "Blank beyond the shapes", help: "blankMargin" },
  facingMargin: { label: "Face beyond the shapes", help: "facingMargin" },
  boardMargin: { label: "Board beyond the shapes", help: "boardMargin" },
  clearRound: { label: "Clear round the part", help: "margin" },
  rest: { label: "Only what is left", help: "pocketRest" },
  finishRidge: { label: "Ridge height", help: "finishRidge" },
  finishStepover: { label: "Stepover", help: "finishStepover" },
  finishEverything: { label: "Flat floors and upright walls too", help: "finishEverything" },
  toModelLeave: { label: "Leave on the part", help: "toModelLeave" },
  toModelStart: { label: "Start at", help: "toModelStart" },
  toModelDeepest: { label: "No deeper than", help: "toModelDeepest" },
  tipClearance: { label: "Tip clearance", help: "tipClearance" },
  bevelWidth: { label: "Bevel width", help: "bevelWidth" },
  plainWidth: { label: "Width for plain edges", help: "plainWidth" },
  floorRidge: { label: "Ridges on the floor, at most", help: "floorRidge" },
  reliefKeep: { label: "Keep relief below the face by", help: "reliefKeep" },
  trimDepth: { label: "Sanded off after glue-up", help: "trimDepth" },
  throughCut: { label: "Cut past the bottom", help: "throughCut" },
  cutOutBorder: { label: "Board around a cut-out plug", help: "cutOutBorder" },
} as const satisfies Record<string, FieldLabel>;

/** The field of a flat inlay's margin: a plug has a blank round its shapes, loose inserts a board. */
export function insertMarginField(style: "loose" | "backer"): FieldLabel {
  return style === "backer" ? FIELD.blankMargin : FIELD.boardMargin;
}
