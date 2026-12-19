import { expect, test } from "vitest";

// The limit is set once, in vite.config.ts. Under vitest's own 5 s, sound tests of 2 to 4 s
// timed out now and then on a machine that was also building the core.
test("a test of the page is given 30 s before it is called stuck", ({ task }) => {
  expect(task.timeout).toBe(30_000);
});
