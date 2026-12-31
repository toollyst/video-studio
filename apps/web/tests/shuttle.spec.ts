import { expect, type Page, test } from "@playwright/test";

const BOX = "pl_01kdvdna0ae00800000000000a";
const LAST = 95;

const button = (page: Page) => page.locator('[data-do="play.toggle"]');
const frame = (page: Page) => page.getByLabel("Frame", { exact: true });
const frameOf = async (page: Page) => Number(await frame(page).inputValue());
const rate = (page: Page) => page.locator("[data-rate]");
const part = (page: Page) => page.locator("[data-part]");
const steps = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
}
/** Nothing in it uses the arrows for itself. */
const nowhere = (page: Page) => button(page).focus();

/** Remembers every frame that the engine shows from now on. */
const watched = (page: Page) =>
  page.addInitScript(() => {
    const Real = Worker;
    const shown: number[] = [];
    Object.assign(window, { shown });
    window.Worker = class extends Real {
      constructor(...all: ConstructorParameters<typeof Worker>) {
        super(...all);
        this.addEventListener("message", ({ data }) => {
          if (data.playing && data.look) shown.push(data.at);
        });
      }
    };
  });
const shown = (page: Page): Promise<number[]> =>
  page.evaluate(() => Object.assign(window).shown.splice(0));

test("thirty keys go exactly where they should", async ({ page }) => {
  test.setTimeout(90_000);
  await open(page);
  await page.locator(`[data-row="${BOX}"]`).click();
  await nowhere(page);
  const before = await steps(page).count();
  // The second shot begins with frame 60, and the box comes to its points after 0, 2 and 4
  // seconds of the scene.
  for (const [key, there] of [
    ["ArrowRight", 1],
    ["ArrowRight", 2],
    ["ArrowLeft", 1],
    ["ArrowLeft", 0],
    ["ArrowLeft", 0],
    ["Shift+ArrowRight", 10],
    ["Shift+ArrowRight", 20],
    ["Shift+ArrowLeft", 10],
    ["ArrowDown", 60],
    ["ArrowDown", LAST],
    ["ArrowDown", LAST],
    ["ArrowUp", 60],
    ["ArrowUp", 0],
    ["ArrowUp", 0],
    ["Control+ArrowRight", 48],
    ["Control+ArrowRight", 48],
    ["Control+ArrowLeft", 0],
    ["End", LAST],
    ["ArrowRight", LAST],
    ["Shift+ArrowLeft", 85],
    ["ArrowUp", 60],
    ["ArrowRight", 61],
    ["ArrowUp", 60],
    ["Home", 0],
    ["i", 0],
    ["Shift+ArrowRight", 10],
    ["o", 10],
    ["Alt+x", 10],
    ["Control+l", 10],
    ["Control+l", 10],
    ["Home", 0],
  ] as const) {
    await page.keyboard.press(key);
    await expect(frame(page), key).toHaveValue(`${there}`);
  }
  // Pressed one right after another, before anything is drawn.
  await page.evaluate(() => {
    const press = (key: string) =>
      document.activeElement?.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }));
    for (let n = 0; n < 12; n++) press("ArrowRight");
    press("ArrowLeft");
  });
  await expect(frame(page)).toHaveValue("11");
  await expect(steps(page)).toHaveCount(before);
  await expect(button(page)).toHaveText("Play");
});

test("J, K and L play backwards, stop, and play faster each time", async ({ page }) => {
  test.setTimeout(90_000);
  await watched(page);
  await open(page);
  await frame(page).fill("80");
  await nowhere(page);
  await page.keyboard.press("j");
  await expect(rate(page)).toHaveAttribute("data-rate", "-1");
  // A slow machine shows only some of them, but it goes on until there are enough.
  const back: number[] = [];
  const more = async () => back.push(...(await shown(page)));
  await expect.poll(more, { intervals: [50] }).toBeGreaterThan(3);
  await expect.poll(() => frameOf(page), { intervals: [50] }).toBeLessThan(70);
  await page.keyboard.press("k");
  await expect(button(page)).toHaveText("Play");
  await expect(rate(page)).toHaveCount(0);
  await more();
  expect(back).toEqual([...back].sort((a, b) => b - a));

  // As fast as a hand can, each press counts.
  await page.keyboard.press("Home");
  await page.keyboard.press("l");
  await page.keyboard.press("l");
  await page.keyboard.press("l");
  await expect(rate(page)).toHaveAttribute("data-rate", "4");
  await expect(button(page)).toHaveText("Play");
  await expect(frame(page)).toHaveValue(`${LAST}`);

  // With K held down, J and L go one frame, and slowly as long as they are held down too.
  await page.keyboard.press("Home");
  await page.keyboard.down("k");
  await page.keyboard.press("l");
  await expect(frame(page)).toHaveValue("1");
  await page.keyboard.press("l");
  await page.keyboard.press("j");
  await expect(frame(page)).toHaveValue("1");
  await page.keyboard.down("l");
  await page.keyboard.down("l");
  await expect(rate(page)).toHaveAttribute("data-rate", "0.5");
  await expect.poll(() => frameOf(page), { intervals: [50] }).toBeGreaterThan(5);
  await page.keyboard.up("l");
  await expect(button(page)).toHaveText("Play");
  await page.keyboard.up("k");
  expect(await frameOf(page)).toBeLessThan(80);
});

test("a part comes again and again, and is no part of the project", async ({ page }) => {
  test.setTimeout(90_000);
  await watched(page);
  await open(page);
  const before = await steps(page).count();
  await frame(page).fill("55");
  await page.getByRole("button", { name: "Part from here", exact: true }).click();
  await frame(page).fill("64");
  await page.getByRole("button", { name: "Part to here", exact: true }).click();
  await expect(part(page)).toHaveAttribute("data-part", "55-64");
  const loop = page.getByRole("button", { name: "Again and again", exact: true });
  await loop.click();
  await expect(loop).toHaveAttribute("aria-pressed", "true");
  await frame(page).fill("55");
  await shown(page);
  await button(page).click();
  const all: number[] = [];
  await expect
    .poll(async () => {
      all.push(...(await shown(page)));
      return all.length;
    })
    .toBeGreaterThan(30);
  await expect(button(page)).toHaveText("Stop");
  expect(all.every((n) => n >= 55 && n <= 64)).toBe(true);
  expect(all.filter((n, at) => at > 0 && n < (all[at - 1] ?? 0)).length).toBeGreaterThan(1);
  await button(page).click();
  await expect(button(page)).toHaveText("Play");

  await page.getByRole("button", { name: "Whole film", exact: true }).click();
  await expect(part(page)).toHaveCount(0);
  await expect(steps(page)).toHaveCount(before);
});

test("a frame can be a sum, and shows as a plain number", async ({ page }) => {
  await open(page);
  for (const [typed, is] of [
    ["10+5", "15"],
    ["1e2", `${LAST}`],
    ["-5", "0"],
    ["2*(3+4)", "14"],
    ["abc", "14"],
  ] as const) {
    await frame(page).fill(typed);
    await frame(page).press("Enter");
    await expect(frame(page), typed).toHaveValue(is);
  }
  await frame(page).press("ArrowUp");
  await expect(frame(page)).toHaveValue("15");
  // The film goes along with what is typed, and Escape brings it back.
  await frame(page).fill("7");
  await frame(page).fill("77");
  await frame(page).press("Escape");
  await expect(frame(page)).toHaveValue("15");
});

test("letters and arrows stay with whoever uses them", async ({ page }) => {
  await open(page);
  await frame(page).fill("20");
  await page.locator(`[data-row="${BOX}"]`).click();
  // The list goes to its next line with them.
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowUp");
  await expect(frame(page)).toHaveValue("20");
  const name = page.getByLabel("Name", { exact: true });
  await name.focus();
  await page.keyboard.press("End");
  await page.keyboard.type("jkl io");
  await page.keyboard.press("Home");
  await page.keyboard.press("ArrowRight");
  await expect(name).toHaveValue("Boxjkl io");
  await page.keyboard.press("Escape");
  await expect(frame(page)).toHaveValue("20");
  await expect(button(page)).toHaveText("Play");

  // Nor does a syllable that is still being put together do anything.
  await nowhere(page);
  await page.evaluate(() => {
    for (const code of ["KeyJ", "KeyL", "KeyI", "ArrowRight", "Home"]) {
      const how = { code, key: "Process", keyCode: 229, isComposing: true, bubbles: true };
      document.activeElement?.dispatchEvent(new KeyboardEvent("keydown", how));
    }
  });
  await expect(part(page)).toHaveCount(0);
  await expect(frame(page)).toHaveValue("20");
});

test("nothing but the picture is on the whole screen, and it goes on there", async ({ page }) => {
  await open(page);
  const canvas = page.locator('[data-panel="view"] canvas');
  const small = (await canvas.boundingBox())?.width ?? 0;
  for (const allowed of [true, false]) {
    if (!allowed) {
      await page.evaluate(() => {
        Element.prototype.requestFullscreen = async () => {
          throw new TypeError("not allowed");
        };
      });
    }
    await nowhere(page);
    await page.keyboard.press("Control+Shift+F");
    await expect
      .poll(async () => (await canvas.boundingBox())?.width, { message: `allowed: ${allowed}` })
      .toBeGreaterThan(small * 1.2);
    const { width = 0, height = 0 } = page.viewportSize() ?? {};
    const box = await canvas.boundingBox();
    expect(Math.max((box?.width ?? 0) / width, (box?.height ?? 0) / height)).toBeCloseTo(1, 1);
    expect(await page.evaluate(() => document.fullscreenElement !== null)).toBe(allowed);
    await page.keyboard.press("End");
    await expect(frame(page)).toHaveValue(`${LAST}`);
    await page.keyboard.press("Home");
    await expect(frame(page)).toHaveValue("0");
    if (allowed) await page.keyboard.press("Control+Shift+F");
    else await page.keyboard.press("Escape");
    await expect.poll(async () => (await canvas.boundingBox())?.width).toBe(small);
    expect(await page.evaluate(() => document.fullscreenElement)).toBeNull();
  }
});
