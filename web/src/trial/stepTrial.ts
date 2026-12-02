// The page of the trial of the 3D plan (docs/design/3d-plan.md, stage 0):
// a STEP file read in a worker in the browser, and the core's areas worked
// out there. Not part of the app: the page is step-trial.html, which the
// dev server serves and the build leaves out.
//
//   /step-trial.html                      choose a file
//   /step-trial.html?file=<address>       read the file at that address
//   &up=auto|z|-z|y|-y|x|-x               which way is up (a plus sign in an address is written %2B, or left out)
//   &deflection=0.01                      how far a triangle may lie off the true surface, mm
//   &hill=500                             also time a hill of 500 by 500 squares

import init, { ModelAreas } from "../wasm/inlay_wasm";
import type { ReadAnswer, ReadReply, ReadRequest } from "./readerWorker";
import { DEFLECTION, UPS, deflectionOf, upOf } from "../model/turn";

interface AreaSummary {
  area: number;
  open: boolean;
  islands: number;
  points: number;
}

const out = document.getElementById("out") as HTMLPreElement;
const results: Record<string, unknown> = {};
const say = (line: string) => {
  out.textContent += line + "\n";
};
const ms = (n: number) => (n < 10 ? n.toFixed(1) : n.toFixed(0)) + " ms";
const mb = (n: number) => (n / 1048576).toFixed(1) + " MB";

const reader = new Worker(new URL("./readerWorker.ts", import.meta.url), { type: "module" });
// Each read waits under a number of its own, which the worker gives back:
// a second file chosen while the first is read is not shown the first's answer.
const waiting = new Map<number, { resolve: (answer: ReadAnswer) => void; reject: (error: Error) => void }>();
let asked = 0;
reader.onmessage = (event: MessageEvent<ReadReply>) => {
  const reply = event.data;
  const one = waiting.get(reply.id);
  waiting.delete(reply.id);
  if ("answer" in reply) one?.resolve(reply.answer);
  else one?.reject(new Error(reply.error));
};
reader.onerror = (event) => {
  for (const one of waiting.values()) one.reject(new Error(event.message || "the reader's worker failed"));
  waiting.clear();
};

function read(request: Omit<ReadRequest, "id">): Promise<ReadAnswer> {
  return new Promise((resolve, reject) => {
    const id = ++asked;
    waiting.set(id, { resolve, reject });
    reader.postMessage({ ...request, id } satisfies ReadRequest);
  });
}

/** The core's areas on `triangles`: the model, its flat heights, and the areas at each of `heights` or at the flat ones. */
function areas(label: string, triangles: Float32Array, margin: number, heights?: number[]) {
  let t = performance.now();
  const model = new ModelAreas(triangles);
  try {
    const made = performance.now() - t;
    t = performance.now();
    const flat = Array.from(model.flatHeights());
    const found = performance.now() - t;
    say(`${label}: ${triangles.length / 9} triangles; model ${ms(made)}, flat heights ${ms(found)}: ${flat.map((h) => +h.toFixed(3)).join(", ") || "none"}`);
    const times: number[] = [];
    const counts: number[] = [];
    for (const height of heights ?? flat) {
      t = performance.now();
      const at = JSON.parse(model.areasAt(height, margin)) as AreaSummary[];
      times.push(performance.now() - t);
      counts.push(at.length);
      if (!heights)
        say(`  at ${+height.toFixed(3)}: ${at.length} area(s) in ${ms(times[times.length - 1])}: ${at.map((a) => `${a.area.toFixed(1)}${a.open ? " open" : ""}${a.islands ? ` with ${a.islands} island(s)` : ""}`).join("; ")}`);
    }
    const total = times.reduce((a, b) => a + b, 0);
    if (heights) say(`  areas at ${heights.length} height(s): ${ms(total)} in all, ${counts.reduce((a, b) => a + b, 0)} areas; the first ${ms(times[0])}`);
    results[label] = { triangles: triangles.length / 9, made, found, flat, times, counts, total };
  } finally {
    model.free();
  }
}

/** The hill the core's own timing test uses: `cells` squares along each edge of 150 mm. */
function hill(side: number, cells: number): Float32Array {
  const step = side / cells;
  const at = (i: number, j: number) => {
    const [x, y] = [i * step, j * step];
    const [dx, dy] = [x - side / 2, y - side / 2];
    return [x, y, 5 + 5 * Math.exp(-(dx * dx + dy * dy) / ((side * side) / 12)) + 0.2 * Math.sin(x * 0.9) * Math.cos(y * 0.7)];
  };
  const triangles = new Float32Array(cells * cells * 18);
  let n = 0;
  for (let j = 0; j < cells; j++)
    for (let i = 0; i < cells; i++)
      for (const [a, b] of [[i, j], [i + 1, j], [i + 1, j + 1], [i, j], [i + 1, j + 1], [i, j + 1]]) {
        triangles.set(at(a, b), n);
        n += 3;
      }
  return triangles;
}

/** The most squares along a hill's edge: more is more triangles than a browser's memory takes kindly. */
const MOST_HILL = 1000;

/** How many runs were started. A run that is no longer the last one writes nothing more. */
let runs = 0;

async function run(text: string, name: string) {
  const mine = ++runs;
  const query = new URLSearchParams(location.search);
  out.textContent = "";
  say(`${name}: ${(text.length / 1024).toFixed(0)} KB`);
  const up = upOf(query.get("up"));
  if (up === null) throw new Error(`up is auto or one of ${UPS.join(", ")}, not "${query.get("up")}"`);
  const deflection = deflectionOf(query.get("deflection"));
  if (deflection === null) throw new Error(`deflection is a number from ${DEFLECTION.least} to ${DEFLECTION.most} mm, not "${query.get("deflection")}"`);
  // A wrong address is answered by the dev server with the app's own page.
  if (!text.trimStart().startsWith("ISO-10303-21")) throw new Error("this is not a STEP file: it does not begin with ISO-10303-21");

  const answer = await read({ text, up, deflection });
  // Another file was chosen meanwhile: the page is that one's now.
  if (mine !== runs) return;
  say(`reader, in its worker: start ${ms(answer.took.start)}, read ${ms(answer.took.read)}, triangles ${ms(answer.took.triangles)}; its memory ${mb(answer.memory)}`);
  say(`bodies ${answer.bodies}, faces ${answer.faces} (${Object.entries(answer.kinds).map(([k, n]) => `${n} ${k}`).join(", ")}), edges ${answer.edges}`);
  say(`size ${answer.size.map((n) => +n.toFixed(2)).join(" x ")} mm in the file's x, y, z; up ${answer.up}`);
  results.reader = { ...answer, triangles: answer.triangles.length / 9 };

  await init();
  if (mine !== runs) return;
  areas("the part", answer.triangles, 3);
  const cells = Math.min(Math.max(Math.floor(Number(query.get("hill") ?? 0)) || 0, 0), MOST_HILL);
  if (cells > 0) {
    const triangles = hill(150, cells);
    areas(`a hill of ${cells} by ${cells}`, triangles, 3, [7]);
    areas(`the same at twenty heights`, triangles, 3, Array.from({ length: 20 }, (_, i) => 10 - 0.25 * i));
  }
  say("done");
  (window as unknown as { trial: unknown }).trial = results;
}

/** Says that a run failed, unless another run has taken the page since. */
const failed = (run: number) => (error: unknown) => {
  if (run === runs) say(`FAILED: ${error instanceof Error ? error.message : String(error)}`);
};
const fail = (error: unknown) => failed(runs)(error);

(document.getElementById("file") as HTMLInputElement).onchange = (event) => {
  const file = (event.target as HTMLInputElement).files?.[0];
  if (!file) return;
  // The run this file's text will start is the next one.
  file.text().then((text) => {
    const next = runs + 1;
    return run(text, file.name).catch(failed(next));
  }, fail);
};

const address = new URLSearchParams(location.search).get("file");
if (address)
  fetch(address)
    .then((response) => (response.ok ? response.text() : Promise.reject(new Error(`${address}: ${response.status}`))))
    .then((text) => run(text, address))
    .catch(fail);
