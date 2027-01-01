import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import { call } from "./help/kept.ts";
import { plainly } from "./help/looks.ts";

test.use({ viewport: { width: 1601, height: 1200 } });
test.beforeEach(({ context }) => plainly(context));

async function opened(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
}
const group = (page: Page, path: string) =>
  page.locator(`[data-default="${path}"] > summary`).click();
const enter = async (page: Page, path: string, text: string) => {
  const field = page.getByLabel(path, { exact: true });
  await field.fill(text);
  await field.press("Enter");
  await expect(field).not.toHaveAttribute("data-unsent");
};
const status = (page: Page) => page.getByRole("status").first();

/** How many seconds the first shot has that somebody gets with a camera. */
async function firstShot(page: Page): Promise<number> {
  await page.getByRole("button", { name: "New: Photos and text" }).click();
  await expect(status(page)).toHaveText("Untitled 1");
  const outline = async () => JSON.parse(await call(page, "project.outline"));
  for (const { id } of (await outline()).shots) await call(page, "shot.delete", { shot: id });
  await page.locator("[data-room=shoot]").click();
  await page.getByRole("button", { name: "Place a camera here" }).click();
  await expect(async () => expect((await outline()).shots).toHaveLength(1)).toPass();
  return (await outline()).shots[0].length / 705_600_000;
}

test("what somebody says is so from then on, also the next time", async ({ page }) => {
  await opened(page);
  await page.getByRole("button", { name: "Defaults", exact: true }).click();
  await group(page, "editor");
  await group(page, "editor/shots");
  await enter(page, "editor/shots/first", "3");
  // What cannot be is refused, and what was there stays.
  await enter(page, "editor/shots/first", "-3");
  await expect(page.locator("[data-panel=defaults] [role=alert]")).toContainText("more than 0");
  await expect(page.getByLabel("editor/shots/first", { exact: true })).toHaveValue("3");
  await page.reload();
  await opened(page);
  await page.getByRole("button", { name: "Defaults", exact: true }).click();
  await group(page, "editor");
  await group(page, "editor/shots");
  await expect(page.getByLabel("editor/shots/first", { exact: true })).toHaveValue("3");
  await page.getByRole("button", { name: "editor/shots/first as at first" }).click();
  await expect(page.getByLabel("editor/shots/first", { exact: true })).toHaveValue("10");
  await enter(page, "editor/shots/first", "4");
  const all = page.getByRole("button", { name: "All as at first", exact: true });
  await expect(all).toBeEnabled();
  await enter(page, "editor/shots/first", "10");
  await expect(all).toBeDisabled();
  await enter(page, "editor/shots/first", "4");
  expect(await firstShot(page)).toBe(4);
});

test("how many steps can be taken back is said there", async ({ page }) => {
  await opened(page);
  await page.getByRole("button", { name: "Defaults", exact: true }).click();
  await group(page, "work");
  await group(page, "work/undo");
  await enter(page, "work/undo/most", "0");
  await expect(page.locator("[data-panel=defaults] [role=alert]")).toContainText("1 or more");
  await enter(page, "work/undo/most", "3");
  const undo = page.getByRole("button", { name: "Undo", exact: true });
  for (const name of ["A", "B", "C", "D", "E"]) {
    await call(page, "project.rename", { name });
  }
  await expect(status(page)).toHaveText("E");
  for (const left of ["D", "C", "B"]) {
    await undo.click();
    await expect(status(page)).toHaveText(left);
  }
  await expect(undo).toBeDisabled();
});

test("what was typed is seen until it is taken, and nobody sees the old one", async ({ page }) => {
  // Whoever looks at it takes a while.
  await page.addInitScript(() => {
    const post = Worker.prototype.postMessage;
    let last = Promise.resolve();
    Worker.prototype.postMessage = function (...all: unknown[]) {
      last = last.then(() => new Promise((done) => setTimeout(done, 100)));
      last.then(() => Reflect.apply(post, this, all));
    };
  });
  await opened(page);
  await page.getByRole("button", { name: "Defaults", exact: true }).click();
  await group(page, "quality");
  await group(page, "quality/sets");
  await group(page, "quality/sets/best");
  const field = page.getByLabel("quality/sets/best/points", { exact: true });
  await field.fill("0.25");
  // All values that the field ever has from now on.
  const seen = field.evaluate(async (input: HTMLInputElement) => {
    const all = new Set<string>();
    for (let n = 0; n < 60; n++) {
      const now = document.querySelector<HTMLInputElement>(`[aria-label="${input.ariaLabel}"]`);
      all.add(`${now?.value}`);
      await new Promise((done) => setTimeout(done, 20));
    }
    return [...all];
  });
  await field.press("Enter");
  expect(await seen).toEqual(["0.25"]);
  await expect(field).not.toHaveAttribute("data-unsent");
  await expect(field).toHaveValue("0.25");
});

test("a quality with a name of one's own can be chosen, and be gone again", async ({ page }) => {
  await opened(page);
  await page.getByRole("button", { name: "Defaults", exact: true }).click();
  await group(page, "quality");
  await group(page, "quality/sets");
  await page.getByLabel("Name of one more in quality/sets").fill("draft");
  await page.getByRole("button", { name: "Add it like best" }).click();
  await group(page, "quality/sets/draft");
  await enter(page, "quality/sets/draft/points", "0.25");
  const quality = page.getByRole("combobox", { name: "Quality" });
  await quality.selectOption("draft");
  // One's own begins as the last one was.
  await quality.selectOption("own");
  await expect(page.locator('input[data-do="view.quality"]').first()).toHaveValue("0.25");
  await quality.selectOption("draft");
  await page.getByRole("button", { name: "Delete draft" }).click();
  await expect(quality.locator("option", { hasText: "Draft" })).toHaveCount(0);
  // Whoever had chosen it gets what is usual, and the page goes on.
  await expect(quality).not.toHaveValue("draft");
});

test("a command takes what it does not say from there", async ({ page }) => {
  await opened(page);
  await page.getByRole("button", { name: "New: 3D", exact: true }).click();
  await expect(status(page)).toHaveText("Untitled 1");
  await call(page, "defaults.set", { path: "new/fog/density", value: 0.125 });
  const { scenes } = JSON.parse(await call(page, "project.outline"));
  await call(page, "scene.setFog", { scene: scenes[0].id });
  const now = await call(page, "scene.fog", { scene: scenes[0].id, t: 0 });
  expect(now).toContain("0.125");
});

test("all of them can be downloaded, changed and opened", async ({ page }, info) => {
  await opened(page);
  await page.getByRole("button", { name: "Defaults", exact: true }).click();
  const coming = page.waitForEvent("download");
  await page.getByRole("button", { name: "Download", exact: true }).last().click();
  const zip = info.outputPath("defaults.zip");
  await (await coming).saveAs(zip);
  execFileSync("unzip", ["-q", zip, "-d", info.outputPath("all")]);
  for (const name of ["new", "marks", "work", "editor", "quality", "files", "nights", "library"]) {
    const [theirs, ours] = [info.outputPath(`all/defaults/${name}.json`), `defaults/${name}.json`];
    const [a, b] = [theirs, ours].map((path) => JSON.parse(readFileSync(path, "utf8")));
    expect(a).toEqual(b);
  }
  const file = info.outputPath("all/defaults/editor.json");
  const all = JSON.parse(readFileSync(file, "utf8"));
  writeFileSync(file, JSON.stringify({ ...all, lenses: [21, 40] }));
  const open = async (path: string) => {
    const chooser = page.waitForEvent("filechooser");
    await page.getByRole("button", { name: "Open files" }).click();
    const input = (await chooser).element();
    expect(await input.evaluate((input) => input.isConnected)).toBe(true);
    await (await chooser).setFiles(path);
  };
  await open(file);
  await group(page, "editor");
  await expect(page.getByLabel("editor/lenses", { exact: true })).toHaveValue("[21,40]");
  const other = info.outputPath("other.json");
  writeFileSync(other, "{}");
  await open(other);
  await expect(page.locator("[data-panel=defaults] [role=alert]")).toContainText("other.json");
  // And the zip itself, as it was downloaded.
  await open(zip);
  await expect(page.getByLabel("editor/lenses", { exact: true })).not.toHaveValue("[21,40]");
  await expect(page.locator("[data-panel=defaults] [role=alert]")).toHaveCount(0);
  // One from a time when there was less, with the one quality that files had then.
  const { films, film, filmWithoutCard, ...old } = JSON.parse(
    readFileSync("defaults/quality.json", "utf8"),
  );
  const { pictures, ...files } = films.draft;
  expect([film, filmWithoutCard, pictures]).not.toContain(undefined);
  const before = info.outputPath("quality.json");
  writeFileSync(before, JSON.stringify({ ...old, files: { ...files, ways: 7 } }));
  await open(before);
  await group(page, "quality");
  await expect(page.getByLabel("quality/film", { exact: true })).toHaveValue("Mine");
  await expect(page.locator("[data-panel=defaults] [role=alert]")).toHaveCount(0);
});

test("what no command would take is refused when it is set", async ({ page }) => {
  await opened(page);
  const set = (path: string, value: unknown) => call(page, "defaults.set", { path, value });
  for (const [path, value, why] of [
    ["nights/night/power", -1, "power"],
    ["nights/night/hour", -1, "time"],
    ["nights/night/haze", 1000, "haze"],
    ["new/fog/density", 1000, "density"],
    ["new/shake/waves", [], "waves"],
    ["new/shake/waves", [[0.4, -1]], "waves"],
    ["new/shake/waves", [[0.4]], "waves"],
    ["library/kinds/Box/body/shape", "cheese", "shape"],
    ["library/kinds/Box/body", { shape: "cheese" }, "shape"],
    ["projects/3d", "no such command", "line 1"],
    ["quality/sets/__proto__", { points: 0.5, samples: 1, ways: 0, pictures: 1 }, "__proto__"],
  ] as const) {
    expect(await set(path, value), path).toContain(why);
  }
  const { all } = JSON.parse(await call(page, "defaults.list"));
  expect([all.nights.night.power, all.new.fog.density]).toEqual([1, 0.01]);
  // What can be done is taken, and the engine goes on with what it had.
  await set("nights/night/power", 2);
  for (const waves of [[[0.5, 1]], [1, 2, 3, 4, 5].map((is) => [is, 1 / is])]) {
    expect(await set("new/shake/waves", waves)).toBe("Done");
  }
  const now = JSON.parse(await call(page, "defaults.list"));
  expect(now.all.nights.night.power).toBe(2);

  await page.getByRole("button", { name: "Defaults", exact: true }).click();
  await group(page, "quality");
  await group(page, "quality/sets");
  const name = page.getByLabel("Name of one more in quality/sets");
  const alert = page.locator("[data-panel=defaults] [role=alert]");
  for (const [text, why] of [
    ["a/b", '"/"'],
    ["best", "already"],
    ["own", "in no set"],
    ["my own", "look the same"],
  ] as const) {
    await name.fill(text);
    await name.press("Enter");
    await expect(alert).toContainText(why);
  }
});

test("two windows change two of them, and both stay", async ({ page, context }) => {
  const other = await context.newPage();
  for (const one of [page, other]) await opened(one);
  await call(page, "defaults.set", { path: "new/fog/density", value: 0.05 });
  await call(other, "defaults.set", { path: "new/fog/falloff", value: 33 });
  for (const one of [page, other]) {
    await expect(async () => {
      const { all } = JSON.parse(await call(one, "defaults.list"));
      expect(all.new.fog).toEqual({ density: 0.05, dims: 1, falloff: 33 });
    }).toPass();
  }
});
