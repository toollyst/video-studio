import { appendFileSync, cpSync, writeFileSync } from "node:fs";
import { expect, type Locator, type Page, type TestInfo, test } from "@playwright/test";

const FRAME = 29_400_000;
const SCENE = "sc_01kdvdna02e008000000000002";
const A = "pl_01kdvdna0ce00800000000000c";
const C = "pl_01kdvdna0ee00800000000000e";

const errors: string[] = [];
test.beforeEach(async ({ page }) => {
  errors.length = 0;
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  await page.addInitScript(() => {
    const asked: string[] = [];
    const Real = Worker;
    window.Worker = class extends Real {
      constructor(...all: ConstructorParameters<typeof Worker>) {
        super(...all);
        const post = this.postMessage.bind(this);
        this.postMessage = (ask: { do: string }, more: never) => {
          asked.push(ask.do);
          post(ask, more);
        };
        this.addEventListener("message", ({ data }) => "small" in data && asked.push("small"));
      }
    };
    Object.assign(window, { asked });
  });
  await page.goto("/");
});
test.afterEach(() => expect(errors).toEqual([]));

const on = (page: Page) => ({
  blocks: page.locator("[data-shot]"),
  joints: page.locator("[data-joint]"),
  cameras: page.getByRole("region", { name: "Cut to" }).getByRole("button"),
  play: page.locator('[data-do="play.toggle"]'),
  frame: page.getByLabel("Frame", { exact: true }),
  tool: page.getByRole("button", { name: "Cut tool" }),
  alert: page.getByRole("alert"),
});
const frameOf = async (page: Page) => Number(await on(page).frame.inputValue());
/** What the blocks say: the name of the camera and how long it is. */
const row = async (page: Page) =>
  (await on(page).blocks.allTextContents()).map((text) => text.replace(/^.*Camera /, ""));

/** Opens a film in which each shot has this many frames, all of the same scene with 3 cameras. */
async function open(page: Page, info: TestInfo, frames: number[]) {
  const folder = info.outputPath("film");
  cpSync("tests/projects/two-shots", folder, { recursive: true });
  const third = { id: C, entity: "en_01kdvdna07e008000000000007", order: "a5", label: "Camera C" };
  const line = JSON.stringify({ ...third, at: { p: [-6, 3, 12] } });
  appendFileSync(`${folder}/scenes/${SCENE}/placements.jsonl`, `${line}\n`);
  let skip = 0;
  const shots = frames.map((frames, at) => {
    const number = String(at + 1).padStart(4, "0");
    const id = `sh_${number.padStart(26, "0")}`;
    const [length, from] = [frames * FRAME, skip];
    skip += length;
    const of = { kind: "live", scene: SCENE, camera: A, length, skip: from };
    // These are in the order of their letters, too.
    return JSON.stringify({ id, order: `c${number}5`, number: `001-${number}0`, ...of });
  });
  const text = ['{"format":"shots/2"}', ...shots, ""].join("\n");
  writeFileSync(`${folder}/films/fi_01kdvdna01e008000000000001/shots.jsonl`, text);
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles(folder);
  // With thousands of shots a busy computer needs a while until all of them are there.
  const patient = { timeout: 30_000 };
  await expect(on(page).blocks).toHaveCount(frames.length, patient);
  await expect(on(page).play).toHaveText("Play", patient);
}

test("a camera for each number, while the film plays on", async ({ page }, info) => {
  const { blocks, play, cameras } = on(page);
  // On a busy computer all of this takes many seconds, and the film may not be over before.
  await open(page, info, [480]);
  await page.keyboard.press("Space");
  await expect(play).toHaveText("Stop");
  for (const [at, key] of ["Digit2", "Digit3", "Digit1"].entries()) {
    const before = await frameOf(page);
    await expect.poll(() => frameOf(page)).toBeGreaterThan(before + 9);
    await page.keyboard.press(key);
    await expect(blocks).toHaveCount(at + 2);
    await expect(play).toHaveText("Stop");
    const cut = await frameOf(page);
    await expect.poll(() => frameOf(page)).toBeGreaterThan(cut);
    await expect(cameras.nth(Number(key.at(-1)) - 1)).toHaveAttribute("aria-current", "true");
    await page.screenshot({ path: info.outputPath(`cut-${at + 1}.png`) });
  }
  await page.keyboard.press("Space");
  await expect(play).toHaveText("Play");
  expect((await row(page)).map((text) => text[0])).toEqual(["A", "B", "C", "A"]);
  const seconds = (await row(page)).map((text) => Number.parseFloat(text.split(" · ")[1] ?? ""));
  expect(seconds.reduce((all, one) => all + one)).toBeCloseTo(20, 1);
  for (const left of [3, 2, 1]) {
    await page.keyboard.press("Control+z");
    await expect(blocks).toHaveCount(left);
  }
  expect(await row(page)).toEqual(["A 00:00:00:00 · 20 s · 480 f"]);
});

test("the keys and the list cut, or only change the camera", async ({ page }, info) => {
  const { blocks, cameras, frame } = on(page);
  await open(page, info, [120]);
  await expect(cameras).toHaveText(["1 Camera A", "2 Camera B", "3 Camera C"]);
  await frame.fill("48");
  await frame.blur();
  await page.keyboard.press("Control+b");
  await expect(blocks).toHaveCount(2);
  await cameras.nth(1).click();
  await expect
    .poll(() => row(page))
    .toEqual(["A 00:00:00:00 · 2 s · 48 f", "B 00:00:02:00 · 3 s · 72 f"]);
  await expect(cameras.nth(1)).toHaveAttribute("aria-current", "true");
  await frame.fill("72");
  await frame.blur();
  await page.keyboard.press("Alt+Digit3");
  await expect
    .poll(() => row(page))
    .toEqual(["A 00:00:00:00 · 2 s · 48 f", "C 00:00:02:00 · 3 s · 72 f"]);
  // The same camera once more, one that is not there, and places where it is a number.
  await page.keyboard.press("3");
  await page.keyboard.press("9");
  await page.keyboard.press("Alt+Digit9");
  await blocks.first().click();
  await page.getByLabel("Name", { exact: true }).press("2");
  await page.keyboard.press("Escape");
  await frame.press("2");
  await frame.blur();
  const show = page.getByRole("combobox", { name: "Show" });
  await show.selectOption("001 Scene 1");
  await page.keyboard.press("2");
  const options = page.getByRole("combobox", { name: "Camera" }).locator("option");
  await expect(options).toHaveText(["1 Camera A", "2 Camera B", "3 Camera C"]);
  await expect(cameras).toHaveCount(0);
  await show.selectOption("Film");
  await expect(cameras).toHaveCount(3);
  expect(await row(page)).toEqual(["A 00:00:00:00 · 2 s · 48 f", "C 00:00:02:00 · 3 s · 72 f"]);
  // The list has the focus now, and still a number is a camera.
  await show.focus();
  await page.keyboard.press("2");
  await expect.poll(async () => (await row(page))[0]?.[0]).not.toBe("C");
  await expect(show).toHaveValue(/^fi_/);
});

/** Where a block ends, and where the middle of it is. */
async function edges(block: Locator) {
  const box = await block.boundingBox();
  if (!box) throw new Error("no such block");
  return { ...box, middle: box.x + box.width / 2, end: box.x + box.width };
}

test("the tool cuts where it is pressed, and Delete joins or takes out", async ({ page }, info) => {
  const { blocks, joints, tool, alert, frame } = on(page);
  await open(page, info, [120]);
  const { x, y, width } = await edges(blocks.first());
  await page.keyboard.press("b");
  await expect(tool).toHaveAttribute("aria-pressed", "true");
  for (const [at, part] of [0.31, 0.62].entries()) {
    await page.mouse.click(x + part * width, y + 60);
    await expect(blocks).toHaveCount(at + 2);
    const { end } = await edges(blocks.nth(at));
    expect(Math.abs(end - (x + part * width))).toBeLessThan(width / 120 + 1);
  }
  await expect(frame).toHaveValue("0");
  await page.keyboard.press("Escape");
  await expect(tool).toHaveAttribute("aria-pressed", "false");
  await blocks.last().click();
  await expect(blocks).toHaveCount(3);
  await expect(blocks.last()).toHaveAttribute("aria-pressed", "true");
  await expect(frame).not.toHaveValue("0");

  await joints.first().click();
  await expect(joints.first()).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator("[data-shot][aria-pressed=true]")).toHaveCount(0);
  await page.keyboard.press("Delete");
  await expect(blocks).toHaveCount(2);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(blocks).toHaveCount(3);

  const [first, middle = "", last = ""] = await row(page);
  await blocks.nth(1).click();
  await page.keyboard.press("Backspace");
  await expect(blocks).toHaveCount(2);
  // The last one now begins where the one before it did.
  const moved = last.slice(0, 2) + middle.slice(2, 13) + last.slice(13);
  expect(await row(page)).toEqual([first, moved]);
  await joints.first().click();
  await page.keyboard.press("Delete");
  await expect(alert).toContainText(/begins 1\.\d{3} s after the moment where shot 001-00\d+ ends/);
  await expect(blocks).toHaveCount(2);
});

test("without a shot there is one button, and new ones come in their order", async ({
  page,
}, info) => {
  const { blocks } = on(page);
  await open(page, info, [24, 24]);
  for (const left of [1, 0]) {
    await blocks.first().click();
    await page.keyboard.press("Delete");
    await expect(blocks).toHaveCount(left);
  }
  const shots = page.getByRole("group", { name: "Shots" });
  await expect(shots.getByRole("button")).toHaveText(["Make a shot"]);
  await shots.getByRole("button").click();
  for (let count = 1; count < 5; count++) {
    await expect(blocks).toHaveCount(count);
    await page.getByRole("button", { name: "+ Shot" }).click();
  }
  await expect(blocks).toHaveCount(5);
  const numbers = await blocks.locator("small").allTextContents();
  expect(numbers).toEqual(numbers.toSorted());
  await expect(on(page).frame).toHaveValue("192");
});

test("the small pictures wait until the film stands", async ({ page }, info) => {
  const { blocks, play } = on(page);
  await open(page, info, [60, 60, 480]);
  const drawn = () =>
    page.evaluate(() => {
      const { asked } = window as never as { asked: string[] };
      return asked.splice(0).filter((one) => one === "small").length;
    });
  await expect(blocks.locator("canvas:not([data-drawn='0'])")).toHaveCount(3);
  await drawn();
  // One is wanted, and in the same moment it begins to play.
  await page.keyboard.press("Alt+Digit2");
  await page.waitForFunction(() =>
    (window as never as { asked: string[] }).asked.includes("wantSmall"),
  );
  await page.keyboard.press("Space");
  await expect(play).toHaveText("Stop");
  await expect.poll(() => frameOf(page)).toBeGreaterThan(5);
  await drawn();
  await page.keyboard.press("Alt+Digit3");
  await expect.poll(async () => (await row(page))[0]?.[0]).toBe("C");
  await blocks.last().click();
  await expect.poll(() => frameOf(page)).toBeGreaterThan(125);
  await expect(play).toHaveText("Stop");
  expect(await drawn()).toBe(0);
  await page.keyboard.press("Space");
  await expect.poll(drawn).toBeGreaterThan(0);

  // All of it goes away while it plays.
  await page.keyboard.press("Space");
  await expect(play).toHaveText("Stop");
  for (const left of [2, 1, 0]) {
    await blocks.first().click();
    await page.getByLabel("In the film").click();
    await expect(blocks).toHaveCount(left);
  }
  await expect(page.locator("[data-off]")).toHaveCount(3);
});

test("small pictures are drawn while a film is made, and go before it", async ({ page }, info) => {
  test.slow();
  const small = on(page).blocks.locator("canvas");
  await open(
    page,
    info,
    Array.from({ length: 40 }, () => 12),
  );
  await expect(small.and(page.locator("[data-drawn='1']")).first()).toBeVisible();
  await page.locator('[data-do="export.open"]').click();
  await page.locator('[data-do="jobs.show"]').click();
  const jobs = page.locator("[data-job]");
  await expect(jobs).toHaveCount(0);
  await page.locator('[data-do="export.video"]').click();
  await expect(jobs.first()).toContainText(/ [1-9]\d* \/ 480,/);
  await page.getByRole("button", { name: "Box (prop)" }).click();
  await page.evaluate(() => {
    const list = document.querySelector(".jobs");
    const look = () => {
      const text = list?.querySelector("[data-job]")?.textContent ?? "";
      if (text.startsWith("Small pictures")) Object.assign(window, { first: text });
    };
    // Those of the library can still be drawn, and then only the numbers change.
    look();
    const what = { childList: true, characterData: true, subtree: true };
    if (list) new MutationObserver(look).observe(list, what);
  });
  await page.getByLabel("color", { exact: true }).fill("#ff0000");
  await expect(small.first()).toHaveAttribute("data-drawn", "2");
  await expect
    .poll(() => page.evaluate(() => (window as { first?: string }).first ?? ""))
    .toContain("/ ");
  await expect(jobs).toHaveCount(1);
  await expect(jobs).toHaveAttribute("data-state", "running");
  await page.locator('[data-do="job.cancel"]').click();
  await expect(jobs).toHaveCount(0);
});

test("two thousand shots stand still while the film plays", async ({ page }, info) => {
  test.slow();
  const { play } = on(page);
  await open(
    page,
    info,
    Array.from({ length: 2000 }, () => 2),
  );
  await play.click();
  await expect.poll(() => frameOf(page), { timeout: 30_000 }).toBeGreaterThan(5);
  await page.evaluate(() => {
    const changed: string[] = [];
    const observer = new MutationObserver((all) => {
      for (const { target, attributeName, type } of all) {
        const head = target instanceof HTMLElement && "head" in target.dataset;
        changed.push(head && attributeName === "style" ? "head" : type);
      }
    });
    const strip = document.querySelector(".strip");
    if (strip) {
      observer.observe(strip, {
        attributes: true,
        characterData: true,
        childList: true,
        subtree: true,
      });
    }
    Object.assign(window, { changed });
  });
  // Counts what was seen, not the frames: on a busy computer many of them go by unseen.
  const seen = () => page.evaluate(() => (window as never as { changed: string[] }).changed);
  await expect.poll(async () => (await seen()).length, { timeout: 30_000 }).toBeGreaterThan(30);
  const changed = await seen();
  expect(new Set(changed)).toEqual(new Set(["head"]));
  await play.click();
});
