import { expect, type Page, test } from "@playwright/test";
import { timecode } from "../../../packages/editor/src/bridge/time.ts";
import { howMany, listen } from "./help/film.ts";
import { call } from "./help/kept.ts";

// The picture has room for exactly 960 × 540 then.
test.use({ viewport: { width: 1601, height: 1400 } });
listen();
// It looks at one picture after another, which takes long on a busy computer.
test.setTimeout(90_000);

const BOX = "pl_01kdvdna0ae00800000000000a";
const SECOND = 705_600_000;
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const box = (page: Page) =>
  page
    .getByRole("tree", { name: "In this scene" })
    .locator("[aria-selected]")
    .filter({ hasText: "Box" });
const holds = (page: Page) => page.getByRole("list", { name: "Holds still" }).getByRole("listitem");

const goesOn = (page: Page) => page.getByRole("combobox", { name: "Size goes on" });
const every = (page: Page) => page.getByRole("combobox", { name: "Moves every" });
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");

async function type(page: Page, name: string, text: string) {
  await field(page, name).fill(text);
  await page.keyboard.press("Enter");
}

async function chooseBox(page: Page) {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_01kdvdna"]')).toBeVisible();
  await press(page, "Box (prop)");
}

/** Goes to a frame. The numbers of its own time say when all of that is there. */
async function go(page: Page, frame: number, own: number) {
  await type(page, "Frame", `${frame}`);
  await expect(page.getByText(`own time ${timecode(own, [24, 1])}`)).toBeVisible();
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
}

/** Where it is then. */
async function at(page: Page, frame: number, own: number) {
  await go(page, frame, own);
  let last = "";
  // The place comes with the picture.
  await expect
    .poll(async () => {
      const is = (await page.locator("[data-now]").first().innerText()).split(" m ")[0] ?? "";
      const same = is === last;
      last = is;
      return same;
    })
    .toBe(true);
  return last;
}

/** Puts the hand on a point of the picture and goes some way. */
async function pull(page: Page, from: [number, number], by: [number, number]) {
  const is = await page.locator("[data-panel=view] canvas").boundingBox();
  const [x, y] = [
    (is?.x ?? 0) + (is?.width ?? 0) * from[0],
    (is?.y ?? 0) + (is?.height ?? 0) * from[1],
  ];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + by[0], y + by[1], { steps: 4 });
  await page.mouse.up();
}

/** Something is pressed until it is the box. */
async function find(page: Page): Promise<[number, number]> {
  // The lower half first: around its top is the ring that turns it.
  for (const y of [0.65, 0.6, 0.55, 0.5]) {
    for (let x = 0.04; x < 1; x += 0.04) {
      await pull(page, [x, y], [0, 0]);
      await page.waitForTimeout(40);
      if ((await box(page).getAttribute("aria-selected")) === "true") return [x + 0.02, y];
    }
  }
  throw new Error("The box is nowhere in the picture");
}

test("something holds still, comes later and moves every other frame", async ({ page }, info) => {
  await chooseBox(page);
  const [there, next] = [await at(page, 24, 24), await at(page, 25, 25)];
  expect(there).not.toBe(next);

  await at(page, 24, 24);
  await expect(field(page, "Frames")).toHaveValue("4");
  await press(page, "Hold here");
  await expect(holds(page)).toHaveCount(1);
  for (const frame of [24, 26, 28]) expect(await at(page, frame, 24)).toBe(there);
  expect(await at(page, 29, 25)).toBe(next);
  await expect(page.getByText("Lengths and speeds are in its own time")).toBeVisible();

  // The hand puts it where it is seen now.
  await at(page, 28, 24);
  const hand = await find(page);
  const steps = await howMany(history(page));
  await pull(page, hand, [120, 0]);
  await expect(history(page)).toHaveCount(steps + 1);
  const put = await at(page, 28, 24);
  expect(put).not.toBe(there);
  await pull(page, [0.5, 0.05], [0, 0]);
  await expect(box(page)).toHaveAttribute("aria-selected", "false");
  await pull(page, [hand[0] + 120 / 960, hand[1]], [0, 0]);
  await expect(box(page)).toHaveAttribute("aria-selected", "true");
  await page.screenshot({ path: info.outputPath("put.png") });

  await type(page, "Later by", "0.5");
  await expect(holds(page).getByRole("button").first()).toHaveText("00:00:01:12");
  expect(await at(page, 40, 24)).toBe(put);
  const odd = await at(page, 43, 27);
  const even = await at(page, 42, 26);
  expect(odd).not.toBe(even);
  await every(page).selectOption("2 frames");
  expect(await at(page, 43, 26)).toBe(even);
  await page.screenshot({ path: info.outputPath("clock.png") });

  await holds(page).getByRole("button", { name: "Remove" }).click();
  await expect(holds(page)).toHaveCount(0);
  await page.keyboard.press("Control+z");
  await expect(holds(page)).toHaveCount(1);
  await expect(page.locator("[data-saved]")).toHaveText(/^Saved/);
  await page.reload();
  await expect(page.locator('[data-now-shot^="sh_01kdvdna"]')).toBeVisible();
  await press(page, "Box (prop)");
  await expect(holds(page)).toHaveCount(1);
  await expect(field(page, "Later by")).toHaveValue("00:00:00:12");
  expect(await at(page, 43, 26)).toBe(even);
});

test("how much later is typed with its own sign, and read as frames", async ({ page }) => {
  await chooseBox(page);
  const clock = page.getByRole("group", { name: "Its own time" });
  const later = field(page, "Later by");
  const steps = await howMany(history(page));
  const said = async () => JSON.parse(await call(page, "clock.of", { placement: BOX, t: 0 }));
  const shifts = async () => (await said()).shift / SECOND;
  let count = steps;
  for (const [text, shown, is] of [
    ["-0.5s", "-00:00:00:12", -0.5],
    ["-0.25s", "-00:00:00:06", -0.25],
    ["0.25s", "00:00:00:06", 0.25],
    ["-1:00", "-00:00:01:00", -1],
    ["6", "00:00:00:06", 0.25],
    ["+0.5s", "00:00:00:18", 0.75],
    // This is no frame, and stays exactly what it was.
    ["0.26s", "00:00:00:06", 0.26],
  ] as const) {
    await type(page, "Later by", text);
    await expect(later).toHaveValue(shown);
    await expect(clock.getByRole("img", { name: /^between/ })).toHaveCount(is === 0.26 ? 1 : 0);
    await expect.poll(shifts).toBeCloseTo(is, 9);
    await expect(history(page)).toHaveCount(++count);
  }
  const between = clock.getByRole("img", { name: "between two frames: 0.26 s", exact: true });
  await expect(between).toBeVisible();
  await expect(later).toHaveAttribute("title", /^0\.26 s\. /);
  await later.press("Enter");
  await later.fill("later");
  await later.press("Enter");
  await expect(page.getByRole("alert")).toContainText('"later" is no time');
  await expect(later).toHaveValue("00:00:00:06");
  expect(await shifts()).toBeCloseTo(0.26, 9);
  await expect(history(page)).toHaveCount(count);

  // Every four pixels are a frame, and it stays as far from the nearest one as it was.
  const name = page.getByText("Later by", { exact: true }).first();
  await name.scrollIntoViewIfNeeded();
  const at = await name.boundingBox();
  const [x, y] = [(at?.x ?? 0) + 5, (at?.y ?? 0) + (at?.height ?? 0) / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 52, y, { steps: 52 });
  await expect(later).toHaveValue("00:00:00:18");
  await page.mouse.up();
  await expect(history(page)).toHaveCount(count + 1);
  await expect.poll(shifts).toBeCloseTo(0.76, 9);
  await page.keyboard.press("Control+z");
  await expect.poll(shifts).toBeCloseTo(0.26, 9);
});

test("time runs back until something comes", async ({ page }, info) => {
  await chooseBox(page);
  const [first, last] = [await at(page, 0, 0), await at(page, 48, 48)];
  const middle = await at(page, 30, 30);
  const why = page.getByText('It runs back until "Later by"');
  await expect(why).toHaveCount(0);
  // With that alone it is at its beginning all the time, and so it says why.
  await type(page, "Speed of time", "-1");
  await expect(why).toBeVisible();
  expect(await at(page, 30, -30)).toBe(first);
  await type(page, "Later by", "2s");
  expect(await at(page, 0, 48)).toBe(last);
  expect(await at(page, 18, 30)).toBe(middle);
  expect(await at(page, 48, 0)).toBe(first);
  await page.screenshot({ path: info.outputPath("back.png") });
  await type(page, "Speed of time", "1");
  await expect(why).toHaveCount(0);
});

test("only the key that is meant changes, also when it never comes on screen", async ({ page }) => {
  await chooseBox(page);
  let steps = await howMany(history(page));
  /** One step more in the history. */
  const does = async (what: Promise<unknown>) => {
    await what;
    await expect(history(page)).toHaveCount(++steps);
  };
  const FRAMES = [0, 3, 19, 20];
  await go(page, 0, 0);
  await does(field(page, "Size over time").click());
  for (const frame of FRAMES.slice(1)) {
    await go(page, frame, frame);
    await does(press(page, "Size: key here"));
  }
  /** How it goes on from each of these, when it moves in every frame. It may still be older. */
  const shapes = async () => {
    const all = [];
    for (const frame of FRAMES) {
      await go(page, frame, frame);
      all.push(await goesOn(page).evaluateAll(([one]) => (one as HTMLSelectElement)?.value ?? ""));
    }
    return all;
  };
  const are = (is: string[]) => expect.poll(shapes, { timeout: 20_000 }).toEqual(is);

  // It stands in frame 8 then. The one before that is in frame 3, which nobody sees.
  await does(every(page).selectOption("4 frames"));
  await go(page, 10, 8);
  await does(goesOn(page).selectOption("Straight"));
  // Whoever is as fast as this is not in frame 10 any more, whatever is still written there.
  const frame = await field(page, "Frame").elementHandle();
  await does(
    goesOn(page).evaluate((shape, frame) => {
      const change = (field: Element | null, to: string, name: string) => {
        const is = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), "value");
        is?.set?.call(field, to);
        field?.dispatchEvent(new Event(name, { bubbles: true }));
      };
      change(frame, "3", "input");
      frame?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
      change(shape, "step", "change");
    }, frame),
  );
  await does(every(page).selectOption("frame"));
  await are(["step", "line", "auto", "auto"]);

  // Both of its handles are those between frame 3 and 19.
  await does(every(page).selectOption("4 frames"));
  await go(page, 10, 8);
  await does(goesOn(page).selectOption("By hand"));
  await does(type(page, "Size out after", "0.125"));
  await does(type(page, "Size in after", "-0.25"));
  await does(every(page).selectOption("frame"));
  await go(page, 3, 3);
  await expect(field(page, "Size out after")).toHaveValue("00:00:00:03");
  await expect(field(page, "Size in after")).toHaveValue("-00:00:00:06");
  await are(["step", "free", "auto", "auto"]);

  // Of two that are as near as that it is the nearer one.
  await does(type(page, "Speed of time", "2"));
  await go(page, 10, 20);
  await does(goesOn(page).selectOption("Straight"));
  // Its time stands still at 0, and in frame 19 too it is the first one that is seen.
  await does(type(page, "Speed of time", "0"));
  await go(page, 19, 0);
  await does(goesOn(page).selectOption("Auto"));
  await does(type(page, "Speed of time", "1"));
  await are(["auto", "free", "auto", "line"]);

  await does(every(page).selectOption("4 frames"));
  await go(page, 3, 0);
  await does(press(page, "Size: take this key away"));
  await does(every(page).selectOption("frame"));
  await are(["", "free", "auto", "line"]);
});

test("what was typed stays until it is there, and what was there before can be typed again", async ({
  page,
}) => {
  await chooseBox(page);
  const later = field(page, "Later by");
  const steps = await howMany(history(page));
  const [was, is] = ["00:00:00:00", "00:00:00:12"];
  // In the page itself: from here, every look at it would take longer than what is looked for.
  const seen = await later.evaluate(
    async (field: HTMLInputElement, [was, is]) => {
      const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
      const type = (text = "") => {
        field.focus();
        set?.call(field, text);
        field.dispatchEvent(new Event("input", { bubbles: true }));
        field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
      };
      const looks = async (long: number) => {
        const seen = [field.value];
        for (const end = performance.now() + long; performance.now() < end; ) {
          await new Promise((go) => setTimeout(go));
          if (field.value !== seen.at(-1)) seen.push(field.value);
        }
        return seen;
      };
      const all: string[][] = [];
      for (const wait of [30, 60, 90, 300]) {
        type(is);
        all.push(await looks(wait));
        type(was);
        all.push(await looks(600));
      }
      return all;
    },
    [was, is],
  );
  expect(seen).toEqual([[is], [was], [is], [was], [is], [was], [is], [was]]);
  await expect(history(page)).toHaveCount(steps + 8);
});
