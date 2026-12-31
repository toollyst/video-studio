import { expect, type Page, test } from "@playwright/test";
import { hash, howMany, listen } from "./help/film.ts";
import { call, disk } from "./help/kept.ts";
import { film, LINES } from "./help/still.ts";

listen();
test.use({ viewport: { width: 1600, height: 1200 } });

const CAMERA = "pl_01kdvdna0ce00800000000000c";
const BOX = "pl_01kdvdna0ae00800000000000a";
const picture = (page: Page) => page.locator("[data-panel=view] canvas");
const layer = (page: Page) => page.locator("[data-aiming]");
const says = (page: Page) => page.locator("[data-aimed]");
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
/** What it is once it does not change any more. */
async function still<T>(page: Page, what: () => Promise<T>): Promise<T> {
  let now = await what();
  const isStill = async () => {
    const before = now;
    await page.waitForTimeout(150);
    now = await what();
    return now === before;
  };
  await expect.poll(isStill).toBe(true);
  return now;
}
/** What the big picture shows, without what lies on it. */
const settled = async (page: Page) => hash(await film(page, LINES));
const stepsOf = (page: Page) => still(page, () => howMany(history(page)));
/** So many turns of the wheel over one place at once, however slow the machine is. */
const wheel = (page: Page, turns: number, ctrlKey: boolean, altKey = false) =>
  layer(page).evaluate(
    (at, [turns, ctrlKey, altKey]) => {
      const { x, y, width, height } = at.getBoundingClientRect();
      const [clientX, clientY] = [x + width / 2, y + height / 2];
      const keys = { ctrlKey, altKey };
      const how = { deltaY: -100, clientX, clientY, ...keys, bubbles: true, cancelable: true };
      for (let i = 0; i < turns; i++) at.dispatchEvent(new WheelEvent("wheel", how));
    },
    [turns, ctrlKey, altKey] as const,
  );
const goTo = async (page: Page, frame: number) => {
  await field(page, "Frame").fill(String(frame));
  await page.keyboard.press("Enter");
  await expect(field(page, "Frame")).toHaveValue(String(frame));
  // Else a letter would be typed into it.
  await field(page, "Frame").blur();
};

async function open(page: Page) {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  // Everything that comes later is there then.
  await expect(history(page).first()).toBeVisible();
}
const box = async (page: Page) =>
  (await picture(page).boundingBox()) ?? { x: 0, y: 0, width: 0, height: 0 };
/** Drags over the picture, from a place of it by so many points of the screen. */
async function drag(page: Page, [x, y]: number[], [right, down]: number[], up = true) {
  const at = await box(page);
  const [a, b] = [at.x + at.width * (x ?? 0), at.y + at.height * (y ?? 0)];
  await page.mouse.move(a, b);
  await page.mouse.down();
  await page.mouse.move(a + (right ?? 0) / 2, b + (down ?? 0) / 2, { steps: 4 });
  await page.mouse.move(a + (right ?? 0), b + (down ?? 0), { steps: 4 });
  if (up) await page.mouse.up();
}

test("a hand on the picture moves the camera, one step each time", async ({ page }, info) => {
  test.setTimeout(120_000);
  await open(page);
  await goTo(page, 10);
  const before = await settled(page);
  const steps = await stepsOf(page);
  await page.locator("[data-room=shoot]").click();
  await press(page, "Aim");
  await expect(layer(page)).toBeVisible();
  await expect(says(page)).toHaveText("2.2 m high · level ahead · 35 mm");
  const first = await says(page).innerText();

  await drag(page, [0.5, 0.5], [120, 60]);
  await expect(history(page)).toHaveCount(steps + 1);
  await expect(says(page)).not.toHaveText(first);
  await expect.poll(() => settled(page)).not.toBe(before);
  await page.screenshot({ path: info.outputPath("turned.png") });
  await press(page, "Undo");
  await expect.poll(() => settled(page)).toBe(before);

  // With Escape in between it is as if nothing had been, and the next one ends it.
  const now = await stepsOf(page);
  await drag(page, [0.4, 0.5], [90, 20], false);
  await expect.poll(() => settled(page)).not.toBe(before);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await expect.poll(() => settled(page)).toBe(before);
  await expect(history(page)).toHaveCount(now);
  await expect(layer(page)).toBeVisible();

  // To the side, around, a lean and back to level, another lens, and the arrow keys.
  await page.keyboard.down("Shift");
  await drag(page, [0.5, 0.6], [80, -40]);
  await page.keyboard.up("Shift");
  await expect.poll(() => settled(page)).not.toBe(before);
  const moved = await says(page).innerText();
  await page.keyboard.down("Alt");
  await drag(page, [0.5, 0.5], [60, 30]);
  await page.keyboard.up("Alt");
  await expect(says(page)).not.toHaveText(moved);
  await press(page, "Lean");
  await drag(page, [0.5, 0.5], [100, 0]);
  await expect(says(page)).toContainText("leans 20°");
  await page.screenshot({ path: info.outputPath("leans.png") });
  await press(page, "Level");
  await expect(says(page)).not.toContainText("leans");
  const level = await stepsOf(page);
  await wheel(page, 5, true);
  await expect(says(page)).toContainText("57.7 mm");
  await press(page, "Turn");
  // A wheel is one step a moment after its last turn.
  await expect(history(page)).toHaveCount(level + 1);
  await page.keyboard.press("ArrowRight");
  await expect(history(page)).toHaveCount(level + 2);
  await expect(field(page, "Frame")).toHaveValue("10");
  await page.keyboard.press("Escape");
  await expect(layer(page)).toHaveCount(0);
  await page.keyboard.press("ArrowRight");
  await expect(field(page, "Frame")).toHaveValue("11");
  // The other shot has another camera, and nobody touched that one.
  await page.keyboard.press("c");
  await expect(layer(page)).toBeVisible();
  await page.keyboard.press("c");
  await expect(layer(page)).toHaveCount(0);
});

test("the keys of the view work for a scene alone as they do for the film", async ({ page }) => {
  await open(page);
  const pressed = (name: string) => page.getByRole("button", { name, exact: true });
  const show = page.getByRole("combobox", { name: "Show" });
  const full = pressed("Full length");
  for (const what of ["001 Scene 1", "Film"]) {
    await show.selectOption(what);
    for (const [key, name] of [
      ["n", "Snap"],
      ["b", "Cut tool"],
      ["c", "Aim"],
    ] as const) {
      const button = pressed(name);
      // Not before there is something to look at.
      await expect(button).toBeEnabled();
      const was = await button.getAttribute("aria-pressed");
      await page.keyboard.press(key);
      await expect(button).not.toHaveAttribute("aria-pressed", was ?? "");
      if (key === "c") {
        await expect(says(page)).toContainText("35 mm");
        await page.keyboard.press("]");
        await expect(says(page)).toContainText("50 mm");
        await page.keyboard.press("[");
        await expect(says(page)).toContainText("35 mm");
      }
      await page.keyboard.press(key);
      await expect(button).toHaveAttribute("aria-pressed", was ?? "");
    }
    await press(page, "Wider");
    await expect(full).toBeEnabled();
    await page.keyboard.press("Shift+Z");
    await expect(full).toBeDisabled();
  }
});

test("a dolly zoom changes the lens and the place together, in one step", async ({
  page,
}, info) => {
  test.setTimeout(90_000);
  await open(page);
  await page.locator("[data-room=shoot]").click();
  await press(page, "Aim");
  // Down to the floor, so that there is something in the middle.
  const { height } = await box(page);
  await drag(page, [0.5, 0.75], [0, -height / 5]);
  await expect(says(page)).not.toContainText("level ahead");
  const first = await says(page).innerText();
  expect(first).toContain("35 mm");
  const before = await settled(page);
  const steps = await stepsOf(page);
  await page.screenshot({ path: info.outputPath("before.png") });
  await wheel(page, 8, true, true);
  await expect(says(page)).not.toContainText("35 mm");
  await expect(history(page)).toHaveCount(steps + 1);
  const after = await says(page).innerText();
  // Further away with a longer lens, or nearer with a shorter one: the height says which.
  const [high, was] = [after, first].map((text) => Number.parseFloat(text));
  const lens = Number.parseFloat(after.match(/([\d.]+) mm/)?.[1] ?? "");
  expect(Math.abs((high ?? 0) / (was ?? 1) / (lens / 35) - 1)).toBeLessThan(0.05);
  await settled(page);
  await page.screenshot({ path: info.outputPath("after.png") });
  await press(page, "Undo");
  await expect.poll(() => settled(page)).toBe(before);
  // The same with the button and a hand.
  await press(page, "Dolly zoom");
  await drag(page, [0.5, 0.5], [0, 80]);
  await expect(history(page)).toHaveCount(steps + 1);
  await expect(says(page)).not.toContainText("35 mm");
});

test("a thousand turns of the wheel end in front of what is there", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page);
  await goTo(page, 10);
  const steps = await stepsOf(page);
  await page.keyboard.press("c");
  await expect(layer(page)).toBeVisible();
  // Down to where the box is.
  await drag(page, [0.5, 0.5], [0, -120]);
  await expect(says(page)).toContainText("m to the middle");
  await layer(page).evaluate(async (at) => {
    const { x, y, width, height } = at.getBoundingClientRect();
    const [clientX, clientY] = [x + width / 2, y + height / 2];
    for (let i = 0; i < 1000; i++) {
      const how = { deltaY: -100, clientX, clientY, bubbles: true, cancelable: true };
      at.dispatchEvent(new WheelEvent("wheel", how));
      if (i % 20 === 0) await new Promise((done) => setTimeout(done, i % 200 === 0 ? 400 : 16));
    }
  });
  // Any lower, and the lower edge of the picture would be in the floor.
  await expect(says(page)).toContainText("0.05 m high · 7° down · 0.36 m to the middle");
  const made = (await stepsOf(page)) - steps;
  expect(made).toBeGreaterThan(0);
  expect(made).toBeLessThan(12);
});

test("on a path only this moment is another one", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page);
  const second = 705_600_000;
  for (const [i, x] of [0, 1, 2].entries()) {
    const id = (kind: string) => `${kind}_01kdvdna1${i}e00800000000000${i}`;
    const [take, layer, point, start] = [id("tk"), id("ly"), id("pt"), id("pt").replace("8", "9")];
    const args = { placement: CAMERA, t: i * second, p: [x, 1.6, 8], take, layer, point, start };
    await call(page, "motion.setPointAt", args);
  }
  await page.locator('button[data-do="all.show"]').click();
  await goTo(page, 0);
  const begin = await settled(page);
  await goTo(page, 48);
  const end = await settled(page);
  await goTo(page, 24);
  await page.keyboard.press("c");
  await page.keyboard.down("Shift");
  const middle = await settled(page);
  await drag(page, [0.5, 0.5], [0, 90]);
  await page.keyboard.up("Shift");
  await expect.poll(() => settled(page)).not.toBe(middle);
  await goTo(page, 0);
  await expect.poll(() => settled(page)).toBe(begin);
  await goTo(page, 48);
  await expect.poll(() => settled(page)).toBe(end);
});

test("one that looks at something says so, and a pinned one stays", async ({ page }) => {
  test.setTimeout(90_000);
  await open(page);
  await goTo(page, 10);
  const ids = { take: "tk_01kdvdna10e008000000000010", layer: "ly_01kdvdna10e008000000000010" };
  await call(page, "motion.setFacing", { placement: CAMERA, kind: "at", target: BOX, ...ids });
  await page.locator('button[data-do="all.show"]').click();
  await page.keyboard.press("c");
  const before = await settled(page);
  await drag(page, [0.5, 0.5], [90, 0]);
  await press(page, "Turn it by hand from now on");
  await expect(page.getByText("so turning it does not show")).toHaveCount(0);
  await expect.poll(() => settled(page)).toBe(before);
  await drag(page, [0.5, 0.5], [90, 0]);
  await expect.poll(() => settled(page)).not.toBe(before);
  await call(page, "placement.pin", { placements: [CAMERA] });
  await page.locator('button[data-do="all.show"]').click();
  const steps = await stepsOf(page);
  await drag(page, [0.5, 0.5], [90, 0]);
  await expect(page.getByRole("alert")).toContainText("It is pinned");
  await expect(history(page)).toHaveCount(steps);
});

/** Presses, drags and wheels all over the picture, as fast as the page takes them. */
test("nothing that is done to the picture moves the camera when nobody aims", async ({ page }) => {
  test.setTimeout(240_000);
  await open(page);
  await goTo(page, 10);
  const camera = async () => {
    const all = Object.values(await disk(page)).join("\n");
    return new Set(all.split("\n").filter((line) => line.startsWith(`{"id":"${CAMERA}"`)));
  };
  await expect.poll(async () => (await camera()).size).toBe(1);
  const before = await camera();
  await picture(page).hover();
  await picture(page).evaluate(async (at) => {
    let is = 70;
    const any = () => {
      is = (is * 1103515245 + 12345) % 2147483648;
      return is / 2147483648;
    };
    const { x, y, width, height } = at.getBoundingClientRect();
    const keys = () => ({ shiftKey: any() < 0.2, altKey: any() < 0.2, ctrlKey: any() < 0.2 });
    for (let i = 0; i < 10_000; i++) {
      const button = any() < 0.8 ? 0 : 2;
      const how = { bubbles: true, cancelable: true, pointerId: 1, button, ...keys() };
      const spot = () => ({ clientX: x + any() * width, clientY: y + any() * height });
      const from = spot();
      at.dispatchEvent(new PointerEvent("pointerdown", { ...how, ...from }));
      if (any() < 0.7) at.dispatchEvent(new PointerEvent("pointermove", { ...how, ...spot() }));
      at.dispatchEvent(new PointerEvent("pointerup", { ...how, ...spot() }));
      if (any() < 0.1)
        at.dispatchEvent(new WheelEvent("wheel", { ...how, ...from, deltaY: any() * 200 - 100 }));
      if (i % 10 === 0) await new Promise((done) => setTimeout(done));
    }
  });
  await page.waitForTimeout(1500);
  expect(await camera()).toEqual(before);
});

test("a camera of several shots is asked about when the hand lets go", async ({ page }) => {
  test.setTimeout(90_000);
  await open(page);
  await call(page, "shot.setCamera", { shot: "sh_01kdvdna0qe00800000000000q", camera: CAMERA });
  await page.locator('button[data-do="all.show"]').click();
  await goTo(page, 70);
  const other = await settled(page);
  await goTo(page, 10);
  const before = await settled(page);
  await page.keyboard.press("c");
  await drag(page, [0.5, 0.5], [90, 0]);
  await expect(page.locator("[data-which-shots]")).toContainText("Shot 2");
  await expect.poll(() => settled(page)).toBe(before);
  await press(page, "Only this shot");
  await expect.poll(() => settled(page)).not.toBe(before);
  await expect(layer(page)).toBeVisible();
  // The new camera belongs to this shot alone, so nobody asks again.
  const now = await settled(page);
  await drag(page, [0.5, 0.5], [40, 0]);
  await expect.poll(() => settled(page)).not.toBe(now);
  await expect(page.locator("[data-which-shots]")).toHaveCount(0);
  await goTo(page, 70);
  await expect.poll(() => settled(page)).toBe(other);
});
