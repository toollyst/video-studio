import { expect, onlyIn, picture, same, test, thereAndBack } from "./a-app.ts";

/** The example has cameras, layers, swarms and people that a new project does not have. */
onlyIn("example");

const CAMERAS = ["Wide", "Over the shoulder", "From below", "Sunrise"];

test.describe("Cameras of the example", () => {
  test("each button looks through its own camera", async ({ a, look, page }) => {
    await a.goTo("shoot");
    const before = await a.project();
    const buttons = page.locator("[data-panel=cameras]").getByRole("button");
    const seen = [];
    for (const name of CAMERAS.slice(0, 3)) {
      const its = buttons.filter({ hasText: name }).first();
      await its.click();
      await expect(its).toHaveAttribute("aria-pressed", "true");
      const is = await look(name);
      picture.hasContent(is);
      for (const other of seen) picture.hasChanged(is, other);
      seen.push(is);
    }
    await same(a, before, "looking changes nothing");
  });
});

test.describe("What is made, in the library of the example", () => {
  const MADE = ["Ground", "Hill", "Ring", "Stairs", "Stone", "Swarm 1", "Traveller"];
  for (const name of MADE)
    test(`${name} is chosen in the library, and its values are those of it`, async ({
      a,
      page,
    }) => {
      const before = await a.project();
      await a.chooseMade(name);
      await expect(page.locator("[data-panel=values]")).toContainText(name);
      await same(a, before);
    });
});

test.describe("What stands in the scene of the example", () => {
  const STANDS = ["Traveller", "Inner ring", "Stairs", "Stone", "Hill", "Swarm 1"];
  for (const name of [...STANDS, "From below", "Over the shoulder"])
    test(`${name}: 1 m more in x moves it by 1 m, and it is undone`, async ({ a }) => {
      await a.chooseNamed(name);
      expect(await a.chosen()).toHaveLength(1);
      if (await a.can("Unpin this")) await a.press("Unpin this");
      const before = await a.project();
      const [was] = await a.where();
      await a.write("x", String(Number(await a.read("x")) + 1));
      expect(await a.project()).not.toBe(before);
      await expect.poll(async () => (await a.where())[0]).toBeCloseTo(was + 1, 1);
      await thereAndBack(a, before);
      await expect.poll(async () => (await a.where())[0]).toBeCloseTo(was, 2);
    });
});

test("a value changed while the film plays: the film goes on, and the value is kept", async ({
  a,
}) => {
  await a.chooseNamed("Stone");
  const before = await a.project();
  await a.play();
  await a.write("x", "9");
  const at = await a.frame();
  await expect.poll(() => a.frame(), "it goes on").not.toBe(at);
  await a.stop();
  expect(await a.read("x")).toBe("9");
  await thereAndBack(a, before);
});
