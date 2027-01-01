import { expect, known, onlyIn, test } from "./a-app.ts";

/** What was repaired once, each tried again in more ways than it was found in. */
onlyIn("new");

const SECOND = 705_600_000;

test.describe("The first visit", () => {
  test.describe.configure({ timeout: 300_000 });

  /** Whether the film of the example goes on, in a browser that was never here. */
  for (const how of ["nothing is pressed", '"Open the example" is pressed at once'])
    test(`the example plays when ${how}`, async ({ browser, baseURL }) => {
      let stands = 0;
      for (let i = 0; i < 6; i++) {
        const context = await browser.newContext({ ...(baseURL ? { baseURL } : {}) });
        const page = await context.newPage();
        await page.goto("");
        const open = page.getByRole("button", { name: "Open the example", exact: true });
        await expect(page.locator("main[data-state=ready]")).toBeVisible({ timeout: 60_000 });
        if (how.includes("at once")) await open.click();
        const frame = page.getByLabel("Frame", { exact: true }).first();
        const plays = expect.poll(async () => Number(await frame.inputValue()), {
          timeout: 30_000,
        });
        await plays.toBeGreaterThan(5).catch(() => stands++);
        await context.close();
      }
      if (stands > 0 && how.includes("at once")) known(315);
      expect(stands, "how often it stands at its first frame, of 6").toBe(0);
    });
});

test("#291 what goes along with something that looks along its path stays as it is", async ({
  a,
  page,
}) => {
  for (const name of ["Red", "Blue", "Green"]) await a.add("Box", name);
  await a.chooseNamed("Green");
  await a.write("x", "1.5");
  await a.chooseNamed("Red");
  await a.write("x", "-1.5");
  await a.write("turn x", "30");
  await a.write("turn y", "20");
  await a.chooseNamed("Blue");
  await a.toSecond(2);
  await page.locator('[data-panel=values] [data-do="motion.setPointAt"]').first().click();
  await a.choose([0.7, 0.7]);
  await a.toSecond(1);
  await a.attach("Green", "Blue");

  const { placements, entities } = await a.outline();
  const idOf = (name: string) => {
    const entity = entities.find((one: { name: string }) => one.name === name)?.id;
    return placements.find((one: { entity: string }) => one.entity === entity)?.id;
  };
  const places = async (name: string) => {
    const all: number[] = [];
    for (const second of [0, 1, 1.5, 2]) {
      const is = await a.ask("where", { placement: idOf(name), t: second * SECOND });
      all.push(...is.p, ...is.facing);
    }
    return all;
  };
  const isNear = (is: number[], was: number[], what: string) => {
    expect(was, "the control: there are places").toHaveLength(24);
    for (const [i, one] of is.entries()) expect(one, `${what}, ${i}`).toBeCloseTo(was[i] ?? 9, 2);
  };
  const [green, blue] = [await places("Green"), await places("Blue")];
  expect(Math.abs((blue[0] ?? 0) - (blue[18] ?? 0)), "the control: Blue moves").toBeGreaterThan(
    0.2,
  );

  await a.attach("Blue", "Red");
  isNear(await places("Green"), green, "Green");
  const now = await places("Blue");
  const at = (all: number[]) => all.filter((_, i) => i % 6 < 3);
  for (const [i, one] of at(now).entries()) expect(one, "Blue").toBeCloseTo(at(blue)[i] ?? 9, 2);
  // Nobody can help that Blue is turned otherwise then, but the page says it.
  await expect.poll(() => a.words("page")).toContain("it looks where its path goes");

  await a.undo();
  isNear(await places("Green"), green, "Green, undone");
  isNear(await places("Blue"), blue, "Blue, undone");
});

test("#295 what was said about a wrong answer goes away with the right one", async ({
  a,
  page,
}) => {
  const said = page.getByText(/is no size of a file/);
  const choose = async (size: string) => {
    await page.keyboard.press("Control+k");
    await page.keyboard.type("Choose the kind of video file");
    // The list follows what is typed.
    await page.waitForTimeout(600);
    await page.keyboard.press("Enter");
    await page.waitForTimeout(500);
    await page.keyboard.press("Enter");
    await page.waitForTimeout(500);
    await a.answer(size);
  };
  for (const [wrong, right] of [
    ["nonsense", "small"],
    ["silly", "large"],
  ] as const) {
    await choose(wrong);
    await expect(said.first()).toContainText(wrong);
    await choose(right);
    await expect(said).toHaveCount(0);
  }
  // Something else that is done has not corrected it.
  await choose("nonsense");
  await expect(said.first()).toBeVisible();
  await a.press("Guides");
  await page.waitForTimeout(500);
  await expect(said.first()).toBeVisible();
});
