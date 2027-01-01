import { expect, type Page, test } from "@playwright/test";
import { listen } from "./help/film.ts";
import { settled } from "./help/saver.ts";
import { still } from "./help/still.ts";

listen();
test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(on(page).button).toHaveText("Play");
});

const on = (page: Page) => ({
  button: page.locator('[data-do="play.toggle"]'),
  slider: page.getByRole("slider", { name: "Time" }),
  frame: page.getByLabel("Frame", { exact: true }),
  line: page.locator("[data-now-shot]"),
  missed: page.locator("[data-missed]"),
});
const frameOf = async (page: Page) => Number(await on(page).frame.inputValue());

test("the space bar plays the film and stops it where it is", async ({ page }) => {
  const { button, frame } = on(page);
  await page.getByLabel("Open a project folder").focus();
  await page.keyboard.press("Space");
  await expect(button).toHaveText("Stop");
  await expect(button).toHaveAttribute("aria-pressed", "true");
  // However busy this computer is, it goes on.
  await expect.poll(() => frameOf(page), { intervals: [50] }).toBeGreaterThan(20);
  await page.keyboard.press("Space");
  await expect(button).toHaveText("Play");
  const stopped = await frameOf(page);
  expect(stopped).toBeLessThan(95);
  await settled(page);
  await expect(frame).toHaveValue(`${stopped}`);

  // Also on the button itself, which would be pressed a second time by that.
  await button.click();
  await expect(button).toHaveText("Stop");
  await page.keyboard.press("Space");
  await expect(button).toHaveText("Play");
  await settled(page);
  await expect(button).toHaveText("Play");
});

test("a film goes from shot to shot and stops at its end", async ({ page }) => {
  const { button, frame, line } = on(page);
  const canvas = page.locator('[data-panel="view"] canvas');
  await frame.fill("95");
  await expect(line).toHaveText("Shot 001-0020 · Camera B");
  await settled(page);
  const last = await still(canvas);
  await frame.fill("50");
  await expect(line).toHaveText("Shot 001-0010 · Camera A");
  await button.click();
  await expect(line).toHaveText("Shot 001-0020 · Camera B");
  await expect(button).toHaveText("Stop");
  await expect(button).toHaveText("Play");
  await expect(frame).toHaveValue("95");
  await expect(async () => {
    expect((await canvas.screenshot()).equals(last)).toBe(true);
  }).toPass({ timeout: 10_000 });
});

test("whoever goes elsewhere while it plays goes on from there", async ({ page }) => {
  const { button, frame, slider, line } = on(page);
  await frame.fill("40");
  await button.click();
  await expect(line).toHaveText("Shot 001-0020 · Camera B");
  await slider.fill("10");
  expect(await frameOf(page)).toBeLessThan(40);
  await expect(line).toHaveText("Shot 001-0010 · Camera A");
  await expect(button).toHaveText("Stop");
  const before = await frameOf(page);
  await expect.poll(() => frameOf(page)).toBeGreaterThan(before);
  await page.locator("[data-shot]").last().click();
  const there = await frameOf(page);
  expect(there).toBeGreaterThanOrEqual(60);
  await expect(button).toHaveText("Stop");
  await expect.poll(() => frameOf(page)).toBeGreaterThan(there);
});

test("the number of a frame can be typed while the film goes on", async ({ page }) => {
  const { button, frame, slider } = on(page);
  await frame.evaluate((box) => {
    const went: string[] = [];
    Object.assign(window, { went });
    const slider = document.querySelector<HTMLInputElement>('[type="range"]');
    box.addEventListener("input", () => setTimeout(() => went.push(slider?.value ?? "")));
  });
  const went = () => page.evaluate(() => (window as never as { went: string[] }).went);

  // Slowly, as by hand: the film shows many frames between any two of these.
  await button.click();
  await frame.dblclick();
  await page.waitForTimeout(300);
  // On a slow machine the number can change between the two clicks, and then none is chosen.
  await page.keyboard.press("Control+a");
  await page.keyboard.type("50", { delay: 250 });
  expect(await went()).toEqual(["5", "50"]);
  await expect(frame).toHaveValue("50");
  await expect.poll(async () => Number(await slider.inputValue())).toBeGreaterThan(55);

  // Where it ends is said, and what is typed then takes the place of that.
  await expect(button).toHaveText("Play");
  await expect(frame).toHaveValue("95");
  await page.keyboard.type("10", { delay: 250 });
  expect(await went()).toEqual(["5", "50", "1", "10"]);
  await expect(frame).toHaveValue("10");

  // Whoever leaves the box sees the film go on in there.
  await button.click();
  await frame.dblclick();
  await page.keyboard.type("20", { delay: 250 });
  await expect(frame).toHaveValue("20");
  await frame.blur();
  await expect.poll(() => frameOf(page)).toBeGreaterThan(20);
  await expect(button).toHaveText("Stop");

  // It also stays when it is the very number that just ran by.
  const same = await frame.evaluate((box: HTMLInputElement) => {
    box.select();
    const { value } = box;
    document.execCommand("insertText", false, value);
    return value;
  });
  await page.waitForTimeout(250);
  await expect(button).toHaveText("Stop");
  await expect(frame).toHaveValue(same);
});

test.describe("with a hand on what the engine says", () => {
  test.use({
    page: async ({ page }, use) => {
      await page.addInitScript(() => {
        const Real = Worker;
        window.Worker = class extends Real {
          constructor(...all: ConstructorParameters<typeof Worker>) {
            super(...all);
            Object.assign(window, { engine: this });
          }
        };
      });
      await use(page);
    },
  });

  test("letters stay letters, and frames are only missed when some are", async ({ page }) => {
    const { button, missed } = on(page);
    await page.getByRole("button", { name: "Box (prop)" }).click();
    const name = page.getByLabel("Name");
    await name.fill("Big");
    await name.press("Space");
    await expect(name).toHaveValue("Big ");
    await expect(button).toHaveText("Play");
    await name.press("Escape");

    await button.click();
    await expect(button).toHaveText("Stop");
    const show = page.getByRole("combobox", { name: "Show" });
    await show.selectOption("001 Scene 1");
    await expect(button).toHaveCount(0);
    await show.selectOption("Film");
    await expect(button).toHaveText("Play");
    const at = await frameOf(page);
    await settled(page);
    expect(await frameOf(page)).toBe(at);

    const say = (missed: number) =>
      page.evaluate((missed) => {
        const all = { rate: 0, from: null, to: null, again: false };
        const data = { film: null, at: 0, playing: false, missed, ...all, look: null };
        const { engine } = window as never as { engine: Worker };
        engine.dispatchEvent(new MessageEvent("message", { data }));
      }, missed);
    await say(0);
    await expect(missed).toHaveCount(0);
    await say(12);
    await expect(missed).toHaveText("Missed frames 12");
  });
});

test("the box for the frame says which one is seen, whatever was typed", async ({ page }) => {
  const { frame, slider } = on(page);
  for (const [typed, is] of [
    ["99999", "95"],
    ["-5", "0"],
    ["2.4", "2"],
    ["96", "95"],
    ["", "95"],
    ["12", "12"],
  ] as const) {
    await frame.fill(typed);
    await expect(frame).toHaveValue(typed);
    await frame.press("Enter");
    await expect(frame).toHaveValue(is);
    await expect(slider).toHaveValue(is);
  }
  // And what is typed next takes its place.
  await page.keyboard.type("30");
  await expect(frame).toHaveValue("30");
});

/** A sound device that counts, says that it does, or is not there, as `window.sound` wants it. */
const makeDevice = () => {
  let [counted, since] = [0, performance.now()];
  const count = () => {
    const now = performance.now();
    if (Object.assign(window).sound === "counts") counted += (now - since) / 1000;
    since = now;
    return counted;
  };
  const node = { connect: (to: object) => to, start: () => {} };
  Object.assign(window, {
    sound: "counts",
    ConstantSourceNode: function Silence() {
      return node;
    },
    GainNode: function Off() {
      return node;
    },
    AudioContext: class {
      state = "suspended";
      baseLatency = 0;
      get currentTime() {
        return count();
      }
      constructor() {
        if (Object.assign(window).sound === "none") throw new Error("there is none");
        Object.assign(window, { context: this });
      }
      getOutputTimestamp = () => ({ contextTime: count(), performanceTime: performance.now() });
      resume = async () => {
        this.state = "running";
      };
      suspend = async () => {
        this.state = "suspended";
      };
      close = async () => {};
    },
  });
};

test("the sound device counts the time, and without one the film plays all the same", async ({
  page,
}) => {
  test.setTimeout(60_000);
  const { button, frame } = on(page);
  const silent = page.locator("[data-silent]");
  const set = (sound: string) => page.evaluate((sound) => Object.assign(window, { sound }), sound);
  const state = () => page.evaluate(() => Object.assign(window).context?.state);
  const open = async () => {
    await page.reload();
    await expect(page.getByLabel("Open a project folder")).toBeEnabled();
    await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
    await expect(button).toHaveText("Play");
  };
  await page.addInitScript(makeDevice);
  await open();
  expect(await state()).toBeUndefined();
  await button.click();
  await expect.poll(state).toBe("running");
  await expect.poll(() => frameOf(page), { intervals: [50] }).toBeGreaterThan(20);
  await expect(silent).toHaveCount(0);

  // It says that it runs, but nothing is heard any more. The film does not wait for it for long.
  await set("stands");
  await expect(silent).toHaveText("Plays without a sound device");
  await expect(button).toHaveText("Play");
  await expect(frame).toHaveValue("95");
  await expect(silent).toHaveCount(0);
  await expect.poll(state).toBe("suspended");

  // There is one again.
  await set("counts");
  await button.click();
  await expect.poll(() => frameOf(page), { intervals: [50] }).toBeGreaterThan(20);
  await expect(silent).toHaveCount(0);
  await button.click();
  await expect.poll(state).toBe("suspended");

  await page.addInitScript(() => Object.assign(window, { sound: "none" }));
  await open();
  await button.click();
  await expect(silent).toHaveCount(1);
  await expect(button).toHaveText("Play");
  await expect(frame).toHaveValue("95");
});
