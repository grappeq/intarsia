// The models of the projects in a folder or on a server: those a project
// names are put there after it, what could not be put is owed and tried
// again, and a model the browser lacks is fetched from there, checked.

import { describe, expect, it } from "vitest";
import type { Model } from "./modelFile";
import { checkedPlace, createFetching, createSettling, modelName, RefusedModel, RETRY_AFTER, trusted, type ModelPlace } from "./placeModels";

/** The SHA-256 of bytes as 64 hex digits: what the core's `modelFingerprint` gives. */
async function sha(bytes: Uint8Array): Promise<string> {
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes as Uint8Array<ArrayBuffer>));
  return [...digest].map((b) => b.toString(16).padStart(2, "0")).join("");
}
async function model(seed: number, name = `part ${seed}.step`): Promise<Model> {
  const bytes = new Uint8Array([0x80, 0xff, 0x00, seed, seed + 1]);
  return { fingerprint: await sha(bytes), name, bytes };
}

/** A place for the test: what it keeps, what it was asked, and whether it fails. */
function place(...kept: Model[]) {
  const models = new Map(kept.map((m) => [m.fingerprint, m.bytes]));
  const state = { asked: [] as string[][], put: [] as string[], failing: null as Error | null, lostFor: new Set<string>() };
  const it: ModelPlace & { state: typeof state; models: typeof models } = {
    state,
    models,
    lackingModels: async (fingerprints) => {
      state.asked.push(fingerprints);
      if (state.failing) throw state.failing;
      return fingerprints.filter((fingerprint) => !models.has(fingerprint));
    },
    getModel: async (fingerprint) => {
      if (state.failing) throw state.failing;
      const bytes = models.get(fingerprint);
      return bytes && { bytes };
    },
    putModel: async (m) => {
      if (state.failing || state.lostFor.has(m.fingerprint)) throw state.failing ?? new Error("the disk is full");
      state.put.push(m.fingerprint);
      models.set(m.fingerprint, m.bytes);
    },
    sweepModels: async () => [],
  };
  return it;
}

/** The browser's store for the test. */
function browser(...kept: Model[]) {
  const models = new Map(kept.map((m) => [m.fingerprint, m]));
  return {
    models,
    get: async (fingerprint: string) => models.get(fingerprint),
    put: async (m: Model) => void models.set(m.fingerprint, m),
    has: async (fingerprint: string) => models.has(fingerprint),
  };
}

describe("putting a project's models in the place it is kept in", () => {
  it("puts those the place lacks, from the browser, asking the place which those are", async () => {
    const [a, b] = [await model(1), await model(2)];
    const there = place(a);
    const settling = createSettling({ place: async () => there, browser: browser(a, b) });
    await settling.settle([a.fingerprint, b.fingerprint, b.fingerprint]);
    expect(there.state.asked).toEqual([[a.fingerprint, b.fingerprint]]);
    expect(there.state.put).toEqual([b.fingerprint]);
    expect(there.models.get(b.fingerprint)).toEqual(b.bytes);
    expect(settling.owed()).toEqual([]);
  });

  it("takes what the place said it lacks when the project was put, without asking it again", async () => {
    const [a, b] = [await model(1), await model(2)];
    const there = place();
    const settling = createSettling({ place: async () => there, browser: browser(a, b) });
    await settling.settle([a.fingerprint, b.fingerprint], [b.fingerprint]);
    expect(there.state.asked).toEqual([]);
    expect(there.state.put).toEqual([b.fingerprint]);
  });

  it("does nothing where the browser is the place", async () => {
    const a = await model(1);
    const settling = createSettling({ place: async () => null, browser: browser(a) });
    await settling.settle([a.fingerprint], [a.fingerprint]);
    expect(settling.owed()).toEqual([]);
  });

  it("passes over a model that no place has: there is nothing to put, and nothing is owed", async () => {
    const [a, b] = [await model(1), await model(2)];
    const there = place();
    const told: string[][] = [];
    const settling = createSettling({ place: async () => there, browser: browser(a), failed: (f) => told.push(f) });
    await settling.settle([a.fingerprint, b.fingerprint]);
    expect(there.state.put).toEqual([a.fingerprint]);
    expect(settling.owed()).toEqual([]);
    expect(told).toEqual([]);
  });

  it("owes what could not be put, says so once, and puts it at the next settling, of whichever project", async () => {
    const [a, b] = [await model(1), await model(2)];
    const there = place();
    const told: string[][] = [];
    const clock = { now: 0 };
    const settling = createSettling({ place: async () => there, browser: browser(a, b), failed: (f) => told.push(f), now: () => clock.now });
    there.state.lostFor.add(a.fingerprint);
    await settling.settle([a.fingerprint]);
    expect(settling.owed()).toEqual([a.fingerprint]);
    // Not said again while it is owed.
    clock.now += RETRY_AFTER;
    await settling.settle([a.fingerprint]);
    expect(told).toEqual([[a.fingerprint]]);
    there.state.lostFor.clear();
    clock.now += RETRY_AFTER;
    // Another project's save: what is owed goes along.
    await settling.settle([b.fingerprint], [b.fingerprint]);
    expect(there.state.put.sort()).toEqual([a.fingerprint, b.fingerprint].sort());
    expect(settling.owed()).toEqual([]);
    // Owed again later: said again.
    there.state.lostFor.add(b.fingerprint);
    there.models.delete(b.fingerprint);
    await settling.settle([b.fingerprint]);
    expect(told).toEqual([[a.fingerprint], [b.fingerprint]]);
  });

  it("owes all it was to ask about when the place cannot say what it lacks, and tries again when asked to", async () => {
    const a = await model(1);
    const there = place();
    const clock = { now: 0 };
    const settling = createSettling({ place: async () => there, browser: browser(a), now: () => clock.now });
    there.state.failing = new Error("the server is out of reach");
    await expect(settling.settle([a.fingerprint])).resolves.toBeUndefined();
    expect(settling.owed()).toEqual([a.fingerprint]);
    clock.now += RETRY_AFTER;
    await settling.retry();
    expect(settling.owed()).toEqual([a.fingerprint]);
    there.state.failing = null;
    clock.now += RETRY_AFTER;
    await settling.retry();
    expect(there.state.put).toEqual([a.fingerprint]);
    expect(settling.owed()).toEqual([]);
  });

  it("forgets what is owed when the place has it by now, put from elsewhere", async () => {
    const a = await model(1);
    const there = place();
    there.state.lostFor.add(a.fingerprint);
    const settling = createSettling({ place: async () => there, browser: browser(a) });
    await settling.settle([a.fingerprint], [a.fingerprint]);
    expect(settling.owed()).toEqual([a.fingerprint]);
    there.models.set(a.fingerprint, a.bytes);
    // The server says, with the next save, that it lacks nothing.
    await settling.settle([a.fingerprint], []);
    expect(settling.owed()).toEqual([]);
    expect(there.state.put).toEqual([]);
  });

  it("never fails, so that whoever kept the project keeps its token whatever becomes of its models", async () => {
    const a = await model(1);
    const settling = createSettling({
      place: async () => {
        throw new Error("no folder");
      },
      browser: browser(a),
    });
    await expect(settling.settle([a.fingerprint])).resolves.toBeUndefined();
    const broken = createSettling({
      place: async () => place(),
      browser: {
        get: async () => {
          throw new Error("browser storage failed");
        },
      },
    });
    await expect(broken.settle([a.fingerprint])).resolves.toBeUndefined();
    expect(broken.owed()).toEqual([a.fingerprint]);
  });

  it("does not owe, nor try again in this visit, a model the place refused for good, and says why", async () => {
    const [a, b] = [await model(1), await model(2)];
    const there = place();
    const told: [string[], string | undefined][] = [];
    const putModel = there.putModel;
    there.putModel = async (m) => {
      if (m.fingerprint === a.fingerprint) throw new RefusedModel("The model is too large.");
      return putModel(m);
    };
    const settling = createSettling({ place: async () => there, browser: browser(a, b), failed: (f, why) => told.push([f, why]) });
    await settling.settle([a.fingerprint, b.fingerprint], [a.fingerprint, b.fingerprint]);
    expect(settling.owed()).toEqual([]);
    expect(settling.refused()).toEqual([a.fingerprint]);
    expect(there.state.put).toEqual([b.fingerprint]);
    expect(told).toEqual([[[a.fingerprint], "The model is too large."]]);
    // The next save: the server still lacks it, and it is not put again, nor said again.
    await settling.settle([a.fingerprint], [a.fingerprint]);
    await settling.settle([a.fingerprint]);
    await settling.retry();
    expect(there.state.asked).toEqual([]);
    expect(told).toHaveLength(1);
  });

  it("tries an owed model again only a minute after it last failed, however often the place comes back within it", async () => {
    const a = await model(1);
    const there = place();
    let puts = 0;
    const putModel = there.putModel;
    there.putModel = async (m) => {
      puts++;
      return putModel(m);
    };
    const clock = { now: 1_000_000 };
    const settling = createSettling({ place: async () => there, browser: browser(a), now: () => clock.now });
    there.state.lostFor.add(a.fingerprint);
    await settling.settle([a.fingerprint], [a.fingerprint]);
    expect(puts).toBe(1);
    there.state.lostFor.clear();
    // The server's reach lost and found again ten times, and saves meanwhile, all within the minute.
    for (let i = 0; i < 10; i++) {
      clock.now += 5_000;
      await settling.retry();
      await settling.settle([a.fingerprint], [a.fingerprint]);
    }
    expect(puts).toBe(1);
    expect(settling.owed()).toEqual([a.fingerprint]);
    clock.now = 1_000_000 + RETRY_AFTER;
    await settling.retry();
    expect(puts).toBe(2);
    expect(settling.owed()).toEqual([]);
  });

  it("does not ask the place again within a minute when it could not say what it lacks", async () => {
    const a = await model(1);
    const there = place();
    there.state.failing = new Error("the folder is not connected");
    const clock = { now: 0 };
    const settling = createSettling({ place: async () => there, browser: browser(a), now: () => clock.now });
    await settling.settle([a.fingerprint]);
    clock.now += 1000;
    await settling.settle([a.fingerprint]);
    await settling.retry();
    expect(there.state.asked).toHaveLength(1);
  });

  it("settles one save after the other, so that a model is not put twice at once", async () => {
    const a = await model(1);
    const there = place();
    const settling = createSettling({ place: async () => there, browser: browser(a) });
    await Promise.all([settling.settle([a.fingerprint]), settling.settle([a.fingerprint])]);
    expect(there.state.put).toEqual([a.fingerprint]);
  });
});

describe("a model read from a place", () => {
  it("is trusted only when its bytes are what its fingerprint says", async () => {
    const a = await model(1);
    expect(await trusted(a.fingerprint, a.bytes, sha)).toBe(a.bytes);
    expect(await trusted(a.fingerprint, a.bytes.slice(1), sha)).toBeUndefined();
    const checked = checkedPlace(place(a), sha);
    expect((await checked.getModel(a.fingerprint))?.bytes).toEqual(a.bytes);
    const spoilt = place();
    spoilt.models.set(a.fingerprint, new Uint8Array([1, 2, 3]));
    expect(await checkedPlace(spoilt, sha).getModel(a.fingerprint)).toBeUndefined();
  });

  it("is named by its part where that is known, and by the start of its fingerprint where it is not", () => {
    expect(modelName("abcdef0123456789".repeat(4), "lid.step")).toBe("lid.step");
    expect(modelName("abcdef0123456789".repeat(4))).toBe("abcdef012345.step");
  });
});

describe("a model the browser does not have", () => {
  it("is fetched from the place in use, checked, and kept in the browser under its part's name", async () => {
    const a = await model(1);
    const there = place(a);
    const here = browser();
    const models = createFetching({ browser: here, place: async () => checkedPlace(there, sha), nameOf: (f) => (f === a.fingerprint ? "lid.step" : undefined) });
    expect(await models.get(a.fingerprint)).toEqual({ fingerprint: a.fingerprint, name: "lid.step", bytes: a.bytes });
    expect(here.models.get(a.fingerprint)).toEqual({ fingerprint: a.fingerprint, name: "lid.step", bytes: a.bytes });
  });

  it("is refused when the place's bytes are not what its fingerprint says, and nothing is kept", async () => {
    const a = await model(1);
    const there = place();
    there.models.set(a.fingerprint, a.bytes.slice(0, 2));
    const here = browser();
    const models = createFetching({ browser: here, place: async () => checkedPlace(there, sha) });
    expect(await models.get(a.fingerprint)).toBeUndefined();
    expect(here.models.size).toBe(0);
  });

  it("is not asked of the place when the browser has it, nor where the browser is the place", async () => {
    const a = await model(1);
    const there = place();
    there.state.failing = new Error("not to be asked");
    expect(await createFetching({ browser: browser(a), place: async () => there }).get(a.fingerprint)).toEqual(a);
    expect(await createFetching({ browser: browser(), place: async () => null }).get(a.fingerprint)).toBeUndefined();
  });

  it("is had when the browser or the place has it", async () => {
    const [a, b, c] = [await model(1), await model(2), await model(3)];
    const models = createFetching({ browser: browser(a), place: async () => place(b) });
    expect([await models.has(a.fingerprint), await models.has(b.fingerprint), await models.has(c.fingerprint)]).toEqual([true, true, false]);
  });

  it("fails as the place does when the place cannot be reached, and is named by its fingerprint where no part is known", async () => {
    const a = await model(1);
    const there = place(a);
    there.state.failing = new Error("the server is out of reach");
    const here = browser();
    const models = createFetching({ browser: here, place: async () => checkedPlace(there, sha) });
    await expect(models.get(a.fingerprint)).rejects.toThrow("out of reach");
    there.state.failing = null;
    expect((await models.get(a.fingerprint))?.name).toBe(`${a.fingerprint.slice(0, 12)}.step`);
  });

  it("fails as finding the place does, for whoever asked to say or pass over, and is had all the same where the browser has it", async () => {
    const a = await model(1);
    const lost = async () => {
      throw new Error('The folder "Inlays" has to be reconnected, under Settings, Storage.');
    };
    const models = createFetching({ browser: browser(), place: lost });
    await expect(models.get(a.fingerprint)).rejects.toThrow("reconnected");
    await expect(models.has(a.fingerprint)).rejects.toThrow("reconnected");
    const here = createFetching({ browser: browser(a), place: lost });
    expect(await here.get(a.fingerprint)).toEqual(a);
    expect(await here.has(a.fingerprint)).toBe(true);
  });

  it("is fetched once when it is asked for twice at once", async () => {
    const a = await model(1);
    const there = place(a);
    let fetches = 0;
    const counted = { ...there, getModel: async (f: string) => (fetches++, there.getModel(f)) };
    const models = createFetching({ browser: browser(), place: async () => counted });
    await Promise.all([models.get(a.fingerprint), models.get(a.fingerprint)]);
    expect(fetches).toBe(1);
  });
});
