import { expect, type Page, test } from "@playwright/test";
import { howMany, listen } from "./help/film.ts";
import { call, disk } from "./help/kept.ts";
import { settled } from "./help/saver.ts";

listen();

const FILM = "fi_01kdvdna01e008000000000001";
const FRAME = 29_400_000;
const blocks = (page: Page) => page.locator("main .blocks > [data-shot]");
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const frame = (page: Page) => page.getByLabel("Frame", { exact: true });
const bar = (page: Page) => page.locator("[data-trimming]");
const says = (page: Page) => bar(page).getByRole("status").first();
/** Where the keys are the keys of the page again. */
async function goTo(page: Page, n: number) {
  await frame(page).fill(`${n}`);
  await page.keyboard.press("Enter");
  await frame(page).blur();
}
const side = (page: Page) => bar(page).locator('[data-do="trim.side"][aria-pressed=true]');

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(blocks(page).nth(1)).toContainText("1.5 s · 36 f");
});

/** How many frames each shot has, in the order of the film. */
async function long(page: Page): Promise<number[]> {
  const said = JSON.parse(await call(page, "film.frames", { film: FILM }));
  return said.shots.map(({ frames }: { frames: number }) => frames);
}

test("ten shots are cut and trimmed thirty times with the keys alone", async ({ page }, info) => {
  const keys = page.keyboard;
  await keys.press("Home");
  for (const at of [10, 20, 30, 40, 50, 70, 80, 90]) {
    while (Number(await frame(page).inputValue()) < at) {
      const next = Number(await frame(page).inputValue()) + 10;
      await keys.press("Shift+ArrowRight");
      await expect(frame(page)).toHaveValue(`${next}`);
    }
    const before = await blocks(page).count();
    await keys.press("Control+b");
    await expect(blocks(page)).toHaveCount(before + 1);
  }
  await expect(blocks(page)).toHaveCount(10);
  const is = [10, 10, 10, 10, 10, 10, 10, 10, 10, 6];
  const begin = await howMany(history(page));
  await keys.press("Home");
  await keys.press("t");
  await expect(bar(page)).toContainText("Cut 1 of 11");

  // By turns the end before the cut, the beginning after it, and both.
  let steps = 0;
  for (let n = 0; n < 30; n++) {
    const cut = 1 + (n % 9);
    await keys.press(cut === 1 && n > 0 ? "ArrowUp" : "ArrowDown");
    if (cut === 1 && n > 0) for (let up = 0; up < 7; up++) await keys.press("ArrowUp");
    await expect(bar(page)).toContainText(`Cut ${cut + 1} of 11`);
    const [front = 0, back = 0] = [is[cut - 1], is[cut]];
    const way = n % 2 === 0 ? 1 : -1;
    const count = 1 + (n % 3);
    const of = (["front", "back", "both"] as const)[(n + Math.floor(n / 9)) % 3] ?? "both";
    await keys.press({ front: "[", back: "]", both: "\\" }[of]);
    for (let by = 0; by < count; by++) await keys.press(way > 0 ? "." : ",");
    // No shot is ever shorter than one frame.
    const least = of === "back" ? Number.NEGATIVE_INFINITY : 1 - front;
    const most = of === "front" ? Number.POSITIVE_INFINITY : back - 1;
    const by = Math.min(Math.max(way * count, least), most);
    if (of !== "back") is[cut - 1] = front + by;
    if (of !== "front") is[cut] = back - by;
    if (by !== 0) steps++;
  }
  await keys.press("Escape");
  await expect(bar(page)).toHaveCount(0);
  await page.screenshot({ path: info.outputPath("thirty.png") });
  expect(await long(page)).toEqual(is);
  // What was pressed at one place without a rest is one step.
  await expect(history(page)).toHaveCount(begin + steps);
});

test("what is trimmed says what becomes of it, and one step brings every byte back", async ({
  page,
}, info) => {
  const keys = page.keyboard;
  await settled(page);
  const files = async () => {
    const all = Object.entries(await disk(page));
    return Object.fromEntries(all.filter(([name]) => /shots\.jsonl|film\.json$/.test(name)));
  };
  await goTo(page, 58);
  await keys.press("t");
  await expect(side(page)).toHaveText("Both");
  await expect(page.locator("[data-joint]")).toHaveAttribute("aria-pressed", "true");
  await expect(frame(page)).toHaveValue("60");
  const before = await files();
  const begin = await howMany(history(page));
  await keys.press("[");
  await expect(side(page)).toHaveText("End of 001-0010");
  await expect(frame(page)).toHaveValue("59");
  await keys.press("Shift+<");
  await keys.press(",");
  await keys.press(",");
  await expect(says(page)).toHaveText(
    "12 frames earlier · 001-0010: 2.5 s · 60 f → 2 s · 48 f · film −12 frames",
  );
  await expect(frame(page)).toHaveValue("47");
  await expect(blocks(page).first()).toContainText("2 s · 48 f");
  await expect(history(page)).toHaveCount(begin + 1);
  await page.screenshot({ path: info.outputPath("says.png") });
  // The next one is another step, and is taken back alone.
  await keys.press("+");
  await keys.type("1:00");
  await keys.press("Enter");
  await expect(says(page)).toContainText("24 frames later");
  await expect(history(page)).toHaveCount(begin + 2);
  await keys.press("Control+z");
  await expect(blocks(page).first()).toContainText("2 s · 48 f");
  await keys.press("Control+z");
  await expect(blocks(page).first()).toContainText("2.5 s · 60 f");
  await settled(page);
  expect(await files()).toEqual(before);

  // Undo right after a key takes back what that key did.
  await keys.press(",");
  await keys.press("Control+z");
  await expect(blocks(page).first()).toContainText("2.5 s · 60 f");
  expect((await long(page)).slice(0, 2)).toEqual([60, 36]);
});

test("a number is typed, a field stays a field, and Esc goes out step by step", async ({
  page,
}) => {
  const keys = page.keyboard;
  await keys.press("t");
  await keys.press("ArrowDown");
  const by = bar(page).getByLabel("By", { exact: true });
  await keys.press("-");
  await expect(by).toBeFocused();
  await expect(by).toHaveValue("-");
  await keys.press("Escape");
  await expect(bar(page)).toBeVisible();
  await expect(by).not.toBeFocused();
  await keys.press("-");
  await keys.type("12");
  await keys.press("Enter");
  await expect(says(page)).toContainText("12 frames earlier");
  await expect(blocks(page).nth(1)).toContainText("2 s · 48 f");
  await expect(by).not.toBeFocused();

  // In another field the signs are signs.
  const other = frame(page);
  await other.focus();
  await other.press("Control+a");
  await keys.type(",.[]+-tjk");
  await expect(other).toHaveValue(",.[]+-tjk");
  await keys.press("Escape");
  await expect(bar(page)).toBeVisible();
  await other.blur();

  // At most one frame is left.
  await keys.press("]");
  await keys.press("+");
  await keys.type("10s");
  await keys.press("Enter");
  await expect(says(page)).toContainText("Only one frame is left");
  await expect(blocks(page).nth(1)).toContainText("1 f");
  await keys.press("Escape");
  await expect(bar(page)).toHaveCount(0);
});

for (const [key, of, sign] of [
  ["l", "[", 1],
  ["j", "[", -1],
  ["l", "]", 1],
  ["j", "]", -1],
  ["l", "\\", 1],
] as const) {
  test(`the cut goes along with what plays: ${key} and ${of}`, async ({ page }) => {
    const keys = page.keyboard;
    await goTo(page, 60);
    await keys.press("t");
    await keys.press(of);
    await keys.press(key);
    // However fast this computer is, it has gone some frames then.
    const went = /(\d+) frames? (later|earlier)/;
    await expect
      .poll(async () => Number(went.exec(await says(page).innerText())?.[1] ?? 0))
      .toBeGreaterThan(3);
    await keys.press("k");
    await expect(page.locator('[data-do="play.toggle"]')).toHaveText("Play");
    await settled(page);
    const at = Number(await frame(page).inputValue());
    const [, by = "0", how] = went.exec(await says(page).innerText()) ?? [];
    const is = Number(by) * (how === "later" ? 1 : -1);
    expect(Math.sign(is)).toBe(sign);
    // What is on screen is the last frame before the cut, or the first one after it.
    expect(at).toBe(of === "]" ? 60 : of === "[" ? 59 + is : 60 + is);
    await keys.press("Escape");
    const now = { "[": [60 + is, 36], "]": [60, 36 - is], "\\": [60 + is, 36 - is] }[of];
    expect(await long(page)).toEqual(now);
  });
}

test("Esc while it plays is as if nothing had been", async ({ page }) => {
  const keys = page.keyboard;
  const begin = await howMany(history(page));
  await keys.press("t");
  await keys.press("ArrowDown");
  await keys.press("l");
  await expect(says(page)).toContainText("later");
  await keys.press("Escape");
  await expect(page.locator('[data-do="play.toggle"]')).toHaveText("Play");
  await expect(bar(page)).toBeVisible();
  expect(await long(page)).toEqual([60, 36]);
  await expect(history(page)).toHaveCount(begin);
});

for (const { what, of, goes, at } of [
  { what: "the last frame", of: "[", goes: "End", at: (by: number) => 95 + by },
  { what: "the first frame", of: "]", goes: "Home", at: () => 0 },
]) {
  test(`who goes to ${what} while the cut goes along does not trim with that, ${of}`, async ({
    page,
  }) => {
    const keys = page.keyboard;
    await goTo(page, 60);
    await keys.press("t");
    await keys.press(of);
    await keys.press("l");
    const went = /(\d+) frames? later/;
    const by = async () => Number(went.exec(await says(page).innerText())?.[1] ?? 0);
    await expect.poll(by).toBeGreaterThan(3);
    await keys.press(goes);
    await expect(page.locator('[data-do="play.toggle"]')).toHaveText("Play");
    await settled(page);
    const is = await by();
    expect(is).toBeGreaterThan(3);
    await expect(frame(page)).toHaveValue(`${at(is)}`);
    await keys.press("Escape");
    const [first = 0, second = 0] = await long(page);
    // No shot is shorter than one frame, and nothing jumped by the ten seconds it was opened.
    expect([first, second]).toEqual(of === "[" ? [60 + is, 36] : [60, 36 - is]);
    expect(first).toBeLessThan(200);
  });
}

test("another shot pressed while the cut goes along is where somebody is then", async ({
  page,
}) => {
  const keys = page.keyboard;
  await goTo(page, 60);
  await keys.press("t");
  await keys.press("[");
  await keys.press("l");
  await expect(says(page)).toContainText("later");
  await blocks(page).nth(1).click();
  await settled(page);
  const [first = 0, second] = await long(page);
  expect(first).toBeLessThan(200);
  expect(second).toBe(36);
  await expect(page.locator("[data-now-shot]")).toHaveAttribute("data-now-shot", /0qe008/);
});

test("L while it plays around the cut goes on beyond it", async ({ page }) => {
  const keys = page.keyboard;
  await goTo(page, 60);
  await keys.press("t");
  await keys.press("]");
  await keys.press("/");
  const button = page.locator('[data-do="play.toggle"]');
  await expect(button).toHaveText("Stop");
  await keys.press("l");
  await expect(says(page)).toContainText(/\d+ frames later/);
  await expect(button).toHaveText("Stop");
  await keys.press("k");
  await expect(button).toHaveText("Play");
  const [first, second = 0] = await long(page);
  expect(first).toBe(60);
  expect(second).toBeLessThan(36);
});

test("a key right after Undo says what is true then", async ({ page }) => {
  await goTo(page, 60);
  await page.keyboard.press("t");
  await page.keyboard.press("[");
  await expect(frame(page)).toHaveValue("59");
  await page.evaluate(() => {
    const press = (key: string, ctrlKey = false) =>
      document.body.dispatchEvent(new KeyboardEvent("keydown", { key, ctrlKey, bubbles: true }));
    press(",");
    press("z", true);
    press(",");
  });
  await expect(says(page)).toHaveText(
    "1 frame earlier · 001-0010: 2.5 s · 60 f → 2.458 s · 59 f · film −1 frame",
  );
  await expect(frame(page)).toHaveValue("58");
  await expect.poll(() => long(page)).toEqual([59, 36]);
});

test("what is around the cut is played again and again, also when it moves", async ({ page }) => {
  const keys = page.keyboard;
  const part = async () => JSON.parse(await call(page, "play.state", {}));
  await goTo(page, 60);
  await keys.press("t");
  await keys.press("/");
  const button = page.locator('[data-do="play.toggle"]');
  await expect(button).toHaveText("Stop");
  const now = await part();
  expect([now.from, now.to, now.again]).toEqual([12 * FRAME, 95 * FRAME, true]);
  await page.keyboard.press("[");
  await keys.press("Shift+<");
  await expect(blocks(page).first()).toContainText("2.083 s · 50 f");
  await expect(button).toHaveText("Stop");
  const then = await part();
  expect([then.from, then.to]).toEqual([2 * FRAME, 85 * FRAME]);
  await page.keyboard.press("/");
  await expect(button).toHaveText("Play");
  const after = await part();
  expect([after.from, after.to, after.again]).toEqual([null, null, false]);
});

test("everything has a button too, and another cut is pressed in the strip", async ({ page }) => {
  const does = (name: string, text: string) =>
    page.locator(`[data-do="${name}"]`).and(page.getByText(text, { exact: true }));
  await does("trim.start", "Trim with the keys").click();
  await expect(bar(page)).toContainText("Cut 1 of 3");
  await page.getByRole("button", { name: "Cut after" }).click();
  await expect(bar(page)).toContainText("Cut 2 of 3");
  await does("trim.side", "Beginning of 001-0020").click();
  await does("trim.by", "+10").click();
  await does("trim.by", "−1").click();
  await expect(says(page)).toContainText("9 frames later");
  // What was not at rest yet is one step of its own.
  await page.locator("[data-joint]").click();
  await expect(side(page)).toHaveText("Both");
  await does("trim.by", "+1").click();
  await expect(says(page)).toContainText("1 frame later");
  await does("trim.start", "Done").click();
  await expect(bar(page)).toHaveCount(0);
  expect(await long(page)).toEqual([61, 26]);
});
