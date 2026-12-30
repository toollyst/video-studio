import { cpSync, readFileSync, writeFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";

/** What the entities are called. Beside each name is a button that puts it into the scene. */
const ENTITIES = '[aria-label="Entities"] [aria-pressed]';

/** Opens the page and collects what goes wrong on it. */
async function start(page: Page) {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  await page.goto("/");
  await expect(page.getByRole("button", { name: "New: 3D" })).toBeEnabled();
  return errors;
}

const rows = (page: Page) => page.locator("table tbody tr");

async function other(page: Page, than: Buffer, wanted = true) {
  let is = than;
  await expect(async () => {
    is = await page.locator("[data-panel=view] canvas").screenshot();
    expect(is.equals(than)).toBe(!wanted);
  }).toPass({ timeout: 10_000 });
  return is;
}

test("a new project is ready to be filmed, and its film can change", async ({ page }, info) => {
  const errors = await start(page);
  const asked: string[] = [];
  page.on("dialog", (dialog) => {
    asked.push(dialog.message());
    return dialog.dismiss();
  });
  const sample = await page.locator("[data-panel=view] canvas").screenshot();
  const make = page.getByRole("button", { name: "New: 3D" });
  const undo = page.getByRole("button", { name: "Undo", exact: true });
  await make.click();
  await expect(page.getByRole("status")).toHaveText("Untitled 1");
  await expect(page.locator("[data-now-shot]")).toHaveText("Shot 001-0010 · Camera A");
  await expect(rows(page)).toHaveText(["001-001000:00:00:0010.00240"]);
  await expect(undo).toBeDisabled();
  await other(page, sample);
  await page.screenshot({ path: info.outputPath("new.png"), fullPage: true });

  const choice = (name: string) => page.getByRole("combobox", { name });
  await expect(choice("Frames per second").getByRole("option", { selected: true })).toHaveText(
    "24",
  );
  await choice("Frames per second").selectOption("30");
  await expect(rows(page)).toHaveText(["001-001000:00:00:0010.00240 → 300"]);
  await undo.click();
  await expect(rows(page)).toHaveText(["001-001000:00:00:0010.00240"]);
  await choice("Aspect").selectOption("9:16");
  const [width, height] = [page.getByLabel("Width"), page.getByLabel("Height")];
  await expect(width).toHaveValue("1080");
  await expect(height).toHaveValue("1920");
  await expect(choice("Size").getByRole("option", { selected: true })).toHaveText("1080×1920");
  await width.fill("0");
  await width.press("Enter");
  await expect(page.getByRole("alert")).toContainText('"size" should be a list of 2');
  await expect(width).toHaveValue("1080");
  await page.getByLabel("Start").fill("01:00:00:00");
  await page.getByLabel("Start").press("Enter");
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(page.getByLabel("Start")).toHaveValue("01:00:00:00");

  // What was changed stays in the list of projects, so nobody has to be asked.
  await page.locator('[data-do="project.list"]').click();
  await make.click();
  await expect(page.getByRole("status")).toHaveText("Untitled 2");
  await expect(width).toHaveValue("1920");
  const projects = page.getByRole("list", { name: "Projects" }).getByRole("listitem");
  await expect(projects).toHaveText([/^Untitled 2 .* Open now$/, /^Untitled 1 .* Open$/]);
  await projects.nth(1).getByRole("button").click();
  await expect(width).toHaveValue("1080");
  // The number is one that no other project has, also after the page was loaded again.
  await expect(page.locator("[data-saved]")).toHaveText("Saved");
  await page.reload();
  await expect(page.locator("[data-saved]")).toHaveText("Saved");
  await make.click();
  await expect(page.getByRole("status")).toHaveText("Untitled 3");
  expect(asked).toEqual([]);
  expect(errors).toEqual([]);
});

test("another frame rate shows the same moment of the film", async ({ page }) => {
  const errors = await start(page);
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.getByRole("status")).toHaveText("Two shots");
  const canvas = page.locator("[data-panel=view] canvas");
  const bar = page.getByRole("slider", { name: "Time" });
  const frame = page.getByLabel("Frame", { exact: true });
  const rate = page.getByRole("combobox", { name: "Frames per second" });
  const undo = page.getByRole("button", { name: "Undo", exact: true });
  /** Which frame is on, what it is called, and in which shot. */
  const on = async (n: number, timecode: string, shot: string) => {
    await expect(frame).toHaveValue(`${n}`);
    await expect(bar).toHaveValue(`${n}`);
    await expect(page.getByLabel("Timecode")).toHaveValue(timecode);
    await expect(page.locator("[data-now-shot]")).toContainText(shot);
  };
  const first = await canvas.screenshot();
  await bar.fill("72");
  await on(72, "00:00:03:00", "Shot 001-0020");
  const picture = await other(page, first);

  await rate.selectOption("60");
  await on(180, "00:00:03:00", "Shot 001-0020");
  await other(page, picture, false);
  await undo.click();
  await on(72, "00:00:03:00", "Shot 001-0020");
  await other(page, picture, false);

  // Slower and back again: the frame is the one it was, and not one nearby. The keys work while
  // the cursor still stands in the box, which then says the frame that is on.
  await rate.selectOption("60");
  await frame.fill("151");
  await on(151, "00:00:02:31", "Shot 001-0020");
  const between = await canvas.screenshot();
  await frame.press("Control+z");
  await on(60, "00:00:02:12", "Shot 001-0020");
  await frame.press("Control+Shift+z");
  await on(151, "00:00:02:31", "Shot 001-0020");
  await other(page, between, false);
  // Also when the film gets another rate while one of its scenes is on.
  const show = page.getByRole("combobox", { name: "Show" });
  const film = await show.inputValue();
  await show.selectOption({ index: 1 });
  await rate.selectOption("24");
  await expect(rate).toHaveValue("24/1");
  await show.selectOption(film);
  await on(60, "00:00:02:12", "Shot 001-0020");
  expect(errors).toEqual([]);
});

test("a set goes into the new scene, and one undo takes it out", async ({ page }, info) => {
  const errors = await start(page);
  const sample = await page.locator("[data-panel=view] canvas").screenshot();
  await page.getByRole("button", { name: "New: 3D" }).click();
  await expect(page.locator("[data-now-shot]")).toHaveText("Shot 001-0010 · Camera A");
  const before = await other(page, sample);
  await page
    .locator("[data-panel=view] canvas")
    .screenshot({ path: info.outputPath("before.png") });
  const entities = page.locator(ENTITIES);
  const three = ["Floor (background)", "Sun (light)", "Camera A (camera)"];
  await expect(entities).toHaveText(three);
  const choose = page.getByRole("group", { name: "Choose a set" });
  /** The entities that stand somewhere. */
  const standing = async () => {
    const all: string[] = [];
    for (const one of await entities.all()) {
      await one.click();
      if (await page.locator("[data-placement]").count()) all.push(await one.innerText());
    }
    return all.join();
  };

  const undo = page.getByRole("button", { name: "Undo", exact: true });
  const set = async (put: () => Promise<void>, end: string) => {
    await put();
    await expect(choose).toHaveCount(0);
    await expect(entities).toHaveCount(10);
    const now = await other(page, before);
    // One ground, one sun and one camera, and the shot is taken with the camera it had.
    expect(await standing()).toBe(
      "Ground (background),Tower (background),Wall (background)," +
        "Step (prop),Ball (prop),Evening sun (light),Blocks camera (camera)",
    );
    await expect(page.locator("[data-now-shot]")).toHaveText("Shot 001-0010 · Blocks camera");
    await page
      .locator("[data-panel=view] canvas")
      .screenshot({ path: info.outputPath(`${end}.png`) });
    await undo.click();
    await expect(undo).toBeDisabled();
    await expect(entities).toHaveText(three);
    await expect(choose).toBeVisible();
    await other(page, before, false);
    return now;
  };
  // A hand that is too fast still gets only one.
  const now = await set(() => choose.getByRole("button", { name: "Blocks" }).dblclick(), "set");
  await page.locator("[data-panel=view] canvas").screenshot({ path: info.outputPath("back.png") });
  const file = info.outputPath("mine.json");
  cpSync("packages/editor/src/sets/blocks.json", file);
  const fromFile = page.getByLabel("From a file");
  const again = await set(() => fromFile.setInputFiles(file), "from-file");
  expect(again.equals(now)).toBe(true);

  writeFileSync(file, readFileSync(file, "utf8").replace(/set\/\d+/, "set/99"));
  await fromFile.setInputFiles(file);
  await expect(page.getByRole("alert")).toContainText("a newer version made this set");
  writeFileSync(file, "{");
  await fromFile.setInputFiles(file);
  await expect(page.getByRole("alert")).toHaveText("mine.json is not a set");
  expect(errors).toEqual([]);
});

test("photos and text begin with one color and no word of a camera", async ({ page }, info) => {
  const errors = await start(page);
  const canvas = page.locator("[data-panel=view] canvas");
  const sample = await canvas.screenshot();
  await page.getByLabel("New: Photos and text, color").fill("#336699");
  await page.getByRole("button", { name: "New: Photos and text" }).click();
  await expect(page.locator("[data-now-shot]")).toHaveText("Shot 001-0010");
  await other(page, sample);
  /** The least and the most of red, green and blue on the canvas. */
  const colors = async () => {
    const png = (await canvas.screenshot()).toString("base64");
    return page.evaluate(async (png) => {
      const image = await createImageBitmap(
        await (await fetch(`data:image/png;base64,${png}`)).blob(),
      );
      const context = new OffscreenCanvas(image.width, image.height).getContext("2d");
      context?.drawImage(image, 0, 0);
      // The last points can lie half beside the picture.
      const data = context?.getImageData(0, 0, image.width - 1, image.height - 1).data ?? [];
      const all = [255, 255, 255, 0, 0, 0];
      data.forEach((x, at) => {
        const i = at % 4;
        if (i === 3) return;
        all[i] = Math.min(all[i] ?? 0, x);
        all[i + 3] = Math.max(all[i + 3] ?? 0, x);
      });
      return all;
    }, png);
  };
  const one = async () => {
    const wanted = [0x33, 0x66, 0x99, 0x33, 0x66, 0x99];
    const is = await colors();
    expect(is.every((x, i) => Math.abs(x - (wanted[i] ?? 0)) <= 1)).toBe(true);
    await expect(page.locator("main")).not.toContainText("Camera");
  };
  await one();
  await page.getByRole("combobox", { name: "Show" }).selectOption("001 Scene 1");
  await expect(page.locator("[data-now-shot]")).toHaveCount(0);
  await one();
  await page.screenshot({ path: info.outputPath("flat.png"), fullPage: true });
  expect(errors).toEqual([]);
});

test("a film without a shot has its settings too", async ({ page }, info) => {
  const errors = await start(page);
  const folder = info.outputPath("no-shots");
  cpSync("tests/projects/two-shots", folder, { recursive: true });
  writeFileSync(
    `${folder}/films/fi_01kdvdna01e008000000000001/shots.jsonl`,
    '{"format":"shots/2"}\n',
  );
  await page.getByLabel("Open a project folder").setInputFiles(folder);
  await expect(page.getByRole("status")).toHaveText("Two shots");
  await expect(page.getByRole("group", { name: "Film settings" })).toBeVisible();
  await expect(rows(page)).toHaveCount(0);
  await expect(page.getByRole("group", { name: "Choose a set" })).toHaveCount(0);
  await page.getByRole("combobox", { name: "Size" }).selectOption("1280×720");
  await expect(page.getByLabel("Width")).toHaveValue("1280");
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect(errors).toEqual([]);
});
