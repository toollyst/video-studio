import { covers, expect, onlyIn, same, test, thereAndBack } from "./a-app.ts";

/** Keys of the film and the timeline, and that none is taken from a field. */
onlyIn("new");

test.beforeEach(async ({ a }) => {
  await a.add("Box", "Red");
  await a.chooseNothing();
});

const pressed = (page: import("@playwright/test").Page, name: string) =>
  page.getByRole("button", { name, exact: true }).first();

test("Space plays and stops", async ({ a }) => {
  await a.key("Space");
  await expect.poll(() => a.frame()).toBeGreaterThan(3);
  await a.key("Space");
  const at = await a.frame();
  await new Promise((later) => setTimeout(later, 700));
  expect(await a.frame()).toBe(at);
});
test("Alt+2 gives the shot the second camera, and it is undone", async ({ a }) => {
  await a.add("Camera", "Second");
  await a.chooseNothing();
  await a.goTo("shoot");
  const before = await a.project();
  const camera = async () => (await a.outline()).shots[0].camera;
  const was = await camera();
  await a.key("Alt+2");
  await expect.poll(camera).not.toBe(was);
  await thereAndBack(a, before);
  expect(await camera()).toBe(was);
});
test("2 at 3 s cuts to the second camera there", async ({ a }) => {
  await a.add("Camera", "Second");
  await a.chooseNothing();
  await a.goTo("shoot");
  await a.toSecond(3);
  const before = await a.project();
  await a.key("2");
  const shots = async () => (await a.outline()).shots;
  await expect.poll(async () => (await shots()).length).toBe(2);
  const [first, second] = await shots();
  expect(second.camera).not.toBe(first.camera);
  await thereAndBack(a, before);
});
test("Ctrl+B cuts the shot at this moment", async ({ a }) => {
  await a.goTo("shoot");
  await a.toSecond(3);
  const before = await a.project();
  await a.key("Control+b");
  await expect.poll(async () => (await a.outline()).shots.length).toBe(2);
  await thereAndBack(a, before);
});
test("Ctrl+K opens Find with the hand in it, and Escape closes it", async ({ a, page }) => {
  const before = await a.project();
  const count = page.getByText(/^\d+ of \d+$/);
  await expect(count).toHaveCount(0);
  await a.key("Control+k");
  await page.keyboard.type("frame rate");
  await expect(page.getByText(/Change the frame rate/).first()).toBeVisible();
  await expect(count.first()).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(count).toHaveCount(0);
  await same(a, before);
});
test("Shift+Z shows the full length of the timeline again", async ({ a, page }) => {
  await a.press("Wider");
  await expect(pressed(page, "Narrower")).toBeEnabled();
  await a.key("Shift+Z");
  await expect(pressed(page, "Narrower")).toBeDisabled();
  covers("view.setTimeline");
});
/** Each key with what it would do. In a field it is a letter, and nothing else. */
const IN_FIELDS = ["g", "d", "p", "n", "c", "b", "v", "f", "[", "]", "2", "i", "o", "j", "k", "l"];
for (const field of ["Name", "What to call this sky"] as const)
  test(`"${field}" takes every letter that is a key elsewhere`, async ({ a, page }) => {
    if (field === "Name") await a.chooseNamed("Red");
    else await a.pick("Behind everything", "The sky at an hour");
    await a.toSecond(2);
    const before = await a.project();
    const at = await a.frame();
    await a.write(field, "", null);
    for (const key of IN_FIELDS) await page.keyboard.press(key);
    await page.keyboard.press("Space");
    await page.keyboard.press("Home");
    await page.keyboard.press("End");
    expect((await a.read(field)).trim()).toBe(IN_FIELDS.join(""));
    expect(await a.frame()).toBe(at);
    for (const name of ["Snap", "Aim", "Cut tool"])
      await expect(pressed(page, name)).not.toHaveAttribute("aria-pressed", "true");
    await a.keyInField("Escape");
    await same(a, before);
  });
test("Delete in a field takes a letter away and not the thing", async ({ a, page }) => {
  await a.chooseNamed("Red");
  const { length } = await a.names();
  await a.write("Name", "Redd", null);
  await page.keyboard.press("Home");
  await page.keyboard.press("Delete");
  expect(await a.read("Name")).toBe("edd");
  expect(await a.names()).toHaveLength(length);
});
