// The two pointer kits, and what both do with a drag. No window is needed: the keys are heard by a stand-in.
import * as THREE from "three";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../core/client", () => ({ core: {} }));

import { dragHeld, editMode, setEditMode, tookClick, type HandleDrag } from "../../state/editMode";
import { dragHolder } from "./drag";
import { tagBox, useHandleDrag, type StartDrag } from "./Handle2D";
import { bodyPointer, handlePointer, meshPoser } from "./scene";

/** A window that keeps its key listeners, and a key pressed on it. */
function keyboard() {
  const heard = new Set<(e: object) => void>();
  const window = {
    addEventListener: (_: string, told: (e: object) => void) => void heard.add(told),
    removeEventListener: (_: string, told: (e: object) => void) => void heard.delete(told),
  };
  let stopped = false;
  const press = (key: string) => {
    stopped = false;
    for (const told of [...heard]) told({ key, preventDefault: () => undefined, stopImmediatePropagation: () => void (stopped = true) });
    return stopped;
  };
  return { window: window as unknown as Window, press, heard };
}

/** A drag that writes down what is done to it. */
function drag() {
  const done: string[] = [];
  const held: HandleDrag = { move: (at, keys) => void done.push(`move ${at}${keys.shift ? " shift" : ""}`), release: () => void done.push("release"), cancel: () => void done.push("back") };
  return { done, held };
}

let keys = keyboard();
beforeEach(() => {
  keys = keyboard();
  vi.stubGlobal("window", keys.window);
  vi.stubGlobal("document", { activeElement: null });
  setEditMode("move");
});
afterEach(() => {
  setEditMode(null);
  vi.unstubAllGlobals();
});

describe("a drag held", () => {
  const taken = () => {
    const holder = dragHolder(() => keys.window);
    const one = drag();
    let over = 0;
    let ended = () => undefined as void;
    expect(holder.take(1, "t", (end) => ((ended = end), one.held), () => over++)).toBe(true);
    return { holder, ...one, over: () => over, ended: () => ended() };
  };
  /** Nothing is left of it. */
  const gone = (of: ReturnType<typeof taken>) => {
    expect([of.holder.held(), dragHeld(), keys.heard.size, of.over()]).toEqual([null, false, 0, 1]);
  };

  it("is moved and released by its own pointer alone", () => {
    const one = taken();
    one.holder.move(2, [1, 1], {});
    expect(one.holder.release(2)).toBe(false);
    one.holder.move(1, [3, 4], { shift: true });
    expect(one.holder.release(1)).toBe(true);
    expect(one.done).toEqual(["move 3,4 shift", "release"]);
    gone(one);
  });

  it("is put back by a cancel, by Escape, which goes no further, and by a change of mode", () => {
    for (const end of [
      (one: ReturnType<typeof taken>) => void one.holder.cancel(1),
      () => {
        expect(keys.press("r")).toBe(false);
        expect(keys.press("Escape")).toBe(true);
        expect(editMode()).toBe("move");
      },
      () => setEditMode("rotate"),
    ]) {
      setEditMode("move");
      const one = taken();
      end(one);
      expect(one.done).toEqual(["back"]);
      gone(one);
      expect(one.holder.release(1)).toBe(false);
    }
  });

  it("is let go of when it ends by itself, and a second is not taken while one is held", () => {
    const one = taken();
    expect(one.holder.take(2, "u", () => drag().held)).toBe(false);
    one.ended();
    expect(one.done).toEqual([]);
    gone(one);
  });

  it("is not held where none is made", () => {
    const holder = dragHolder(() => keys.window);
    expect(holder.take(1, null, () => null)).toBe(false);
    expect([dragHeld(), keys.heard.size]).toEqual([false, 0]);
  });
});

/** A canvas that hears what is dispatched on it, held by the view `view`. */
function canvas(view?: object) {
  const target = Object.assign(new EventTarget(), {
    parentElement: view,
    style: { cursor: "" },
    clientWidth: 200,
    clientHeight: 100,
    getBoundingClientRect: () => ({ left: 0, top: 0 }),
    setPointerCapture: () => undefined,
  });
  const send = (type: string, x = 0, y = 0) => {
    const event = Object.assign(new Event(type), { pointerId: 1, button: 0, clientX: x, clientY: y, shiftKey: false, ctrlKey: false, metaKey: false });
    target.dispatchEvent(event);
    return event;
  };
  return { element: target as unknown as HTMLCanvasElement, send };
}

describe("the pointer on a handle in 3D", () => {
  const made = () => {
    const at = canvas();
    const one = drag();
    const controls = { enabled: true };
    let ended = 0;
    const pointer = handlePointer({
      canvas: at.element,
      controls: controls as never,
      mode: "move",
      tip: () => null,
      local: (e) => [e.clientX, e.clientY],
      over: () => "handle",
      take: () => one.held,
      began: () => undefined,
      ended: () => ended++,
    });
    at.send("pointerdown");
    expect([pointer.held(), controls.enabled, dragHeld()]).toEqual(["handle", false, true]);
    return { ...at, ...one, pointer, controls, ended: () => ended };
  };

  it("releases it, and puts it back on a cancel, a lost capture, Escape and being made anew", () => {
    for (const [end, how] of [
      [(m: ReturnType<typeof made>) => void m.send("pointerup"), "release"],
      [(m: ReturnType<typeof made>) => void m.send("pointercancel"), "back"],
      [(m: ReturnType<typeof made>) => void m.send("lostpointercapture"), "back"],
      [() => void keys.press("Escape"), "back"],
      [(m: ReturnType<typeof made>) => m.pointer.dispose(), "back"],
    ] as const) {
      const one = made();
      end(one);
      expect(one.done).toEqual([how]);
      expect([one.pointer.held(), one.controls.enabled, dragHeld(), one.ended()]).toEqual([null, true, false, 1]);
      one.pointer.dispose();
    }
  });
});

describe("the pointer on what is selected in 3D", () => {
  const made = (drags = true) => {
    const at = canvas();
    const one = drag();
    const controls = { enabled: true };
    const begun: unknown[] = [];
    const body = bodyPointer({
      canvas: at.element,
      controls: controls as never,
      camera: new THREE.PerspectiveCamera(),
      el: {} as HTMLElement,
      mode: "move",
      drags: () => (drags ? (from) => (begun.push([from.pointer, from.shapes, from.parts]), one.held) : undefined),
      on: () => true,
      selected: () => ({ shapes: [], parts: [4] }),
    });
    return { ...at, ...one, body, controls, begun };
  };
  beforeEach(() => vi.stubGlobal("getComputedStyle", () => ({})));

  it("begins the drag once the press has moved, from where it was pressed, and takes the click that would follow", () => {
    const m = made();
    m.send("pointerdown", 10, 10);
    expect([m.controls.enabled, dragHeld()]).toEqual([false, false]);
    m.send("pointermove", 12, 10);
    expect(m.begun).toEqual([]);
    m.send("pointermove", 20, 10);
    expect(m.begun).toEqual([[[10, 10], [], [4]]]);
    expect(tookClick(m.send("pointerup", 20, 10))).toBe(true);
    expect(m.done).toEqual(["move 20,10", "release"]);
    expect([m.controls.enabled, dragHeld()]).toEqual([true, false]);
  });

  it("leaves a press let go at once to the view", () => {
    const m = made();
    m.send("pointerdown", 10, 10);
    expect(tookClick(m.send("pointerup", 11, 10))).toBe(false);
    expect([m.begun, m.controls.enabled]).toEqual([[], true]);
  });

  it("puts the drag back on Escape and takes the release after it", () => {
    const m = made();
    m.send("pointerdown", 10, 10);
    m.send("pointermove", 20, 10);
    keys.press("Escape");
    expect(tookClick(m.send("pointerup", 20, 10))).toBe(true);
    expect(m.done).toEqual(["move 20,10", "back"]);
    expect(m.controls.enabled).toBe(true);
  });

  it("does nothing for a mode without such a drag", () => {
    const m = made(false);
    m.send("pointerdown", 10, 10);
    m.send("pointermove", 20, 10);
    expect([m.begun, m.controls.enabled]).toEqual([[], true]);
  });
});

describe("the pointer on a handle in the flat drawing", () => {
  const made = () => {
    let listen!: ReturnType<typeof useHandleDrag>;
    function Probe() {
      listen = useHandleDrag((x, y) => [x, y]);
      return null;
    }
    renderToStaticMarkup(<Probe />);
    const one = drag();
    const start: StartDrag = () => one.held;
    const on = listen(start);
    const event = { pointerId: 1, button: 0, clientX: 0, clientY: 0, shiftKey: false, stopPropagation: () => undefined, preventDefault: () => undefined, currentTarget: { setPointerCapture: () => undefined } } as never;
    on.onPointerDown(event);
    expect(dragHeld()).toBe(true);
    return { ...one, on, event };
  };

  it("releases it, and puts it back on a cancel, a lost capture and Escape", () => {
    for (const [end, how] of [
      [(m: ReturnType<typeof made>) => m.on.onPointerUp(m.event), "release"],
      [(m: ReturnType<typeof made>) => m.on.onPointerCancel(m.event), "back"],
      [(m: ReturnType<typeof made>) => m.on.onLostPointerCapture(m.event), "back"],
      [() => void keys.press("Escape"), "back"],
    ] as const) {
      const one = made();
      end(one);
      expect(one.done).toEqual([how]);
      expect([dragHeld(), keys.heard.size]).toEqual([false, 0]);
    }
  });
});

describe("a press with a number still being typed", () => {
  beforeEach(() => vi.stubGlobal("getComputedStyle", () => ({})));

  /** A field with something typed: leaving it does `taken`, as React draws what the number makes of the drawing. */
  const typed = (taken: () => void = () => undefined) => vi.stubGlobal("document", { activeElement: { blur: taken } });

  /** A scene of the view `view`, on a canvas of its own, with the pointers of a handle and of what is selected. */
  const scene = (view: object, turning = false) => {
    const at = canvas(view);
    const one = drag();
    const controls = { enabled: true };
    const begun: unknown[] = [];
    const handle = handlePointer<string>({
      canvas: at.element,
      controls: controls as never,
      mode: "move",
      tip: () => null,
      local: (e) => [e.clientX, e.clientY],
      over: (p) => (p[0] < 50 ? "handle" : null),
      take: (name, pointer) => (turning ? null : (begun.push([name, pointer]), one.held)),
      began: () => undefined,
      ended: () => undefined,
    });
    const body = bodyPointer({
      canvas: at.element,
      controls: controls as never,
      camera: new THREE.PerspectiveCamera(),
      el: {} as HTMLElement,
      mode: "move",
      drags: () => (from) => (begun.push(["body", from.pointer]), one.held),
      on: (e) => e.clientX >= 50,
      selected: () => ({ shapes: [], parts: [4] }),
    });
    // The view's own listener, after the kits.
    let passed = 0;
    at.element.addEventListener("pointerdown", () => passed++);
    const dispose = () => {
      handle.dispose();
      body.dispose();
    };
    return { ...at, ...one, handle, controls, begun, dispose, passed: () => passed };
  };
  /** Two scenes of one view, the second made as the typed number is taken. */
  const anew = () => {
    const view = {};
    const was = scene(view);
    let is!: ReturnType<typeof scene>;
    typed(() => {
      was.dispose();
      is = scene(view);
      vi.stubGlobal("document", { activeElement: null });
    });
    return { was, is: () => is };
  };

  it("begins the handle's drag in the scene the number makes, from where it was pressed", () => {
    const { was, is } = anew();
    was.send("pointerdown", 10, 10);
    expect([was.begun, was.done, was.passed()]).toEqual([[], [], 0]);
    expect([is().begun, is().handle.held(), is().controls.enabled, dragHeld()]).toEqual([[["handle", [10, 10]]], "handle", false, true]);
    is().send("pointermove", 30, 10);
    is().send("pointerup", 30, 10);
    expect([is().done, is().controls.enabled, dragHeld(), keys.heard.size]).toEqual([["move 30,10", "release"], true, false, 0]);
    is().dispose();
  });

  it("begins the drag of what is selected there too", () => {
    const { was, is } = anew();
    was.send("pointerdown", 60, 10);
    expect([is().controls.enabled, dragHeld()]).toEqual([false, false]);
    is().send("pointermove", 80, 10);
    is().send("pointerup", 80, 10);
    expect([was.begun, is().begun]).toEqual([[], [["body", [60, 10]]]]);
    expect([is().done, is().controls.enabled, dragHeld()]).toEqual([["move 80,10", "release"], true, false]);
    is().dispose();
  });

  it("leaves nothing held where the number takes the 3D view away", () => {
    for (const x of [10, 60]) {
      const one = scene({});
      typed(one.dispose);
      one.send("pointerdown", x, 10);
      one.send("pointermove", x + 20, 10);
      expect([one.begun, one.controls.enabled, dragHeld(), keys.heard.size]).toEqual([[], true, false, 0]);
    }
  });

  it("is neither an orbit nor a click on a handle where no drag can begin yet, and the next press drags", () => {
    const one = scene({}, true);
    typed();
    one.send("pointerdown", 10, 10);
    expect([one.passed(), one.controls.enabled, one.handle.held(), dragHeld()]).toEqual([0, true, null, false]);
    one.dispose();
  });

  it("does not outlive the scene once it is a drag: made anew again, the drag is put back", () => {
    const { was, is } = anew();
    was.send("pointerdown", 10, 10);
    is().dispose();
    expect([is().done, dragHeld(), is().controls.enabled]).toEqual([["back"], false, true]);
  });
});

describe("a label in the flat drawing", () => {
  it("keeps its size for short words and grows with long ones, away from the handle", () => {
    expect(tagBox(30)).toEqual({ width: 52, aside: 36 });
    expect(tagBox(100)).toEqual({ width: 116, aside: 68 });
  });
});

describe("the parts' meshes while a change is shown", () => {
  const made = () => {
    const mesh = new THREE.Mesh();
    mesh.position.set(1, 2, 3);
    const poser = meshPoser(new Map([[4, mesh]]));
    const shift = () => poser.pose([4, 9], (from) => ({ at: [from.at[0] + 10, from.at[1], from.at[2]], size: [2, 2, 2] }));
    return { mesh, poser, shift };
  };

  it("are counted from rest at each pose, and put back", () => {
    const { mesh, poser, shift } = made();
    shift();
    shift();
    expect(mesh.position.toArray()).toEqual([11, 2, 3]);
    poser.end("back");
    expect([mesh.position.toArray(), mesh.scale.toArray()]).toEqual([[1, 2, 3], [1, 1, 1]]);
  });

  it("are left where a kept change has them, which is then where they rest", () => {
    const { mesh, poser, shift } = made();
    shift();
    poser.end("kept");
    shift();
    expect(mesh.position.toArray()).toEqual([21, 2, 3]);
    poser.end("back");
    expect(mesh.position.toArray()).toEqual([11, 2, 3]);
  });
});
