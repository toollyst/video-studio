import { expect, type Page, test } from "@playwright/test";
import { listen } from "./help/film.ts";
import { call } from "./help/kept.ts";

test.use({ viewport: { width: 1601, height: 1600 } });

listen();

const CAMERA = "pl_01kdvdna0ce00800000000000c";
const BOX = "pl_01kdvdna0ae00800000000000a";
const SHOT = "sh_01kdvdna0pe00800000000000p";
const id = (kind: string, n: number) => `${kind}_${String(n).padStart(26, "0")}`;

const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const level = (page: Page, name: string) => page.locator(`[data-level=${name}]`);
async function enter(page: Page, name: string, text: string) {
  await field(page, name).fill(text);
  await field(page, name).press("Enter");
}
async function open(page: Page) {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-do="play.toggle"]')).toHaveText("Play");
}
const undo = (page: Page) => page.keyboard.press("Control+z");

/** Where the camera is and which way it looks now, as the page says it with two digits. */
async function now(page: Page): Promise<number[]> {
  const text = await page.locator(`[data-now="${CAMERA}"]`).textContent();
  return (text?.match(/-?\d+\.\d\d/g) ?? []).slice(0, 6).map(Number);
}
async function isNow(page: Page, wanted: number[]) {
  await expect(async () => {
    const is = await now(page);
    expect(is).toHaveLength(6);
    for (const [i, x] of wanted.entries()) {
      expect(Math.abs((is[i] ?? 9e9) - x), `${is} ${wanted}`).toBeLessThan(0.016);
    }
  }).toPass({ timeout: 10_000 });
}
/** The direction from one place to another. */
function toward(from: number[], to: number[]): number[] {
  const way = to.map((x, i) => x - (from[i] ?? 0));
  const far = Math.hypot(...way);
  return way.map((x) => x / far);
}

const SECOND = 705_600_000;
/** From (0, 2.2, 14) to (4, 2.2, 14) within so many seconds. */
async function goes(page: Page, within = 2) {
  for (const [n, x] of [0, 4].entries()) {
    const ids = { point: id("pt", n), start: id("pt", 9), take: id("tk", n), layer: id("ly", n) };
    const args = { placement: CAMERA, t: n * within * SECOND, p: [x, 2.2, 14], ...ids };
    expect(await call(page, "motion.setPointAt", args)).not.toContain("missing");
  }
}

test("a camera gets an arm, a head and a hand, and each can be switched off", async ({
  page,
}, info) => {
  await open(page);
  await goes(page);
  const scene = page.getByRole("tree", { name: "In this scene" });
  await scene.getByRole("treeitem", { name: "Camera A (camera)", exact: true }).click();
  await enter(page, "Frame", "48");
  await isNow(page, [4, 2.2, 14, 0, 0, -1]);
  await expect(field(page, "Dolly: On")).toBeChecked();

  await enter(page, "Arm length m", "2");
  await isNow(page, [4, 2.2, 12]);
  await enter(page, "Arm raise °", "30");
  await isNow(page, [4, 3.2, 14 - Math.sqrt(3), 0, 0, -1]);
  const eye = [4, 3.2, 14 - Math.sqrt(3)];

  // The box is at (0, 0.7, 2) by then, and the ball always at (3, 1, -4).
  const [box, ball] = [toward(eye, [0, 0.7, 2]), toward(eye, [3, 1, -4])];
  const head = level(page, "head");
  await head.getByRole("combobox", { name: "Look at", exact: true }).selectOption({ label: "Box" });
  await isNow(page, [...eye, ...box]);
  await expect(head.locator("li")).toHaveText(["always · look at Box · 00:00:00:00 blend 100%"]);

  // From here on it looks at the ball, and that takes a second.
  await head
    .getByRole("combobox", { name: "From here on", exact: true })
    .selectOption({ label: "Ball" });
  await enter(page, "Head: how long the new one comes in", "1s");
  await head.getByRole("button", { name: "Add span", exact: true }).click();
  await expect(head.locator("li").nth(1)).toHaveText(
    "00:00:02:00 – · look at Ball · 00:00:01:00 blend 0%",
  );
  await isNow(page, [...eye, ...box]);
  await enter(page, "Frame", "60");
  await expect(head.locator("li").nth(1)).toHaveText(/ 50%$/);
  await enter(page, "Frame", "84");
  await isNow(page, [...eye, ...ball]);

  // A hand that holds it. Off is as before, to the last digit.
  await enter(page, "Hand size % of the picture", "30");
  await expect(level(page, "hand")).toHaveAttribute("data-counts", "true");
  // By chance it can hold it straight for a moment, but not each time.
  const straight = String(ball.map((x) => Number(x.toFixed(2))));
  const seen: string[] = [];
  for (const frame of ["86", "88", "90", "92", "84"]) {
    await enter(page, "Frame", frame);
    await expect(field(page, "Frame")).toHaveValue(frame);
    seen.push(String((await now(page)).slice(3)));
  }
  await expect
    .poll(async () => {
      seen.push(String((await now(page)).slice(3)));
      return seen.some((is) => is !== straight);
    })
    .toBe(true);
  await info.attach("levels", { body: await page.screenshot(), contentType: "image/png" });
  await field(page, "Hand: On").click();
  await expect(field(page, "Hand: On")).not.toBeChecked();
  await expect(level(page, "hand")).toContainText("it is off");
  await isNow(page, [...eye, ...ball]);

  // All of it back, one after another: the hand on, its size, the span, and the box.
  for (let n = 0; n < 4; n++) await undo(page);
  await isNow(page, [...eye, 0, 0, -1]);
  await expect(head.locator("li")).toHaveCount(0);
});

const inScene = (page: Page, name: string) =>
  page
    .getByRole("tree", { name: "In this scene" })
    .locator("[aria-selected]")
    .filter({ hasText: name });
/** Where the box and the camera are at frame 70. */
async function both(page: Page): Promise<number[][]> {
  const args = { placements: [BOX, CAMERA], t: (70 * 705_600_000) / 24 };
  const { all }: { all: { p: number[] }[] } = JSON.parse(await call(page, "where", args));
  return all.map(({ p }) => p);
}
/** Presses there in the picture, goes some way, and lets go. */
async function drag(page: Page, at: [number, number], by: [number, number]) {
  const box = await page.locator("[data-panel=view] canvas").boundingBox();
  const [x, y] = [
    (box?.x ?? 0) + (box?.width ?? 0) * at[0],
    (box?.y ?? 0) + (box?.height ?? 0) * at[1],
  ];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + by[0], y + by[1], { steps: 4 });
  await page.mouse.up();
}
const points = (page: Page) => page.getByRole("list", { name: "Points" }).getByRole("listitem");

test("a hand moves a camera on an arm as far as it goes itself", async ({ page }, info) => {
  await open(page);
  await inScene(page, "Camera A").click();
  await enter(page, "Arm length m", "2");
  await enter(page, "Arm raise °", "90");
  await isNow(page, [0, 4.2, 14]);

  // Here the box is in the picture.
  const at: [number, number] = [0.61, 0.7];
  await enter(page, "Frame", "70");
  await isNow(page, [0, 4.2, 14]);
  await drag(page, at, [0, 0]);
  await expect(inScene(page, "Box")).toHaveAttribute("aria-selected", "true");
  await inScene(page, "Camera A").click({ modifiers: ["Control"] });

  const near = (a: number[] = [], b: number[] = []) =>
    expect(Math.hypot(...a.map((x, i) => x - (b[i] ?? 0))), `${a} ${b}`).toBeLessThan(2e-6);
  /** Both go as far, and nothing else happens. */
  const together = async (at: [number, number]) => {
    const [box = [], camera = []] = await both(page);
    await drag(page, at, [20, 0]);
    await expect.poll(async () => (await both(page))[0]).not.toEqual(box);
    const [now = [], eye] = await both(page);
    const by = now.map((x, i) => x - (box[i] ?? 0));
    expect(Math.hypot(...by)).toBeGreaterThan(0.1);
    near(
      eye,
      camera.map((x, i) => x + (by[i] ?? 0)),
    );
  };
  await together(at);
  // It stands somewhere else now, and has no path.
  await inScene(page, "Camera A").click();
  await expect(points(page)).toHaveCount(0);

  // The same with a path, again and again.
  for (const [n, x] of [0, 4].entries()) {
    const ids = { point: id("pt", n), start: id("pt", 9) };
    const args = { placement: CAMERA, t: n * 1_411_200_000, p: [x, 4.2, 14], ...ids };
    expect(await call(page, "motion.setPointAt", args)).not.toContain("refused");
  }
  await isNow(page, [4, 4.2, 14]);
  await expect(points(page)).toHaveCount(2);
  await inScene(page, "Box").click({ modifiers: ["Control"] });
  for (const n of [1, 2, 3]) await together([at[0] + (20 * n) / 960, at[1]]);

  // "Be here at" a place in the picture is that place, however long the arm is.
  await inScene(page, "Camera A").click();
  const here = async () => {
    const [, was] = await both(page);
    await page.keyboard.press("Shift+P");
    await drag(page, [0.5, 0.8], [0, 0]);
    await expect.poll(async () => (await both(page))[1]).not.toEqual(was);
    return [was, (await both(page))[1]];
  };
  const [was = [], long] = await here();
  await page.screenshot({ path: info.outputPath("here.png") });
  await undo(page);
  await isNow(page, was);
  await field(page, "Arm: On").click();
  await isNow(page, [was[0] ?? 0, (was[1] ?? 0) - 2, was[2] ?? 0]);
  near((await here())[1], long);
});

test("a span that is added between two others is the chosen one", async ({ page }) => {
  await open(page);
  await inScene(page, "Camera A").click();
  const head = level(page, "head");
  const add = async (frame: string, count: number, chosen: number) => {
    await enter(page, "Frame", frame);
    await head.getByRole("button", { name: "Add span", exact: true }).click();
    await expect(head.locator("li")).toHaveCount(count);
    const is = head.locator("li").nth(chosen).getByRole("button");
    await expect(is).toHaveAttribute("aria-pressed", "true");
  };
  await add("0", 1, 0);
  await add("60", 2, 1);
  await enter(page, "Head pan °", "50");
  await add("24", 3, 1);
  await expect(field(page, "Head from")).toHaveValue("00:00:01:00");
  await enter(page, "Head pan °", "-20");
  await expect(field(page, "Head pan °")).toHaveValue("-20");
  // What was typed in is about that one alone.
  await head.locator("li").nth(2).getByRole("button").click();
  await expect(field(page, "Head from")).toHaveValue("00:00:02:12");
  await expect(field(page, "Head pan °")).toHaveValue("50");
});

test("from here on has no end until somebody types one", async ({ page }, info) => {
  await open(page);
  await inScene(page, "Camera A").click();
  const head = level(page, "head");
  const span = head.locator("li").first();
  await enter(page, "Frame", "24");
  await head
    .getByRole("combobox", { name: "From here on", exact: true })
    .selectOption({ label: "Box" });
  await head.getByRole("button", { name: "Add span", exact: true }).click();
  await expect(span).toHaveText("00:00:01:00 – · look at Box · 00:00:00:12 blend 0%");
  await expect(field(page, "Head for")).toHaveValue("");
  const looks = async () => {
    const [box = [], camera = []] = await both(page);
    await isNow(page, [...camera, ...toward(camera, box)]);
  };
  await enter(page, "Frame", "70");
  await looks();
  await info.attach("without an end", { body: await page.screenshot(), contentType: "image/png" });

  await enter(page, "Head for", "1.5");
  await expect(span).toHaveText("00:00:01:00–00:00:02:12 · look at Box · 00:00:00:12 blend 4%");
  await enter(page, "Head for", "");
  await expect(span).toHaveText("00:00:01:00 – · look at Box · 00:00:00:12 blend 100%");
  await expect(field(page, "Head from")).toHaveValue("00:00:01:00");
  await looks();

  // What is no time changes nothing, also not together with what is typed after it.
  for (const text of ["2,5", "0:61:00", "1e999"]) {
    await enter(page, "Head from", text);
    await expect(field(page, "Head from")).toHaveValue("00:00:01:00");
    await enter(page, "Head for", text);
    await expect(field(page, "Head for")).toHaveValue("");
  }
  await enter(page, "Head blend", "0.2");
  await expect(span).toHaveText("00:00:01:00 – · look at Box · 00:00:00:05~ blend 100%");
  await enter(page, "Head for", "2s");
  await expect(span).toHaveText("00:00:01:00–00:00:03:00 · look at Box · 00:00:00:05~ blend 100%");
  await enter(page, "Head from", "3,5");
  await expect(field(page, "Head from")).toHaveValue("00:00:01:00");
  await enter(page, "Head for", "");
  await expect(span).toHaveText("00:00:01:00 – · look at Box · 00:00:00:05~ blend 100%");
});

test("what is not typed in stays to the last flick", async ({ page }) => {
  await open(page);
  await inScene(page, "Camera A").click();
  const head = level(page, "head");
  const args = { placement: CAMERA, t: 0 };
  const span = async () => {
    const { levels } = JSON.parse(await call(page, "camera.explain", args));
    const [one] = levels.find((one: { level: string }) => one.level === "head").spans;
    return one && [...one.range, one.blend];
  };
  await enter(page, "Frame", "24");
  await head.getByRole("button", { name: "Add span", exact: true }).click();
  await enter(page, "Head from", "1.234s");
  const from = 870_710_400;
  await expect.poll(span).toEqual([from, null, SECOND / 2]);
  await expect(field(page, "Head from")).toHaveValue("00:00:01:06");
  await enter(page, "Head blend", "0:06");
  await expect.poll(span).toEqual([from, null, SECOND / 4]);
  // Its end goes along with a length, and that does not touch the beginning either.
  await enter(page, "Head for", "+2s");
  await expect.poll(span).toEqual([from, from + 2 * SECOND, SECOND / 4]);
  await enter(page, "Head from", "+12");
  await expect.poll(span).toEqual([from + SECOND / 2, from + 2.5 * SECOND, SECOND / 4]);
});

test("a camera stays where it is, and not where it began", async ({ page }) => {
  await open(page);
  await goes(page);
  await inScene(page, "Camera A").click();
  const dolly = level(page, "base");
  const stays = async (label: string) =>
    dolly
      .getByRole("combobox", { name: label, exact: true })
      .selectOption({ label: "Stays in one place" });
  const stands = async (x: string) => {
    for (const [axis, is] of [x, "2.2", "14"].entries()) {
      await expect(field(page, `Dolly ${"xyz"[axis]} m`)).toHaveValue(is);
    }
  };
  await enter(page, "Frame", "24");
  await isNow(page, [2, 2.2, 14]);
  await stays("From here on");
  await dolly.getByRole("button", { name: "Add span", exact: true }).click();
  await expect(dolly.locator("li")).toHaveText(["00:00:01:00 – · stay · 00:00:00:12 blend 0%"]);
  await stands("2");
  await enter(page, "Frame", "48");
  await isNow(page, [2, 2.2, 14]);

  // The same for one that is always so: it is where it is seen now.
  await undo(page);
  await isNow(page, [4, 2.2, 14]);
  await enter(page, "Frame", "24");
  await isNow(page, [2, 2.2, 14]);
  // The list from before the undo can still be there for a moment.
  await expect(dolly.locator("li")).toHaveCount(0);
  await stays("Where it goes");
  await expect(dolly.locator("li")).toHaveText(["always · stay · 00:00:00:00 blend 100%"]);
  await stands("2");
  await isNow(page, [2, 2.2, 14]);
});

test("what is added here goes on too where time runs back", async ({ page }) => {
  await open(page);
  await inScene(page, "Camera A").click();
  await enter(page, "Later by", "2s");
  await enter(page, "Speed of time", "-1");
  await enter(page, "Frame", "24");
  const head = level(page, "head");
  const span = head.locator("li");
  const box = "look at Box · 00:00:00:12 blend";
  await head
    .getByRole("combobox", { name: "From here on", exact: true })
    .selectOption({ label: "Box" });
  await head.getByRole("button", { name: "Add span", exact: true }).click();
  await expect(span).toHaveText([`00:00:01:00 – · ${box} 100%`]);
  await expect(span.getByRole("button")).toHaveAttribute("aria-pressed", "true");
  await expect(field(page, "Head from")).toHaveValue("00:00:01:00");
  await expect(field(page, "Head for")).toHaveValue("");
  await enter(page, "Frame", "90");
  await expect(span).toHaveText([/ 100%$/]);

  await enter(page, "Head for", "2s");
  await expect(span).toHaveText([`00:00:01:00–-00:00:01:00 · ${box} 0%`]);
  await expect(field(page, "Head for")).toHaveValue("00:00:02:00");
  await enter(page, "Head for", "");
  await expect(span).toHaveText([`00:00:01:00 – · ${box} 100%`]);
  // How long it takes to come in is all that this changes.
  await enter(page, "Head blend", "1:00");
  await expect(span).toHaveText([`00:00:01:00 – · ${box.replace("00:12", "01:00")} 100%`]);

  // What comes later on screen is chosen as well.
  await enter(page, "Frame", "72");
  await head.getByRole("button", { name: "Add span", exact: true }).click();
  await expect(span).toHaveText([/^00:00:01:00 – /, /^-00:00:01:00 – /]);
  await expect(span.nth(1).getByRole("button")).toHaveAttribute("aria-pressed", "true");
});

test("what is chosen counts for the button beside it, also while a number is on its way", async ({
  page,
}) => {
  await open(page);
  await inScene(page, "Camera A").click();
  const head = level(page, "head");
  await field(page, "Later by").fill("2s");
  // Nobody is as fast as that, but a slow machine is as slow as that.
  await field(page, "Later by").evaluate((typed) => {
    typed.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    const level = document.querySelector("[data-level=head]");
    const which = level?.querySelector<HTMLSelectElement>('select[data-do="camera.addSpan"]');
    const box = [...(which?.options ?? [])].find(({ text }) => text === "Box");
    if (!which || !box) throw new Error("there is no such choice");
    which.value = box.value;
    which.dispatchEvent(new Event("change", { bubbles: true }));
    level?.querySelector<HTMLButtonElement>('button[data-do="camera.addSpan"]')?.click();
  });
  await expect(head.locator("li")).toHaveText([/ look at Box /]);
  await expect(field(page, "Later by")).toHaveValue("00:00:02:00");
});

test("a camera that stays while the film plays does so where it is seen", async ({ page }) => {
  await open(page);
  // Slow enough for the slowest computer to be on its way.
  const longer = { of: SHOT, path: ["length"], to: 20 * SECOND };
  expect(await call(page, "value.set", longer)).not.toContain("refused");
  await goes(page, 20);
  await inScene(page, "Camera A").click();
  const dolly = level(page, "base");
  const frame = async () => Number(await field(page, "Frame").inputValue());
  const play = page.locator('[data-do="play.toggle"]');
  await enter(page, "Frame", "24");
  await play.click();
  await expect.poll(frame, { intervals: [50] }).toBeGreaterThan(48);
  const before = await frame();
  await dolly
    .getByRole("combobox", { name: "Where it goes", exact: true })
    .selectOption({ label: "Stays in one place" });
  const after = await frame();
  await play.click();
  await expect(play).toHaveText("Play");
  await expect(dolly.locator("li")).toHaveText(["always · stay · 00:00:00:00 blend 100%"]);
  const x = Number(await field(page, "Dolly x m").inputValue());
  // Four meters in 480 frames, and it leaves and comes slowly.
  const at = (n: number) => 4 * (3 * (n / 480) ** 2 - 2 * (n / 480) ** 3);
  expect(x).toBeGreaterThan(at(before) - 1e-5);
  expect(x).toBeLessThan(at(after + 1) + 1e-5);
});
