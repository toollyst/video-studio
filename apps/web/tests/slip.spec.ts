import { expect, type Page, test } from "@playwright/test";
import { howMany, listen } from "./help/film.ts";
import { call } from "./help/kept.ts";

listen();

const FILM = "fi_01kdvdna01e008000000000001";
const [FIRST, SECOND] = ["sh_01kdvdna0pe00800000000000p", "sh_01kdvdna0qe00800000000000q"];
const FRAME = 29_400_000;
const blocks = (page: Page) => page.locator("main .blocks > [data-shot]");
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const frame = (page: Page) => page.getByLabel("Frame", { exact: true });
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const says = (page: Page) => page.locator(".strip [data-trims]");

async function goTo(page: Page, n: number) {
  await frame(page).fill(`${n}`);
  await page.keyboard.press("Enter");
  await frame(page).blur();
}
type Shot = { shot: string; first: number; frames: number; from: number; to: number };
async function shots(page: Page): Promise<Shot[]> {
  return JSON.parse(await call(page, "film.frames", { film: FILM })).shots;
}
const long = async (page: Page) => (await shots(page)).map(({ frames }) => frames);
/** The moment of the scene in the first picture of each shot, in frames. */
async function begins(page: Page): Promise<number[]> {
  const all: number[] = [];
  for (const { first } of await shots(page)) {
    const said = JSON.parse(await call(page, "film.at", { film: FILM, T: first * FRAME }));
    all.push(Math.round(said.t / FRAME));
  }
  return all;
}

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(blocks(page).nth(1)).toContainText("1.5 s · 36 f");
});

/** Pulls a shot so many frames to the right, and looks at what the page says meanwhile. */
async function pull(page: Page, at: number, frames: number, text: string, picture?: string) {
  const all = await long(page);
  const bar = (await page.locator("main .blocks").boundingBox()) ?? { width: 0 };
  const box = (await blocks(page).nth(at).boundingBox()) ?? { x: 0, y: 0, width: 0, height: 0 };
  const [x, y] = [box.x + box.width / 2, box.y + box.height - 8];
  const far = (frames / all.reduce((a, b) => a + b)) * bar.width;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + far / 2, y);
  await page.mouse.move(x + far, y);
  await expect(says(page)).toHaveText(text);
  if (picture) await page.screenshot({ path: picture });
  await page.mouse.up();
  await expect(says(page)).toHaveCount(0);
}

test("a hand moves what a shot shows, and with Alt where it stands", async ({ page }, info) => {
  await goTo(page, 30);
  await page.keyboard.press("Control+b");
  await expect(blocks(page)).toHaveCount(3);
  await page.keyboard.press("t");
  const was = await begins(page);
  expect(await long(page)).toEqual([30, 30, 36]);
  const steps = await howMany(history(page));

  // To the right comes what is earlier, as if somebody pulled a strip of film.
  await pull(page, 1, 10, "001-0015: shows what is 10 frames earlier", info.outputPath("hand.png"));
  await expect(history(page)).toHaveCount(steps + 1);
  expect(await long(page)).toEqual([30, 30, 36]);
  expect(await begins(page)).toEqual([was[0], (was[1] ?? 0) - 10, was[2]]);
  // The cut before it shows something twice now.
  await expect(blocks(page).nth(1)).toContainText("0.42 s again");
  await page.screenshot({ path: info.outputPath("slip.png") });

  await page.keyboard.down("Alt");
  await pull(page, 1, 12, "001-0015: comes 12 frames later");
  await page.keyboard.up("Alt");
  await expect(history(page)).toHaveCount(steps + 2);
  expect(await long(page)).toEqual([42, 30, 24]);
  expect(await begins(page)).toEqual([was[0], (was[1] ?? 0) - 10, (was[2] ?? 0) + 12]);
  // One frame is left of what gets shorter.
  await page.keyboard.down("Alt");
  await pull(page, 1, 40, "001-0015: comes 23 frames later");
  await page.keyboard.up("Alt");
  expect(await long(page)).toEqual([65, 30, 1]);

  // Nobody trims any more: then it goes to another place among the others.
  await page.keyboard.press("Escape");
  await expect(page.locator("[data-trimming]")).toHaveCount(0);
});

test("one that runs backwards shows what is later at its beginning", async ({ page }) => {
  const back = { shot: FIRST, rate: [-1, 1] };
  expect(await call(page, "shot.setTimeMap", back)).toMatch(/^Done: [1-9]/);
  const was = await begins(page);
  await button(page, "Trim with the keys").click();
  await pull(page, 0, 12, "001-0010: shows what is 12 frames later");
  expect((await begins(page))[0]).toBe((was[0] ?? 0) + 12);
});

test("what is pressed twice in a hurry is dropped once", async ({ page }) => {
  for (const [n, now] of [
    [10, [50, 36]],
    [70, [60, 26]],
  ] as const) {
    await goTo(page, n);
    // Nobody can press faster than that.
    await button(page, "Drop before").evaluate((button: HTMLButtonElement) => {
      for (const _ of [1, 2]) button.click();
    });
    await expect.poll(() => long(page)).toEqual(now);
    await expect(frame(page)).toHaveValue(n === 10 ? "0" : "60");
    await page.waitForTimeout(500);
    expect(await long(page)).toEqual(now);
    await expect(frame(page)).toHaveValue(n === 10 ? "0" : "60");
    await button(page, "Undo").click();
    await expect.poll(() => long(page)).toEqual([60, 36]);
  }
});

test("what comes before or after is dropped, and a cut comes here", async ({ page }) => {
  const was = await begins(page);
  await goTo(page, 10);
  await button(page, "Drop before").click();
  await expect.poll(() => long(page)).toEqual([50, 36]);
  expect((await begins(page))[0]).toBe((was[0] ?? 0) + 10);
  // The same picture is still on screen.
  await expect(frame(page)).toHaveValue("0");
  await goTo(page, 40);
  await page.keyboard.press("Alt+]");
  await expect.poll(() => long(page)).toEqual([40, 36]);
  await expect(frame(page)).toHaveValue("40");
  await goTo(page, 70);
  await page.keyboard.press("Alt+\\");
  await expect.poll(() => long(page)).toEqual([40, 30]);
  await goTo(page, 45);
  await page.keyboard.press("Alt+\\");
  await expect.poll(() => long(page)).toEqual([40, 25]);
  await expect(frame(page)).toHaveValue("40");

  await page.locator("[data-joint]").click();
  await goTo(page, 33);
  await page.keyboard.press("Shift+X");
  await expect.poll(() => long(page)).toEqual([33, 32]);
  await expect(frame(page)).toHaveValue("33");
});

test("what is dropped while the film plays is that of the frame then, and it plays on", async ({
  page,
}) => {
  test.setTimeout(120_000);
  for (const shot of [FIRST, SECOND])
    await call(page, "shot.trim", { shot, edge: "end", by: 24 * 30 * FRAME });
  await expect.poll(() => long(page)).toEqual([780, 756]);
  for (let n = 1; n < 10; n++) {
    await goTo(page, 150 * n);
    await page.keyboard.press("Control+b");
    await expect(blocks(page)).toHaveCount(2 + n);
  }
  await page.keyboard.press("Home");
  await page.keyboard.press("Space");
  await expect(button(page, "Stop")).toBeVisible();
  for (let n = 0; n < 20; n++) {
    await page.waitForTimeout(300);
    const before = await shots(page);
    const key = n % 4 === 3 ? "]" : "[";
    const at = await page.evaluate((key) => {
      const field = document.querySelector<HTMLInputElement>('[aria-label="Frame"]');
      const code = key === "[" ? "BracketLeft" : "BracketRight";
      const at = Number(field?.value);
      document.body.dispatchEvent(
        new KeyboardEvent("keydown", { key, code, altKey: true, bubbles: true }),
      );
      return at;
    }, key);
    await expect.poll(() => long(page)).not.toEqual(before.map(({ frames }) => frames));
    const after = await shots(page);
    const which = before.findIndex(({ first, frames }) => at >= first && at < first + frames);
    const [is, now] = [before[which], after[which]];
    const k = at - (is?.first ?? 0);
    const wanted = key === "[" ? (is?.frames ?? 0) - k : k;
    // The page can hear of one more frame before it shows its number.
    expect(Math.abs((now?.frames ?? 0) - wanted), `${n}: ${at}`).toBeLessThanOrEqual(1);
    await expect(button(page, "Stop")).toBeVisible();
  }
  const there = Number(await frame(page).inputValue());
  await expect.poll(async () => Number(await frame(page).inputValue())).not.toBe(there);
});
