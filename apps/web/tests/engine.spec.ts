import { cpSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { cardBack } from "./help/again.ts";
import { call } from "./help/kept.ts";
import { looksLike, plainly } from "./help/looks.ts";
import { still } from "./help/still.ts";

// Here the canvas is exactly as big as the pictures it is checked against: 960 x 540.
test.beforeEach(({ context }) => plainly(context));
test.use({ viewport: { width: 1601, height: 1200 } });

const BOX = "en_01kdvdna05e008000000000005";
/** What the entities are called. Beside each name is a button that puts it into the scene. */
const ENTITIES = '[aria-label="Entities"] [aria-pressed]';

test("a project goes in and the right picture comes out", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));

  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  await expect(page.getByRole("status")).toHaveText("Untitled");

  const canvas = page.locator("[data-panel=view] canvas");
  const first = await still(canvas);
  await page.getByRole("slider", { name: "Time" }).fill("5");
  await expect(async () => {
    expect((await canvas.screenshot()).equals(first)).toBe(false);
  }).toPass({ timeout: 10_000 });

  // The same picture that the desktop engine is checked against. The threshold lets every
  // colour be one step off. Cards cut edges differently, so a few points may be another colour.
  await page.getByRole("slider", { name: "Time" }).fill("3");
  await expect(async () => {
    const picture = await canvas.screenshot();
    looksLike(picture, "sample.png");
  }).toPass({ timeout: 10_000 });

  expect(errors).toEqual([]);
});

test("when the graphics card stops, it goes on by itself, also so soon after", async ({
  page,
  browser,
}) => {
  await page.goto("/");
  const main = page.locator("main");
  await expect(main).toHaveAttribute("data-state", "ready");
  const chromium = await browser.newBrowserCDPSession();
  await cardBack(page, () => chromium.send("Browser.crashGpuProcess"));
  await cardBack(page, () => chromium.send("Browser.crashGpuProcess"));
});

test("a project folder opens, and a damaged one says where", async ({ page }, info) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  const entries = (list: string) => page.getByRole("list", { name: list }).getByRole("listitem");
  const twoShots = async () => {
    await expect(page.getByRole("status")).toHaveText("Two shots");
    await expect(page.locator(ENTITIES)).toHaveText([
      "Floor (background)",
      "Box (prop)",
      "Ball (prop)",
      "Camera A (camera)",
      "Camera B (camera)",
    ]);
    await expect(entries("Scenes")).toHaveText(["001 Scene 1"]);
    await expect(page.locator("[data-shot]")).toHaveText([/001-0010.*2\.5 s/, /001-0020.*1\.5 s/]);
  };

  await expect(choose).toBeEnabled();
  await choose.setInputFiles("tests/projects/two-shots");
  await twoShots();
  await expect(page.getByRole("alert")).toHaveCount(0);

  const damaged = info.outputPath("damaged");
  cpSync("tests/projects/two-shots", damaged, { recursive: true });
  const first = join(damaged, "project.json");
  const good = readFileSync(first, "utf8");
  writeFileSync(first, good.slice(0, 20));
  await choose.setInputFiles(damaged);
  await expect(page.getByRole("alert")).toContainText(/^project\.json, line \d+: /);
  await expect(page.getByRole("button", { name: "Restart" })).toHaveCount(0);
  await twoShots();
  writeFileSync(first, good);
  const names = readdirSync(damaged, { recursive: true }).map(String);
  const file = join(damaged, names.find((name) => name.endsWith("placements.jsonl")) ?? "");
  const lines = readFileSync(file, "utf8").split("\n");
  lines[2] = lines[2]?.slice(0, 40) ?? "";
  writeFileSync(file, lines.join("\n"));
  await choose.setInputFiles(damaged);
  // One line that cannot be read keeps nobody from opening all the others. That one moves, too.
  await page.getByRole("heading", { name: "Problems (2)" }).waitFor();
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  expect(errors).toEqual([]);

  await choose.setInputFiles("tests/projects/two-shots");
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("names and places can be changed, taken back and done again", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  await page.goto("/");
  const undo = page.getByRole("button", { name: "Undo", exact: true });
  const redo = page.getByRole("button", { name: "Redo" });
  const box = page.locator(ENTITIES).nth(1);
  const [name, x] = [page.getByLabel("Name"), page.getByLabel("x", { exact: true })];
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(box).toHaveText("Box (prop)");
  await expect(undo).toBeDisabled();
  await expect(redo).toBeDisabled();

  await box.click();
  await expect(name).toHaveValue("Box");
  await expect(x).toHaveValue("-10");
  await expect(page.getByText("moves the whole path")).toBeVisible();
  await name.fill("상자 1");
  await name.press("Enter");
  await expect(box).toHaveText("상자 1 (prop)");
  await x.fill("-7.25");
  await x.press("Enter");
  await expect(undo).toBeEnabled();
  await expect(x).toHaveValue("-7.25");

  await undo.click();
  await expect(x).toHaveValue("-10");
  await expect(box).toHaveText("상자 1 (prop)");
  await undo.click();
  await expect(box).toHaveText("Box (prop)");
  await expect(name).toHaveValue("Box");
  await expect(undo).toBeDisabled();
  await redo.click();
  await expect(box).toHaveText("상자 1 (prop)");
  await expect(redo).toBeEnabled();

  // What cannot be a place is refused by the engine. The number stays as it was.
  for (const [wrong, why] of [
    ["1e999", /^that number is too large/],
    ["", /^something is missing/],
    ["far", /^"far" cannot be read here/],
  ] as const) {
    await x.fill(wrong);
    await x.press("Enter");
    await expect(page.getByRole("alert")).toHaveText(why);
    await expect(x).toHaveValue("-10");
    await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  }
  await expect(redo).toBeEnabled();
  await redo.click();
  await expect(x).toHaveValue("-7.25");
  await expect(page.getByRole("alert")).toHaveCount(0);

  // Three numbers are one place, and each of them is a step of its own when it is left.
  const [y, z] = [page.getByLabel("y", { exact: true }), page.getByLabel("z", { exact: true })];
  const place = async (...is: [string, string, string]) => {
    await expect(x).toHaveValue(is[0]);
    await expect(y).toHaveValue(is[1]);
    await expect(z).toHaveValue(is[2]);
  };
  await x.fill("5");
  await x.press("Tab");
  await page.keyboard.type("6");
  await page.keyboard.press("Tab");
  await page.keyboard.type("7");
  await place("5", "6", "7");
  await page.keyboard.press("Enter");
  await expect(redo).toBeDisabled();
  await place("5", "6", "7");
  // What was typed right before is the step that is taken back first.
  await y.fill("9");
  await undo.click();
  await place("5", "6", "7");
  for (let step = 0; step < 3; step++) await undo.click();
  await place("-7.25", "0.7", "0");

  // Another project has nothing to take back. What was done here stays in the browser.
  page.once("dialog", (dialog) => dialog.accept());
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(box).toHaveText("Box (prop)");
  await expect(undo).toBeDisabled();
  expect(errors).toEqual([]);
});

test("the scene moves with the time, and the numbers say the same", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  const canvas = page.locator("[data-panel=view] canvas");
  const sample = await still(canvas);
  const choice = (name: string) => page.getByRole("combobox", { name });
  const [scene, camera] = [choice("Show"), choice("Camera")];
  await expect(scene).toHaveCount(0);
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(scene.getByRole("option")).toHaveText(["Film", "001 Scene 1"]);
  await scene.selectOption("001 Scene 1");
  await expect(camera.getByRole("option")).toHaveText(["1 Camera A", "2 Camera B"]);

  const slider = page.getByRole("slider", { name: "Time" });
  const clock = page.getByLabel("Timecode");
  const go = async (text: string) => {
    await clock.fill(text);
    await clock.press("Enter");
  };
  const now = page.locator("[data-now=pl_01kdvdna0ae00800000000000a]");
  const other = async (than: Buffer) => {
    let is = than;
    await expect(async () => {
      is = await canvas.screenshot();
      expect(is.equals(than)).toBe(false);
    }).toPass({ timeout: 10_000 });
    return is;
  };
  // What is chosen has a line around it, on screen alone.
  const same = async (as: string) => {
    await call(page, "view.choose", { id: "" });
    await expect(async () => {
      const picture = await canvas.screenshot();
      expect(picture).toMatchSnapshot(as, { threshold: 0.004, maxDiffPixels: 100 });
    }).toPass({ timeout: 10_000 });
    await call(page, "view.choose", { id: BOX });
    await expect(now).toBeVisible();
  };

  await page.getByRole("button", { name: "Box (prop)" }).click();
  // Its path lies over the picture, and in no picture that is compared.
  await expect(page.locator("[data-panel=view] [data-path]")).toHaveCount(1);
  await page.addStyleTag({ content: "[data-panel=view] svg { visibility: hidden }" });
  await expect(now).toHaveText(
    /^now: -10\.00, 0\.70, 0\.00 m · facing 0\.98, 0\.00, .* 0\.00 m\/s$/,
  );
  const start = await other(sample);
  await slider.fill("2");
  await expect(now).toHaveText("now: 0.00, 0.70, 2.00 m · facing 1.00, 0.00, -0.09 · 5.26 m/s");
  await expect(clock).toHaveValue("00:00:02:00");
  await same("two-shots.png");
  const middle = await other(start);
  await camera.selectOption("2 Camera B");
  await other(middle);
  await camera.selectOption("1 Camera A");
  await same("two-shots.png");
  await slider.fill("4");
  await expect(now).toContainText("now: 10.00, 0.70, -2.00 m");
  await other(middle);

  // Before the scene begins, and after the end of the slider.
  await go("-00:00:03:12");
  await expect(now).toContainText("now: -10.00, 0.70, 0.00 m");
  await go("1000s");
  await expect(now).toContainText("now: 10.00, 0.70, -2.00 m");
  await go("2s");
  await same("two-shots.png");

  // What is changed is seen at once, and so is what is taken back.
  const y = page.getByLabel("y", { exact: true });
  await y.fill("3.2");
  await y.press("Enter");
  await expect(now).toContainText("now: 0.00, 3.20, 2.00 m");
  await other(middle);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(now).toContainText("now: 0.00, 0.70, 2.00 m");
  await same("two-shots.png");
  await expect(page.getByText("Not as it should be yet")).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("how much is kept to take things back is beside what was done", async ({ page }, info) => {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  const size = page.getByText(/^Undo: /);
  await expect(size).toHaveText("Undo: under 1 MB");
  await page.locator(ENTITIES).nth(1).click();
  await page.getByLabel("Name").fill("Crate");
  await page.getByLabel("Name").press("Enter");
  const lines = page.getByRole("list", { name: "History" }).getByRole("listitem");
  await expect(lines).toHaveCount(2);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(lines.first()).toHaveAttribute("aria-current", "step");
  await expect(size).toHaveText("Undo: under 1 MB");
  await size.scrollIntoViewIfNeeded();
  await page.screenshot({ path: info.outputPath("undo.png") });

  // Pieces that only a step has count too: these are said to be 3 and 2 MB.
  await page.locator('[data-do="all.show"]').click();
  const run = async (name: string, args: object) => {
    await page.getByLabel("Command", { exact: true }).selectOption(name);
    await page.getByLabel("Arguments").fill(JSON.stringify(args));
    await page.getByRole("button", { name: "Do", exact: true }).click();
  };
  const piece = (letter: string, bytes: number) => {
    return { hash: letter.repeat(64), bytes, full: 12 };
  };
  const data = "da_01kdvdna01e008000000000001";
  const [from, to] = [piece("a", 3e6), piece("b", 2e6)];
  await run("data.create", { id: data, name: "Points", item: 12, parts: [from] });
  await expect(lines.nth(1)).toContainText("data.create");
  await expect(size).toHaveText("Undo: under 1 MB");
  await run("data.swap", { data, swaps: [{ index: 0, from, to }] });
  await expect(size).toHaveText("Undo: 3 MB");
  // It has no file here, and whoever takes the project along is told.
  await page.locator('[data-do="project.download"]').first().click();
  const said = "Not everything is in the zip. Points: its file is missing (1 of its 1 pieces)";
  await expect(page.getByRole("alert")).toContainText(said);
  await page.screenshot({ path: info.outputPath("zip.png") });
  await run("data.delete", { data });
  await expect(size).toHaveText("Undo: 5 MB");
});

test("what was done is a list to go through, and one thing can be taken back alone", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  await page.goto("/");
  const lines = page.getByRole("list", { name: "History" }).getByRole("listitem");
  const entity = page.locator(ENTITIES);
  const [name, x] = [page.getByLabel("Name"), page.getByLabel("x", { exact: true })];
  const here = async (at: number, count: number) => {
    await expect(lines).toHaveCount(count);
    await expect(lines.nth(at)).toHaveAttribute("aria-current", "step");
  };
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(entity.nth(1)).toHaveText("Box (prop)");
  await here(0, 1);

  await entity.nth(1).click();
  await name.fill("Crate");
  await name.press("Enter");
  await here(1, 2);
  await expect(lines.nth(1)).toHaveText(/^entity\.rename · Crate · .*\d/);

  // Dragging the name of a number changes it at once, and is one step or none.
  const drag = async (by: number) => {
    const label = page.locator("[data-placement] [data-do='drag.begin']").first();
    await label.scrollIntoViewIfNeeded();
    const handle = await label.boundingBox();
    const [left, top] = [(handle?.x ?? 0) + 2, (handle?.y ?? 0) + 5];
    await page.mouse.move(left, top);
    await page.mouse.down();
    await page.mouse.move(left + by, top + 40, { steps: 20 });
  };
  const now = page.locator("[data-now=pl_01kdvdna0ae00800000000000a]");
  const canvas = page.locator("[data-panel=view] canvas");
  await expect(now).toContainText("now: -10.00,");
  const before = await still(canvas);
  await drag(304);
  await expect(x).toHaveValue("-7");
  await expect(now).toContainText("now: -7.00,");
  await expect(async () => {
    expect((await canvas.screenshot()).equals(before)).toBe(false);
  }).toPass({ timeout: 10_000 });
  await here(1, 2);
  await page.mouse.up();
  await here(2, 3);
  await drag(-204);
  await expect(x).toHaveValue("-9");
  await page.keyboard.press("Escape");
  await expect(x).toHaveValue("-7");
  await page.mouse.up();
  await here(2, 3);

  await lines.nth(1).getByRole("button").click();
  await here(1, 3);
  await expect(x).toHaveValue("-10");
  await lines.nth(0).getByRole("button").click();
  await expect(name).toHaveValue("Box");
  await lines.nth(2).getByRole("button").click();
  await here(2, 3);
  await expect(x).toHaveValue("-7");

  await entity.nth(2).click();
  await name.fill("Orb");
  await name.press("Enter");
  await here(3, 4);
  await entity.nth(1).click();
  await page.getByRole("button", { name: "Undo only this" }).click();
  await here(4, 5);
  await expect(x).toHaveValue("-10");
  await expect(entity.nth(1)).toHaveText("Crate (prop)");
  await expect(entity.nth(2)).toHaveText("Orb (prop)");

  await page.keyboard.press("Control+z");
  await here(3, 5);
  await expect(x).toHaveValue("-7");
  await page.keyboard.press("Control+Shift+Z");
  await here(4, 5);
  await expect(x).toHaveValue("-10");
  await page.keyboard.press("Control+Alt+z");
  await here(5, 6);
  await expect(entity.nth(1)).toHaveText("Box (prop)");
  await expect(entity.nth(2)).toHaveText("Orb (prop)");

  // What is typed and not sent yet is taken back by the field itself.
  await name.pressSequentially("es");
  await name.press("Control+z");
  await expect(name).not.toHaveValue("Boxes");
  await here(5, 6);
  expect(errors).toEqual([]);
});

test("a film goes from shot to shot, each seen by its camera", async ({ page }, info) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  const show = page.getByRole("combobox", { name: "Show" });
  await expect(show.getByRole("option", { selected: true })).toHaveText("Film");
  await expect(page.getByRole("combobox", { name: "Camera" })).toHaveCount(0);

  const canvas = page.locator("[data-panel=view] canvas");
  const picture = async (is: Buffer, wanted: boolean) =>
    expect(async () => {
      expect((await canvas.screenshot()).equals(is)).toBe(wanted);
    }).toPass({ timeout: 10_000 });
  const slider = page.getByRole("slider", { name: "Time" });
  const frame = page.getByLabel("Frame", { exact: true });
  const line = page.locator("[data-now-shot]");
  const blocks = page.locator("[data-shot]");
  await expect(line).toHaveText("Shot 001-0010 · Camera A");
  await slider.fill("59");
  await expect(frame).toHaveValue("59");
  await expect(line).toHaveText("Shot 001-0010 · Camera A");
  await expect(blocks).toHaveText([/001-0010/, /001-0020/]);
  await expect(blocks.first()).toHaveAttribute("aria-current", "true");
  const [first, second] = await blocks.evaluateAll((all) =>
    all.map((one) => one.getBoundingClientRect().width),
  );
  expect(Math.abs((first ?? 0) / (second ?? 1) / (60 / 36) - 1)).toBeLessThan(0.02);
  const before = await still(canvas);
  await slider.fill("60");
  await expect(line).toHaveText("Shot 001-0020 · Camera B");
  await expect(blocks.last()).toHaveAttribute("aria-current", "true");
  await expect(page.getByLabel("Timecode")).toHaveValue("00:00:02:12");
  await picture(before, false);
  const begins = await still(canvas);

  // The same moment of the scene, through the same camera.
  await show.selectOption("001 Scene 1");
  await page.getByRole("combobox", { name: "Camera" }).selectOption("2 Camera B");
  await expect(line).toHaveCount(0);
  await picture(begins, false);
  await page.getByLabel("Timecode").fill("2.5");
  await page.keyboard.press("Enter");
  await picture(begins, true);

  // A block goes to where its shot begins, and the numbers are those of the picture.
  await show.selectOption("Film");
  await blocks.first().click();
  await expect(frame).toHaveValue("0");
  await blocks.last().click();
  await expect(frame).toHaveValue("60");
  await picture(begins, true);
  await page.addStyleTag({ content: "[data-panel=view] svg { visibility: hidden }" });
  await page.getByRole("button", { name: "Box (prop)" }).click();
  // It has a line around it.
  await picture(begins, false);
  const lined = await still(canvas);
  const now = page.locator("[data-now=pl_01kdvdna0ae00800000000000a]");
  await expect(now).toContainText("now: 3.07, 0.70, 1.23 m");
  const x = page.getByLabel("x", { exact: true });
  await x.fill("-11");
  await x.press("Enter");
  await expect(now).toContainText("now: 2.07, 0.70, 1.23 m");
  await picture(lined, false);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(now).toContainText("now: 3.07, 0.70, 1.23 m");
  await picture(lined, true);
  await call(page, "view.choose", { id: "" });
  await picture(begins, true);

  // Forty shots of the same length share the width of the slider, which stays in the window.
  const many = info.outputPath("many");
  cpSync("tests/projects/two-shots", many, { recursive: true });
  const shots = Array.from({ length: 40 }, (_, at) => {
    return `{"id":"sh_${`${at}`.padStart(26, "0")}","order":"a0","number":"001-${at + 1000}","length":705600000,"kind":"blank"}\n`;
  });
  const file = join(many, "films/fi_01kdvdna01e008000000000001/shots.jsonl");
  writeFileSync(file, `{"format":"shots/2"}\n${shots.join("")}`);
  await page.getByLabel("Open a project folder").setInputFiles(many);
  await expect(blocks).toHaveCount(40);
  const wide = (await slider.boundingBox())?.width ?? 0;
  expect(wide).toBeLessThan(1601);
  expect((await blocks.last().boundingBox())?.width).toBeCloseTo(wide / 40, 1);
  expect(errors).toEqual([]);
});
