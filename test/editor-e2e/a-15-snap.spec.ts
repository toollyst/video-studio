import type { Page } from "@playwright/test";
import { covers, expect, onlyIn, test, thereAndBack } from "./a-app.ts";
import type { EditorA, Place } from "./a-editor.ts";

/** "Snap": what a hand moves goes to something exact that is near. */
onlyIn("new");

test.beforeEach(async ({ a }) => {
  await a.add("Box", "Red");
  await a.chooseNamed("Red");
});

const off = (x: number, step: number) => Math.abs(x / step - Math.round(x / step)) * step;
/** Pulls the thing itself, and not one of its arrows. `keys` are held after it was taken. */
async function pull(page: Page, a: EditorA, [right, down]: readonly [number, number], keys = "") {
  const at = await a.shows("picture");
  const [x, y] = [at.x + at.width / 2, at.y + at.height * 0.72];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 8, y, { steps: 3 });
  if (keys) await page.keyboard.down(keys);
  await page.mouse.move(x + right, y + down, { steps: 12 });
  await page.waitForTimeout(150);
  await page.mouse.up();
  if (keys) await page.keyboard.up(keys);
  await page.waitForTimeout(300);
}

for (const step of [0.1, 0.5, 1])
  test(`Steps of ${step} m: it stops only there`, async ({ a }) => {
    await a.press("Snap");
    await a.toggle("To others");
    await a.pick("Steps", `${step} m`);
    const before = await a.project();
    await a.grab("move x", [93, 0]);
    const [x, y, z] = await a.where();
    expect(x).toBeGreaterThan(0.5);
    expect(off(x, step), `${x} is a step of ${step}`).toBeLessThan(0.001);
    expect([y, z], "nothing else").toEqual([0.5, 0]);
    covers("view.snap");
    await thereAndBack(a, before);
  });
test("without steps and others it stops where the hand is", async ({ a }) => {
  await a.press("Snap");
  await a.toggle("To others");
  expect(await a.choice("Steps")).toBe("None");
  await a.grab("move x", [93, 0]);
  const [x] = await a.where();
  expect(x).toBeGreaterThan(1);
  expect(off(x, 0.1)).toBeGreaterThan(0.005);
});
test("Ctrl turns it round as long as it is down", async ({ a, page }) => {
  await a.press("Snap");
  await a.toggle("To others");
  await a.pick("Steps", "1 m");
  await pull(page, a, [100, 0]);
  const [x] = await a.where();
  expect(x).toBeGreaterThan(0.5);
  expect(off(x, 1), `${x} is a whole meter`).toBeLessThan(0.001);
  await a.undo();
  await pull(page, a, [100, 0], "Control");
  const [free] = await a.where();
  expect(free).toBeGreaterThan(0.5);
  expect(off(free, 1), `${free} is no whole meter`).toBeGreaterThan(0.02);
});

test.describe("With another one beside it", () => {
  test.beforeEach(async ({ a }) => {
    await a.add("Box", "Blue");
    await a.chooseNamed("Blue");
    await a.write("x", "3");
    await a.chooseNamed("Red");
  });
  const pulled = async (a: EditorA): Promise<Place> => {
    await a.grab("move x", [141, 0]);
    return a.where();
  };
  test("To others: its side comes exactly to the side of the other one", async ({ a }) => {
    await a.press("Snap");
    expect(await a.isOn("To others")).toBe(true);
    const before = await a.project();
    const [x] = await pulled(a);
    expect(x, "0.5 m of each between the middles").toBeCloseTo(2, 4);
    await thereAndBack(a, before);
  });
  test("To others off: it does not", async ({ a }) => {
    await a.press("Snap");
    await a.toggle("To others");
    const [x] = await pulled(a);
    expect(Math.abs(x - 2)).toBeGreaterThan(0.005);
    expect(x).toBeGreaterThan(1.5);
  });
});

for (const onto of [true, false])
  test(`Onto what is there ${onto ? "on: it comes to stand on it" : "off: it stays as high as it is"}`, async ({
    a,
    page,
  }) => {
    await a.add("Box", "Low");
    await a.chooseNamed("Low");
    await a.write("height", "0.2");
    await a.write("y", "0.1");
    await a.write("depth", "3");
    await a.write("width", "2");
    await a.write("x", "2.2");
    await a.chooseNamed("Red");
    await a.press("Snap");
    if (onto) await a.toggle("Onto what is there");
    expect(await a.isOn("Onto what is there")).toBe(onto);
    const before = await a.project();
    await pull(page, a, [150, 40]);
    const [x, y] = await a.where();
    expect(x).toBeGreaterThan(1);
    if (onto) expect(y).toBeCloseTo(0.7, 2);
    else expect(y).toBeCloseTo(0.5, 2);
    await thereAndBack(a, before);
  });
