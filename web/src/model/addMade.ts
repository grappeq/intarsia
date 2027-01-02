// A cuboid or a cylinder of typed size added to the project: its STEP file is written here (madeStep.ts) and brought in as any
// other file is (bring.ts), but for its name, how it stands and where it goes. Free of the window, the reader, the store and the
// core, which it is given.

import type { Design, PlacedModel, Project, Up } from "../core/types";
import { modelBox, type Box } from "../state/arrange";
import { normaliseDesign } from "../state/model";
import { bringModel, type BringAs, type Brought, type Bringing, type BringWatch } from "./bring";
import { MADE_NAMES, madeBox, madeFault, madeShape, madeValues, madeWords, type MadeKind, type MadeShape } from "./madeShape";
import { stepOfMade } from "./madeStep";
import { NEAR_AXIS, putOnAxis } from "./onAxis";
import { PAGE_MARGIN, stoodSize, type NewModel } from "./place";

/** The least left between a new part and another part or a drawn shape, and between it and the stock's edge, mm. */
const CLEAR = 6;
const MARGIN = 5;
/** What a sum may leave over, mm. */
const HAIR = 1e-6;

const tidy = (mm: number) => Math.round(mm * 1e6) / 1e6 + 0;

/** The side a new part has up: as typed, but a cylinder on the 4th axis lies along the bar, its axis along the stock's X. */
export const madeUp = (kind: MadeKind, project: Pick<Project, "base">): Up => (kind === "cylinder" && project.base.held === "axis" ? "+x" : "+z");

/** The next free name of a kind among the project's parts: "Cuboid 1". */
export function madeName(kind: MadeKind, models: readonly Pick<PlacedModel, "name">[]): string {
  const taken = new Set(models.map((model) => model.name));
  let n = 1;
  while (taken.has(`${MADE_NAMES[kind]} ${n}`)) n++;
  return `${MADE_NAMES[kind]} ${n}`;
}

/** What a new part keeps clear of, in the stock's mm: the boxes of the parts and of the drawn shapes. A part's own shapes are the part. */
function taken(design: Design): Box[] {
  const boxes = (design.models ?? []).map(modelBox);
  const { scale, mirror, width } = design;
  for (const region of design.regions) {
    if (region.feature || region.outer.length === 0) continue;
    const box: Box = [Infinity, Infinity, -Infinity, -Infinity];
    for (const [x, y] of region.outer) {
      const across = (mirror ? width - x : x) * scale;
      box[0] = Math.min(box[0], across);
      box[1] = Math.min(box[1], y * scale);
      box[2] = Math.max(box[2], across);
      box[3] = Math.max(box[3], y * scale);
    }
    boxes.push(box);
  }
  return boxes;
}

/**
 * Where a box `w` by `h` goes on a page with `boxes` on it: the first place at least 5 mm inside the page and 6 mm from every box,
 * across from the left, in the row through the middle first and then in the rows nearest it. Null where there is none. The rows
 * tried are the middle one, the lowest and highest inside the page and those just over and under every box: a row with room for the
 * box has room in one of them too. `onAxis`: a place on a bar's axis, which is in the middle row alone, however thin the bar.
 */
function freePlace(w: number, h: number, page: [number, number], boxes: Box[], onAxis: boolean): [number, number] | null {
  const [most, top] = [page[0] - MARGIN - w, page[1] - MARGIN - h];
  if (most < MARGIN - HAIR || (!onAxis && top < MARGIN - HAIR)) return null;
  const middle = (page[1] - h) / 2;
  const across = [...boxes].sort((a, b) => a[0] - b[0]);
  const rows = onAxis
    ? [middle]
    : [middle, MARGIN, top, ...boxes.flatMap((box) => [box[3] + CLEAR, box[1] - CLEAR - h])]
        .filter((y) => y >= MARGIN - HAIR && y <= top + HAIR)
        .sort((a, b) => Math.abs(a - middle) - Math.abs(b - middle) || a - b);
  let before = NaN;
  for (const y of rows) {
    if (y === before) continue;
    before = y;
    let x = MARGIN;
    for (const [x0, y0, x1, y1] of across) {
      if (y0 >= y + h + CLEAR - HAIR || y1 <= y - CLEAR + HAIR) continue;
      if (x0 >= x + w + CLEAR - HAIR) break;
      x = Math.max(x, x1 + CLEAR);
    }
    if (x <= most + HAIR) return [x, y];
  }
  return null;
}

/** Where the lower left corner of a new part's box is asked to be, mm; what is not named is as the free place has it. */
export interface At {
  x?: number;
  y?: number;
}

/**
 * The part of `model`, standing with `up` up, placed in the drawing of `project`, which is normalised or not at all: on the stock's
 * bottom, where there is room, else in the middle of the page. One lying along a bar (`up` +x) has its middle on the bar's axis, so
 * that a lathe step can cut it as it comes; where `at` has it beside the axis it lies on the bottom. `room` is false where its box
 * lies over another's, a part's or a drawn shape's. A project without a drawing gets its page from the part.
 */
function placeAt(model: NewModel, kind: MadeKind, project: Pick<Project, "design" | "base">, up: Up, at: At = {}): { design: Design; placed: PlacedModel; room: boolean } {
  const size = stoodSize(model.size, up);
  // As the material is held now: the 4th axis may have been switched off since the part was asked for.
  const onAxis = up === "+x" && project.base.held === "axis";
  const name = madeName(kind, project.design?.models ?? []);
  const design: Design = project.design ?? { sourceName: name, width: size[0] + 2 * PAGE_MARGIN, height: size[1] + 2 * PAGE_MARGIN, scale: 1, mirror: false, regions: [] };
  const page: [number, number] = [design.width * design.scale, design.height * design.scale];
  const middle: [number, number] = [(page[0] - size[0]) / 2, (page[1] - size[1]) / 2];
  const boxes = taken(design);
  const found = boxes.length === 0 ? middle : freePlace(size[0], size[1], page, boxes, onAxis);
  const spot = found ?? middle;
  const models = design.models ?? [];
  const laid: PlacedModel = {
    id: models.reduce((most, other) => Math.max(most, other.id), 0) + 1,
    fingerprint: model.fingerprint,
    name,
    up,
    at: [tidy(at.x ?? spot[0]), tidy(at.y ?? spot[1])],
    size,
  };
  const centred = onAxis ? putOnAxis(laid, page[1], project.base.thickness) : laid;
  const placed = Math.abs(centred.at[1] - laid.at[1]) <= NEAR_AXIS ? centred : laid;
  const [x0, y0, x1, y1] = modelBox(placed);
  const over = boxes.some((box) => box[0] < x1 - HAIR && box[2] > x0 + HAIR && box[1] < y1 - HAIR && box[3] > y0 + HAIR);
  return { design: { ...design, models: [...models, placed] }, placed, room: !over };
}

/**
 * Where a shape would be added to the project now, and whether there is room for it there: the part as it would be, but for its
 * fingerprint, which is not worked out. Quick enough to be asked at every key typed. The shape is one `madeFault` has nothing
 * against.
 */
export function placeMade(shape: MadeShape, project: Pick<Project, "design" | "base">): { placed: PlacedModel; room: boolean } {
  const { placed, room } = placeAt({ fingerprint: "", name: "", size: madeBox(shape) }, shape.kind, project, madeUp(shape.kind, project));
  return { placed, room };
}

/** The shape as `addMade` brings it in: its file, and how that differs from a file of the user's. Fails for sizes that are none. */
export function madeAs(given: MadeShape, project: Pick<Project, "design" | "base">, at?: At): { file: { name: string; bytes: Uint8Array }; as: BringAs } {
  const shape = madeShape(given.kind, madeValues(given));
  const fault = madeFault(shape);
  if (fault) throw new Error(fault);
  // Kept as it was asked for: the part's shapes are found for this side up, which must not change before it is placed.
  const up = madeUp(shape.kind, project);
  const name = madeName(shape.kind, project.design?.models ?? []);
  // Whether it lies over what is there, as it was placed.
  let over = false;
  return {
    file: { name, bytes: stepOfMade(shape) },
    as: {
      place: (model, now) => {
        const got = placeAt(model, shape.kind, { base: now.base, design: now.design && normaliseDesign(now.design) }, up, at);
        over = !got.room;
        return got;
      },
      elsewhere: `${name} was not added: another project was opened meanwhile.`,
      said: (placed) => `${placed.name}: ${madeWords(shape)}.${over ? " It lies over what is there." : ""}`,
      // It lies on the bar's axis by its making: that it is off the bottom is no news.
      quiet: up === "+x" ? ["lifted"] : [],
      again: true,
    },
  };
}

/** Adds a cuboid or a cylinder of typed size to the open project, as one step to undo: see `bringModel`, whose answer it gives. */
export async function addMade(shape: MadeShape, to: Bringing, watch?: BringWatch, at?: At): Promise<Brought> {
  const { file, as } = madeAs(shape, to.project(), at);
  return bringModel(file, to, watch, as);
}
