import { expect, known, test } from "./app.ts";
import type { Kind } from "./editor.ts";

const onlyExample = (kind: Kind) => test.skip(kind === "new", "it needs what moves in the example");

/** How much later each moment is. They are all alike when everything goes together. */
const later = (now: number[], was: number[]) => now.map((at, i) => at - (was[i] ?? NaN));

test("all that something does is pulled later, and undone in one step", async ({
  editor,
  kind,
}) => {
  onlyExample(kind);
  await editor.showMoments();
  const was = await editor.moments("Outer ring");
  expect(was.length).toBeGreaterThan(1);
  await editor.pullMoments("Outer ring", 80);
  const by = later(await editor.moments("Outer ring"), was);
  expect(by[0]).toBeGreaterThan(0);
  expect(new Set(by).size, `each comes later by ${by}`).toBe(1);
  expect(await editor.undoAll()).toBe(1);
  await expect.poll(() => editor.moments("Outer ring")).toEqual(was);
});

test("pulled again and again, also when something else was chosen before", async ({
  editor,
  kind,
}) => {
  test.skip(kind === "example", "it is tried with a few things");
  await editor.add("Box", "Red");
  await editor.isThereAt("Red", "00:00:02:00", [0.3, 0.8]);
  // It stands still, and is above the box in the list only as long as it is chosen.
  await editor.chooseNamed("Floor");
  await editor.showMoments();
  let was = (await editor.moments("Red"))[0] ?? NaN;
  for (const time of ["first", "second", "third"]) {
    await editor.pullMoments("Red", 60);
    const is = (await editor.moments("Red"))[0] ?? NaN;
    if (time === "second") known(228);
    expect(is, `the ${time} pull`).toBeGreaterThan(was);
    was = is;
  }
});

test("several go together", async ({ editor, kind }) => {
  onlyExample(kind);
  await editor.showMoments();
  const names = ["Swarm 1", "Swarm 2", "Swarm 3"];
  const all = () => Promise.all(names.map((name) => editor.moments(name)));
  // The rows come a moment after the button.
  await expect.poll(async () => (await all()).flat().length).toBeGreaterThan(3);
  const was = await all();
  await editor.chooseSeveral(names);
  await editor.pullMoments("Swarm 2", 80);
  const by = (await all()).flatMap((now, i) => later(now, was[i] ?? []));
  expect(by[0]).toBeGreaterThan(0);
  expect(new Set(by).size, `they come later by ${by}`).toBe(1);
  // One step, although several were pulled.
  await editor.undo();
  await expect.poll(all).toEqual(was);
});

test("where it looks goes along with its way", async ({ editor, kind }) => {
  onlyExample(kind);
  await editor.showMoments();
  await editor.looksAheadFrom("Traveller", "00:00:05:00");
  const was = await editor.moments("Traveller");
  expect(was).toContain(300);
  await editor.pullMoments("Traveller", 80);
  const by = later(await editor.moments("Traveller"), was);
  expect(by[0]).toBeGreaterThan(0);
  known(229);
  expect(new Set(by).size, `each comes later by ${by}`).toBe(1);
});

test("chosen with a box, and no words of the page are marked", async ({ editor, kind }) => {
  onlyExample(kind);
  await editor.showMoments();
  await editor.chooseMoments("Swarm 1", "Swarm 3");
  // What is marked is pulled instead of a bar.
  const marked = await editor.markedWords();
  known(228);
  expect(marked).toBe("");
});
