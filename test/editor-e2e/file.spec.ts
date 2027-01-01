import { expect, known, type Part, picture, test } from "./app.ts";

/** The ground in front of the traveller of the example, where the lantern shines. */
const GROUND: Part = [0.65, 0.87, 0.73, 0.97];

test("the file looks like the screen", async ({ look, file }) => {
  const was = await look("screen");
  const is = await file("Draft");
  picture.hasContent(is);
  picture.isAsBright(is, was);
});

test("every quality of the file has the same light", async ({ file }) => {
  test.setTimeout(400_000);
  const draft = await file("Draft");
  picture.isAsBright(await file("Fast"), draft);
});

test("the lantern lights the ground, in every quality, without dots", async ({ file, kind }) => {
  test.skip(kind === "new", "only the example has a lantern");
  test.setTimeout(400_000);
  const draft = await file("Draft", GROUND);
  const fast = await file("Fast", GROUND);
  // #222, repaired
  // Red and green light, and not only the evening.
  expect(draft.mean, "Draft: the ground is not lit").toBeGreaterThan(20);
  picture.isAsBright(fast, draft);
  // Points beside each other are alike in light that becomes less evenly.
  const steps = fast.rgb.filter((_, i) => i % 3 === 0);
  const rough = steps.slice(1).reduce((sum, x, i) => sum + Math.abs(x - (steps[i] ?? 0)), 0);
  expect(rough / steps.length, "Fast: dots in the light").toBeLessThan(3);
});

test("the light of the lantern gets weaker without an edge", async ({ file, kind }) => {
  test.skip(kind === "new", "only the example has a lantern");
  test.setTimeout(400_000);
  // Ground left of the lantern, from top to bottom, where no shadow of anything falls.
  const is = await file("Draft", [0.57, 0.8, 0.6, 0.86]);
  const rows = Array.from({ length: 90 }, (_, y) => {
    const red = is.rgb.slice(y * 160 * 3, (y + 1) * 160 * 3).filter((_, i) => i % 3 === 0);
    return red.reduce((a, b) => a + b) / red.length;
  });
  const falls = rows.slice(6).map((x, y) => x / (rows[y] ?? x));
  expect(Math.max(...rows), "the control: it is lit").toBeGreaterThan(40);
  known(251);
  expect(Math.min(...falls), "how much is left a few points further").toBeGreaterThan(0.8);
});
