// For a test that holds how much work a thing does. The tests share the machine with builds of the core, where a time says
// little: what is counted instead is how often the lists it works through are read.

/**
 * `list` as it is to whoever reads it, with `count` told of every read of an entry. Past `count.most` reads it throws, so
 * that work gone far over fails at once and says so, and does not run on through every read.
 */
export function counted<T extends ArrayLike<unknown>>(list: T, count: { reads: number; most: number }): T {
  return new Proxy(list, {
    get(target, key) {
      if (typeof key === "string" && /^\d+$/.test(key) && ++count.reads > count.most) throw new Error(`more than ${count.most} reads`);
      // Read off the list itself: a typed array's `length` cannot be asked through the proxy.
      return Reflect.get(target, key);
    },
  });
}
