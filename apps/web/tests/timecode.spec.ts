import { expect, type Locator, type Page, test } from "@playwright/test";
import { allPanels, listen } from "./help/film.ts";

listen();
test.beforeEach(({ page }) => open(page));

async function open(page: Page) {
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles("tests/projects/two-shots");
  await expect(page.locator("[data-shot]")).toHaveCount(2);
  await allPanels(page);
}

const on = (page: Page) => ({
  time: page.getByLabel("Timecode"),
  frame: page.getByLabel("Frame", { exact: true }),
  start: page.getByLabel("Start"),
  drop: page.getByLabel("Drop frame"),
  hour: page.getByRole("combobox", { name: "First hour" }),
  rate: page.getByRole("combobox", { name: "Frames per second" }),
  alert: page.getByRole("alert"),
  second: page.locator("[data-shot]").last(),
});

/** Gives a shot another length, for which there is no field yet. */
async function setLength(page: Page, shot: Locator, seconds: number) {
  const id = await shot.getAttribute("data-shot");
  const args = JSON.stringify({ of: id, path: ["length"], to: seconds * 705_600_000 });
  await page.locator('select[data-do="all.choose"]').selectOption("value.set");
  await page.locator('[data-do="all.type"]').fill(args);
  await page.locator('[data-do="all.do"]').click();
  await expect(shot).toContainText(`${seconds} s · ${seconds * 24} f`);
}

/** Makes the second shot so long that the film goes on for more than a minute. */
async function longer(page: Page) {
  await page.locator('[data-do="all.show"]').click();
  await setLength(page, on(page).second, 120);
}

test("a moment is typed as editors type it", async ({ page }, info) => {
  await longer(page);
  const { time, frame, alert } = on(page);
  const type = async (text: string, name: string, n: number) => {
    // A press on the field is enough for what comes to take the place of what is there.
    await time.click();
    await page.keyboard.type(text);
    await time.press("Enter");
    await expect(time).toHaveValue(name);
    await expect(frame).toHaveValue(`${n}`);
  };
  await type("705", "00:00:07:05", 173);
  await type("+12", "00:00:07:17", 185);
  await type("-1:00", "00:00:06:17", 161);
  await expect(alert).toHaveCount(0);
  await type("abc", "00:00:06:17", 161);
  await expect(alert).toContainText('"abc" is no time');
  await page.screenshot({ path: info.outputPath("refused.png"), fullPage: true });
  await type("3.2+0.5", "00:00:03:17", 89);
  await expect(alert).toHaveCount(0);
  await type("173장", "00:00:07:05", 173);
  // Before the beginning there is nothing, nor after the end.
  await type("-1:00:00", "00:00:00:00", 0);
  await type("9:00:00", "00:02:02:11", 2939);

  // One after another without another press, and Escape takes back what was typed.
  await time.click();
  await page.keyboard.type("1");
  await time.press("Enter");
  await expect(frame).toHaveValue("1");
  await page.keyboard.type("+2");
  await time.press("Enter");
  await expect(frame).toHaveValue("3");
  await page.keyboard.type("50");
  await time.press("Escape");
  await expect(time).toHaveValue("00:00:00:03");

  // The second press puts the caret, so that a part can be typed anew.
  await time.click();
  await time.click();
  await time.press("End");
  await time.press("Backspace");
  await page.keyboard.type("5");
  await time.press("Enter");
  await expect(frame).toHaveValue("5");
});

test("a moment typed right after the film became longer is found", async ({ page }) => {
  // All that the engine says comes late, in its order.
  await page.addInitScript(() => {
    const own = Object.getOwnPropertyDescriptor(Worker.prototype, "onmessage");
    if (!own) throw new Error("there are no workers");
    const late = (hear: (event: MessageEvent) => void) => (event: MessageEvent) =>
      setTimeout(() => hear(event), 200);
    const set = function (this: Worker, hear: (event: MessageEvent) => void) {
      own.set?.call(this, late(hear));
    };
    Object.defineProperty(Worker.prototype, "onmessage", { ...own, set });
  });
  await open(page);
  await longer(page);
  const { time, frame } = on(page);
  await time.fill("705");
  await time.press("Enter");
  await expect(frame).toHaveValue("173");
  await expect(time).toHaveValue("00:00:07:05");
});

test("all timecodes of a film begin with its first one", async ({ page }, info) => {
  await longer(page);
  const { time, frame, start, drop, hour, rate, alert, second } = on(page);
  await expect(second).toContainText("00:00:02:12");
  await expect(drop).toHaveCount(0);
  await hour.selectOption("01:00:00:00");
  await expect(start).toHaveValue("01:00:00:00");
  await time.fill("705");
  await time.press("Enter");
  await expect(time).toHaveValue("01:00:07:05");
  await expect(frame).toHaveValue("173");
  await expect(second).toContainText("01:00:02:12");
  await second.click();
  await expect(page.locator("[data-time]")).toHaveText("01:00:02:12 · 120 s · 2880 f");

  await rate.selectOption("30000/1001");
  await expect(drop).not.toBeChecked();
  await frame.fill("1800");
  await expect(time).toHaveValue("01:01:00:00");
  await drop.click();
  await expect(start).toHaveValue("01:00:00;00");
  await expect(time).toHaveValue("01:01:00;02");
  const starts = page.getByRole("group", { name: "Film settings" }).getByRole("row");
  await expect(starts.last()).toContainText("01:00:02;15");
  await page.screenshot({ path: info.outputPath("drop.png"), fullPage: true });

  // What is typed is made one that there is, and what cannot be is refused.
  await start.fill("00:01:00;00");
  await start.press("Enter");
  await expect(start).toHaveValue("00:01:00;02");
  await start.fill("25:61:61:99");
  await start.press("Enter");
  await expect(alert).toContainText("minutes go to 59");
  await expect(start).toHaveValue("00:01:00;02");
  await rate.selectOption("24/1");
  await expect(start).toHaveValue("00:01:00:01");
  await expect(drop).toHaveCount(0);
});

test("a shot has as many frames everywhere as the engine gives it", async ({ page }, info) => {
  const { hour, rate, drop } = on(page);
  const blocks = page.locator("[data-shot]");
  await page.locator('[data-do="all.show"]').click();
  for (const at of [0, 1]) await setLength(page, blocks.nth(at), 2);
  for (let count = 3; count <= 20; count++) {
    // A new one comes after the one on screen, and is two seconds long.
    await page.getByRole("button", { name: "+ Shot" }).click();
    await expect(blocks).toHaveCount(count);
  }
  const rows = page.getByRole("group", { name: "Film settings" }).locator("tbody tr");
  /** What the blocks say, after it is seen that the table of the engine says the same. */
  const counts = async (film: number) => {
    let all: number[] = [];
    await expect(async () => {
      const said = (await blocks.allTextContents()).map((text) =>
        /(\S+) · 2 s · (\d+) f/.exec(text)?.slice(1),
      );
      const cells = await rows.evaluateAll((all) =>
        all.map((row) => [1, 3].map((at) => row.children[at]?.textContent?.split(" → ").at(-1))),
      );
      expect(said).toEqual(cells);
      all = said.map((one) => Number(one?.[1]));
      expect(all.reduce((a, b) => a + b, 0)).toBe(film);
    }).toPass();
    return all;
  };
  await hour.selectOption("01:00:00:00");
  expect(new Set(await counts(960))).toEqual(new Set([48]));
  await rate.selectOption("30000/1001");
  await drop.click();
  expect((await counts(1199))[8]).toBe(59);
  await expect(blocks.nth(8)).toContainText("01:00:16;00 · 2 s · 59 f");
  await blocks.nth(8).click();
  await expect(page.locator("[data-time]")).toHaveText("01:00:16;00 · 2 s · 59 f");
  await page.screenshot({ path: info.outputPath("frames.png"), fullPage: true });
  await rate.selectOption("24000/1001");
  expect(new Set(await counts(959))).toEqual(new Set([47, 48]));
});

test("Escape takes back a frame that was typed while the film plays", async ({ page }) => {
  await page.getByRole("button", { name: "Play", exact: true }).click();
  const frame = page.getByRole("spinbutton", { name: "Frame", exact: true });
  const now = async () => Number(await frame.getAttribute("aria-valuenow"));
  await expect.poll(now).toBeGreaterThan(20);
  const was = await now();
  await frame.fill("2");
  await frame.press("Escape");
  await expect.poll(now).toBeGreaterThanOrEqual(was);
  // It did not come there by itself: that would take a second.
  expect(await now()).toBeLessThan(was + 24);
});

test("while a film plays its timecode is always that of its frame", async ({ page }) => {
  await longer(page);
  const { time, frame } = on(page);
  await page.locator('[data-do="play.toggle"]').click();
  const seen = await page.evaluate(async () => {
    const box = (name: string) =>
      document.querySelector<HTMLInputElement>(`[aria-label="${name}"]`);
    const all: [string, string][] = [];
    const end = performance.now() + 2000;
    while (performance.now() < end) {
      all.push([box("Timecode")?.value ?? "", box("Frame")?.value ?? ""]);
      await new Promise(requestAnimationFrame);
    }
    return all;
  });
  expect(new Set(seen.map(([, n]) => n)).size).toBeGreaterThan(5);
  const two = (x: number) => String(Math.floor(x)).padStart(2, "0");
  for (const [name, n] of seen)
    expect(name).toBe(`00:00:${two(Number(n) / 24)}:${two(Number(n) % 24)}`);

  // It goes on, but not over what somebody types.
  await time.click();
  await page.keyboard.type("1:00", { delay: 200 });
  await expect(time).toHaveValue("1:00");
  const before = Number(await frame.inputValue());
  await expect.poll(async () => Number(await frame.inputValue())).toBeGreaterThan(before);
  await expect(time).toHaveValue("1:00");
  await time.press("Enter");
  await expect(time).toHaveValue(/^00:00:0[1-3]:/);
});
