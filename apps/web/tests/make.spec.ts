import { execFileSync } from "node:child_process";
import { cpSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, type Page, type TestInfo, test } from "@playwright/test";
import { howMany, listen } from "./help/film.ts";
import { plainly } from "./help/looks.ts";

// The picture has room for exactly 960 × 540 then.
test.beforeEach(({ context }) => plainly(context));
test.use({ viewport: { width: 1601, height: 1200 } });

listen();
test.beforeEach(async ({ page }) => {
  // The same ids every time, and no two alike. Everything the engine is asked for is kept.
  await page.addInitScript(() => {
    Date.now = () => 1_767_225_600_000;
    let count = 0;
    crypto.getRandomValues = (all) => {
      count++;
      return (all as unknown as Uint8Array).fill(count) as unknown as typeof all;
    };
    const asked: string[] = [];
    Object.assign(window, { asked });
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (ask, ...more) {
      if (ask.do === "run") asked.push(ask.command);
      return Reflect.apply(post, this, [ask, ...more]);
    };
  });
});

async function start(page: Page, project?: string) {
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  if (project) await choose.setInputFiles(project);
}

const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const canvas = (page: Page) => page.locator("[data-panel=view] canvas");
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
/** Every row of every list of what is in the scene: an old list that is still there counts too. */
const standing = (page: Page) =>
  page.getByRole("tree", { name: "In this scene" }).locator("[aria-selected]");
const asked = (page: Page) =>
  page.evaluate(() => (window as unknown as { asked: string[] }).asked.map((x) => JSON.parse(x)));

async function enter(page: Page, name: string, text: string) {
  await field(page, name).fill(text);
  await field(page, name).press("Enter");
}

async function make(page: Page, kind: string, name = "") {
  await press(page, "+ Make");
  await press(page, kind);
  await enter(page, "Name of the new one", name);
  await expect(field(page, "Name of the new one")).toHaveCount(0);
}

const put = (page: Page, name: string) =>
  page.getByRole("listitem").filter({ hasText: name }).getByText("Put in the scene").click();

async function download(page: Page, info: TestInfo, as = "it.zip") {
  const coming = page.waitForEvent("download");
  await page.locator("[data-do='project.download']").first().click();
  const file = await coming;
  expect(file.suggestedFilename()).toBe("Untitled.zip");
  await file.saveAs(info.outputPath(as));
  return readFileSync(info.outputPath(as));
}

/** The big picture, without what lies over it: the small one, and what moves the chosen thing. */
const shot = (page: Page) =>
  canvas(page).screenshot({
    style: "[data-panel=small], [data-arrow], [data-spin] { visibility: hidden }",
  });

/** Waits for a picture that is this one, or any other. */
async function shows(page: Page, picture: Buffer, wanted = true) {
  let is = picture;
  await expect(async () => {
    is = await shot(page);
    expect(is.equals(picture)).toBe(wanted);
  }).toPass({ timeout: 10_000 });
  return is;
}

test("a scene made by hand is the project and the picture the commands make", async ({
  page,
}, info) => {
  // The engine is so slow that a second press always comes before its answer.
  await page.addInitScript(() => {
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (...ask) {
      setTimeout(() => Reflect.apply(post, this, ask), 50);
    };
  });
  await start(page);
  const empty = await download(page, info);
  await make(page, "Box");
  await enter(page, "Name", "문");
  await page.getByRole("button", { name: "Put in the scene" }).dblclick();
  await enter(page, "x", "3");
  await make(page, "Sun");
  await put(page, "Sun 1");
  await press(page, "Shoot");
  await page.getByRole("button", { name: "Place a camera here" }).dblclick();
  await expect(page.getByRole("combobox", { name: "Camera" })).toHaveValue(/^pl_/);
  await expect(standing(page)).toHaveText(["Camera A (camera)", "Sun 1", "문"]);
  await expect(async () => {
    const picture = await shot(page);
    expect(picture).toMatchSnapshot("by-hand.png", { threshold: 0.004, maxDiffPixels: 100 });
  }).toPass({ timeout: 10_000 });
  await page.screenshot({ path: info.outputPath("by-hand-page.png") });

  const made = await download(page, info, "made.zip");
  const folder = info.outputPath("by-hand");
  execFileSync("unzip", ["-q", info.outputPath("made.zip"), "-d", folder]);
  const all = (folder: string) =>
    readdirSync(folder, { recursive: true, withFileTypes: true })
      .filter((file) => file.isFile())
      .map(({ parentPath, name }) => join(parentPath, name))
      .map((path) => [path.slice(folder.length), readFileSync(path, "utf8")])
      .sort();
  const text = (await asked(page))
    .map(({ name, args }) => `${name} ${JSON.stringify(args)}\n`)
    .join("");
  const [, commands] = readFileSync("tests/commands/by-hand.txt", "utf8").split('"Untitled"}\n');
  expect(text).toBe(commands);
  expect(all(folder)).toEqual(all("tests/projects/by-hand"));

  for (const [way, there] of [
    ["Undo", empty],
    ["Redo", made],
  ] as const) {
    for (let n = 0; n < 7; n++) await press(page, way);
    await expect(page.getByRole("button", { name: way, exact: true })).toBeDisabled();
    await expect(standing(page)).toHaveCount(way === "Undo" ? 0 : 3);
    expect((await download(page, info)).equals(there)).toBe(true);
  }
});

test("a name that is still being put together makes nothing", async ({ page }) => {
  await start(page);
  await press(page, "+ Make");
  await press(page, "Box");
  const name = field(page, "Name of the new one");
  const keyboard = await page.context().newCDPSession(page);
  await keyboard.send("Input.imeSetComposition", {
    text: "무",
    selectionStart: 1,
    selectionEnd: 1,
  });
  const early = (how: object) =>
    name.evaluate((input, how) => {
      input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, ...how }));
    }, how);
  await early({ isComposing: true, keyCode: 229 });
  await early({ keyCode: 229 });
  await expect(name).toHaveValue("무");
  expect(await asked(page)).toEqual([]);
  await keyboard.send("Input.insertText", { text: "문" });
  await name.press("Enter");
  await expect(field(page, "Name")).toHaveValue("문");
  expect(await asked(page)).toHaveLength(1);
});

test("a value changes one thing", async ({ page }) => {
  await start(page);
  await make(page, "Box");
  await put(page, "Box 1");
  await expect(field(page, "x")).toHaveValue("0");
  // What was just done can be listed a little later.
  await expect(history(page)).toHaveCount(3);
  let picture = await shot(page);
  for (const [name, text] of [
    ["turn y", "30"],
    ["size", "2"],
    ["width", "3"],
  ] as const) {
    const steps = await howMany(history(page));
    await enter(page, name, text);
    picture = await shows(page, picture, false);
    await expect(field(page, name)).toHaveValue(text);
    await expect(history(page)).toHaveCount(steps + 1);
  }
  // Choosing a color is one step, however often it changes on the way.
  const steps = await howMany(history(page));
  await field(page, "color").fill("#ff0000");
  picture = await shows(page, picture, false);
  await expect(history(page)).toHaveCount(steps + 1);
  await press(page, "Undo");
  picture = await shows(page, picture, false);
  await expect(field(page, "color")).toHaveValue("#bcbcbc");
});

// Nobody looks at the picture here, and a small one is drawn sooner after every step.
test.describe(() => {
  test.use({ viewport: { width: 1280, height: 700 } });

  for (const [what, wrong] of Object.entries({
    place: {
      x: ["", "far", "1e999", "Infinity", "NaN", "1,5"],
      "turn y": ["", "far", "1e999", "--1"],
    },
    size: {
      size: ["0", "", "far", "1e999", "1,5"],
      width: ["0", "-1", "", "far", "1e999"],
    },
  })) {
    test(`a wrong ${what} changes nothing`, async ({ page }, info) => {
      await start(page);
      await make(page, "Box");
      await put(page, "Box 1");
      for (const [name, text] of [
        ["turn y", "30"],
        ["size", "2"],
        ["width", "3"],
      ] as const) {
        await enter(page, name, text);
        await expect(field(page, name)).toHaveValue(text);
      }
      // One that is taken back stays as well.
      await expect(history(page)).toHaveCount(6);
      await press(page, "Undo");
      await expect(field(page, "width")).toHaveValue("1");
      const before = await download(page, info);
      const alert = page.getByRole("alert");
      for (const [name, texts] of Object.entries(wrong)) {
        const was = await field(page, name).inputValue();
        for (const text of texts) {
          await enter(page, name, text);
          await expect(alert).toBeVisible();
          await expect(field(page, name)).toHaveValue(was);
          expect((await download(page, info)).equals(before)).toBe(true);
          await expect(history(page)).toHaveCount(6);
          // What is done after it takes the reason away, so that the next one has to say it again.
          await press(page, "Undo");
          await press(page, "Redo");
          await expect(history(page).nth(4)).toHaveAttribute("aria-current", "step");
          await expect(alert).toHaveCount(0);
        }
      }
    });
  }
});

test("what is typed belongs to its field alone", async ({ page }) => {
  await start(page);
  await make(page, "Box", "One");
  await make(page, "Box", "Two");
  const entities = page.getByRole("list", { name: "Entities" }).locator("[aria-pressed]");
  await entities.nth(0).click();
  await field(page, "width").fill("5");
  await entities.nth(1).click();
  await expect(field(page, "Name")).toHaveValue("Two");
  await expect(field(page, "width")).toHaveValue("1");
  await enter(page, "height", "2");
  await expect
    .poll(async () => (await asked(page)).at(-1).args.body?.params?.size)
    .toEqual([1, 2, 1]);

  // Taking back is about the letters as long as there are some.
  await press(page, "+ Make");
  await press(page, "Ball");
  const name = field(page, "Name of the new one");
  await name.pressSequentially("Bxl");
  await name.press("Control+z");
  await expect(name).not.toHaveValue("Bxl");
  await expect(entities).toHaveText(["One (prop)", "Two (prop)"]);
  await expect(field(page, "height")).toHaveValue("2");
  // Leaving the width of the first one sent it, to that one.
  const all = await asked(page);
  expect(all).toHaveLength(4);
  expect(all[2].args).toMatchObject({
    entity: all[0].args.id,
    body: { params: { size: [5, 1, 1] } },
  });
});

test("in a new project the camera is always there, and a plane is seen on the floor", async ({
  page,
}, info) => {
  // A processor draws a picture for every step of the hand, and small ones sooner.
  await page.setViewportSize({ width: 1280, height: 700 });
  await start(page);
  await press(page, "New: 3D");
  await expect(page.getByRole("status")).toHaveText("Untitled 1");
  // Also with one color behind everything, which a project for pictures and texts has.
  const picture = await shot(page);
  await page
    .getByRole("combobox", { name: "Behind everything", exact: true })
    .selectOption("color");
  await field(page, "Color behind everything").fill("#102030");
  await shows(page, picture, false);
  const camera = page.getByRole("treeitem", { name: "Camera A (camera)" });
  await expect(camera).toHaveCount(1);
  await expect(page.getByRole("button", { name: "Camera A (camera)" })).toHaveCount(1);
  await expect(page.locator("[data-now-shot]")).toHaveText("Shot 001-0010 · Camera A");
  await camera.click();
  await expect(field(page, "turn y")).toHaveValue("0");

  await make(page, "Plane");
  await put(page, "Plane 1");
  await field(page, "color").fill("#ff0000");
  /** How much of the picture is red, in points of one that is 960 × 540, when it is there too. */
  const red = async () => {
    const png = (await shot(page)).toString("base64");
    return page.evaluate(async (png) => {
      const blob = await (await fetch(`data:image/png;base64,${png}`)).blob();
      const image = await createImageBitmap(blob);
      const context = new OffscreenCanvas(image.width, image.height).getContext("2d");
      context?.drawImage(image, 0, 0);
      const { data } = context?.getImageData(0, 0, image.width, image.height) ?? { data: [] };
      let count = 0;
      for (let i = 0; i < data.length; i += 4)
        if ((data[i] ?? 0) > 100 + (data[i + 1] ?? 0)) count++;
      const there = Math.floor(image.height * 0.85) * image.width + image.width / 2;
      const [r = 0, g = 0] = data.slice(Math.floor(there) * 4);
      return r > 100 + g ? (count * 960 * 540) / image.width / image.height : 0;
    }, png);
  };
  const box = await canvas(page).boundingBox();
  // On the plane: whoever turns there goes around it, and the wheel goes to it.
  const { x: left, y: top, width: wide, height: high } = box ?? { x: 0, y: 0, width: 0, height: 0 };
  const [x, y] = [left + wide / 2, top + high * 0.85];
  // What is chosen would be moved, and a press alone chooses.
  await camera.click();
  for (const [right, down, wheel, wanted] of [
    [0, 0, 0, 2736],
    [60, 40, 0, 5482],
    [0, 0, 250, 3355],
    [0, 0, 250, 2064],
    [0, 0, 250, 1242],
    [0, 0, 250, 763],
    [0, 0, -1000, 5482],
    [130, 20, 0, 6936],
    [-90, 50, 0, 9758],
    [200, -30, 0, 8624],
    [0, 0, 1000, 1233],
    [0, 0, -1000, 8624],
    [-170, 60, 0, 11275],
  ] as const) {
    await page.mouse.move(x, y);
    if (right) await page.mouse.down({ button: "right" });
    await page.mouse.move(x + right, y + down, { steps: 3 });
    await page.mouse.up({ button: "right" });
    await page.mouse.wheel(0, wheel);
    await expect
      .poll(async () => Math.abs((await red()) / wanted - 1), { intervals: [50] })
      .toBeLessThan(0.05);
  }
  await page.screenshot({ path: info.outputPath("plane.png") });
  // Neither the way back nor another project leaves anything of the old list.
  const all = ["Camera A (camera)", "Sun", "Floor", "Plane 1"];
  await press(page, "Back");
  await expect(standing(page)).toHaveText(all);
  page.once("dialog", (lose) => lose.accept());
  await press(page, "New: 3D");
  await expect(standing(page)).toHaveText(all.slice(0, 3));
});

test("looking around changes nothing, and what is seen can become a camera", async ({ page }) => {
  await start(page, "tests/projects/two-shots");
  await press(page, "Shoot");
  // The picture comes a little later than the number of the frame.
  await expect(page.locator("[data-now-shot]")).toBeVisible();
  const first = await shot(page);
  await enter(page, "Frame", "48");
  const film = await shows(page, first, false);
  const box = await canvas(page).boundingBox();
  const drag = async () => {
    await page.mouse.move((box?.x ?? 0) + 400, (box?.y ?? 0) + 200);
    await page.mouse.down({ button: "right" });
    // In one step, so that there is no other picture on the way.
    await page.mouse.move((box?.x ?? 0) + 500, (box?.y ?? 0) + 220);
    await page.mouse.up({ button: "right" });
  };
  await drag();
  const turned = await shows(page, film, false);
  await expect(page.getByText("Free view")).toBeVisible();
  await page.mouse.wheel(0, -500);
  await shows(page, turned, false);
  await press(page, "Back");
  await shows(page, film);
  expect(await asked(page)).toEqual([]);
  await expect(history(page)).toHaveCount(1);

  await drag();
  const free = await shows(page, film, false);
  const shots = page.locator("[data-shot]");
  await expect(shots).toHaveCount(2);
  const old = await shots.allTextContents();
  await press(page, "Place a camera here");
  // The film is seen by it, and still taken with the old one.
  await expect(page.locator("[data-seeing]")).toContainText("Preview of Camera C");
  await expect(page.getByText("Free view")).toHaveCount(0);
  await shows(page, free);
  const cameras = page.getByRole("list", { name: "Cameras" }).getByRole("button");
  await expect(cameras).toHaveText(["1 Camera A", "2 Camera B", "3 Camera C"]);
  expect(await shots.allTextContents()).toEqual(old);
  await expect(history(page)).toHaveCount(2);
});

test("cameras of one name can be told apart", async ({ page }) => {
  await start(page);
  await make(page, "Camera");
  await put(page, "Camera A");
  await put(page, "Camera A");
  await enter(page, "x", "1");
  await press(page, "Shoot");
  const choice = page.getByRole("combobox", { name: "Camera" });
  const names = ["1 Camera A (1)", "2 Camera A (2)"];
  await expect(choice.getByRole("option")).toHaveText(names);
  const cameras = page.getByRole("list", { name: "Cameras" }).getByRole("button");
  await expect(cameras).toHaveText(names);
  await cameras.nth(1).click();
  await expect(choice.getByRole("option", { selected: true })).toHaveText("2 Camera A (2)");
  await expect(cameras.nth(1)).toHaveAttribute("aria-pressed", "true");
});

test("what cannot be drawn is named with the reason", async ({ page }, info) => {
  const folder = info.outputPath("thin");
  cpSync("tests/projects/two-shots", folder, { recursive: true });
  const box = join(folder, "entities/en_01kdvdna05e008000000000005.json");
  writeFileSync(box, readFileSync(box, "utf8").replace("[2,1.4,4.2]", "[2,0,0]"));
  await start(page, folder);
  await expect(page.getByText("Not as it should be yet")).toContainText(
    "Box: it has no size in two directions",
  );
  // One color instead of the day is a step, and which one is another.
  const picture = await shot(page);
  await page
    .getByRole("combobox", { name: "Behind everything", exact: true })
    .selectOption("color");
  await field(page, "Color behind everything").fill("#102030");
  await shows(page, picture, false);
  await expect(field(page, "Color behind everything")).toHaveValue("#102030");
  await expect(history(page)).toHaveCount(3);
});
