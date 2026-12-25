import { execFileSync } from "node:child_process";
import { cpSync, readFileSync } from "node:fs";
import { expect, type Locator, type Page, test } from "@playwright/test";
import type { Project } from "../../../packages/api/src/types.ts";
import { wears } from "./film.ts";
import { flushed, flushSlowly, inSaver, worker } from "./saver.ts";

const button = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true }).first();
const press = (page: Page, name: string) => button(page, name).click();
const title = (page: Page) => page.getByRole("status").first();
const saved = (page: Page) => page.locator("[data-saved]");
const entity = (page: Page) =>
  page.getByRole("list", { name: "Entities" }).locator("[aria-pressed]").first();
const steps = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
/** The lines of the list of projects, or the one with this in it. */
const rows = (page: Page, of = "") => page.locator("[data-project]").filter({ hasText: of });
const openIt = (page: Page, of: string) =>
  rows(page, of).getByRole("button", { name: "Open", exact: true });

let asked: string[] = [];
let answer: "accept" | "dismiss" = "dismiss";
test.beforeEach(({ page }) => {
  [asked, answer] = [[], "dismiss"];
  page.on("dialog", (dialog) => {
    asked.push(dialog.message());
    return dialog[answer]();
  });
});

async function start(page: Page) {
  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
}

async function list(page: Page) {
  const show = page.locator('[data-do="project.list"]');
  if ((await show.getAttribute("aria-expanded")) === "true") await show.click();
  await show.click();
  await expect(show).toHaveAttribute("aria-expanded", "true");
}

/** Makes one, and gives it a step so that it is worth something. */
async function make(page: Page, name: string) {
  await press(page, "New: 3D");
  await expect(title(page)).toHaveText(name);
  await rename(page, `${name} first`);
}

async function openShots(page: Page) {
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(title(page)).toHaveText("Two shots");
}

async function rename(page: Page, name: string) {
  await entity(page).click();
  await page.getByLabel("Name", { exact: true }).fill(name);
  await page.getByLabel("Name", { exact: true }).press("Enter");
  await expect(entity(page)).toContainText(`${name} (`);
}

/** Does something by its name, and gives the answer. */
async function call(page: Page, name: string, args: object = {}): Promise<string> {
  const all = page.locator('[data-do="all.show"]');
  if ((await all.getAttribute("aria-expanded")) !== "true") await all.click();
  await page.getByLabel("Command", { exact: true }).selectOption(name);
  // Not the answer from before.
  await expect(page.getByLabel("Answer")).toBeEmpty();
  await page.getByLabel("Arguments").fill(JSON.stringify(args));
  await press(page, "Do");
  await expect(page.getByLabel("Answer")).not.toBeEmpty();
  return page.getByLabel("Answer").innerText();
}

type Disk = Record<string, string>;
/** Every file of ours inside the browser. Every letter stands for one byte. */
const disk = (page: Page): Promise<Disk> =>
  page.evaluate(async () => {
    const all: Record<string, string> = {};
    const walk = async (folder: FileSystemDirectoryHandle, inside: string) => {
      for await (const [name, one] of folder.entries()) {
        if (one instanceof FileSystemFileHandle) {
          const bytes = await (await one.getFile()).arrayBuffer();
          all[inside + name] = new TextDecoder("latin1").decode(bytes);
        } else await walk(one as FileSystemDirectoryHandle, `${inside}${name}/`);
      }
    };
    const top = await navigator.storage.getDirectory();
    await walk(await top.getDirectoryHandle("kino"), "");
    return all;
  });

/** Puts these files there behind the back of the page, or takes away those without a text. */
const write = (page: Page, all: [path: string, text: string | null][]) =>
  page.evaluate(async (all) => {
    for (const [path, text] of all) {
      const [name = "", ...names] = path.split("/").reverse();
      let folder = await navigator.storage.getDirectory();
      for (const one of ["kino", ...names.reverse()]) {
        folder = await folder.getDirectoryHandle(one, { create: true });
      }
      const file = await folder.getFileHandle(name, { create: true });
      const writer = await file.createWritable();
      await writer.write(text ?? "");
      await writer.close();
      if (text === null) await folder.removeEntry(name);
    }
  }, all);

/** Both tables of a project, the newest first. */
const tables = (disk: Disk, id: string): { n: number; files: Record<string, number> }[] =>
  ["a", "b"]
    .flatMap((side) => disk[`projects/${id}/table.${side}`]?.slice(65) ?? [])
    .map((json) => JSON.parse(json))
    .sort((a, b) => b.n - a.n);

/** The files of a project, as the newest table names them. */
function filesOf(disk: Disk, id: string): Disk {
  const parts = Object.entries(tables(disk, id)[0]?.files ?? {});
  return Object.fromEntries(
    parts.map(([path, n]) => [path, disk[`projects/${id}/parts/${n}`] ?? ""]),
  );
}

const sizeOf = (disk: Disk, id: string) =>
  Object.values(filesOf(disk, id)).reduce((sum, file) => sum + file.length, 0);

const row = (page: Page, id: string) => page.locator(`[data-project=${id}]`);
const idOf = async (page: Page, of: string) =>
  (await rows(page, of).getAttribute("data-project")) ?? "";

/** What is in the list of what was done, and what can be done with it. */
const history = async (page: Page) => ({
  steps: await steps(page).allInnerTexts(),
  undo: await button(page, "Undo").isEnabled(),
  redo: await button(page, "Redo").isEnabled(),
  first: await entity(page).innerText(),
});

/** The projects that no other page can open now. */
const taken = (page: Page) =>
  page.evaluate(async () => {
    const { held } = await navigator.locks.query();
    return held?.flatMap(({ name }) => name?.match(/^kino:(.*)/)?.[1] ?? []);
  });

/** Opens one from the list and waits until it is there and nothing is on its way any more. */
async function goTo(page: Page, name: string) {
  const id = await idOf(page, name);
  await row(page, id).getByRole("button").click();
  await expect(row(page, id)).toContainText("Open now");
  await expect(title(page)).toHaveText(name);
  await expect(saved(page)).toHaveText("Saved");
}

test("projects open again as they were left, and that changes nothing in them", async ({
  page,
}) => {
  await start(page);
  await list(page);
  await expect(page.getByText("Nothing is kept in this browser yet")).toBeVisible();
  const left = new Map<string, Awaited<ReturnType<typeof history>>>();
  for (const name of ["Untitled 1", "Two shots", "Untitled 2"]) {
    if (name === "Two shots") await openShots(page);
    else await make(page, name);
    for (const step of ["second", "third"]) await rename(page, `${name} ${step}`);
    if (name === "Two shots") {
      await rename(page, "Taken back");
      await press(page, "Undo");
      await expect(button(page, "Redo")).toBeEnabled();
    }
    left.set(name, await history(page));
  }
  await press(page, "New: 3D");
  await expect(rows(page)).toHaveText([/^Untitled 3/, /^Untitled 2/, /^Two sh/, /^Untitled 1/]);
  const before = await disk(page);
  const listing = async () => JSON.parse(await call(page, "project.list")).all;
  /** The clock of the disk is a moment behind for the one that was open first. */
  const times = async () =>
    (await listing()).map(({ id, name, at }: Project) => [id, name === "Untitled 3" ? 0 : at]);
  const [all, listed] = [await listing(), await times()];
  expect(all.map(({ open }: Project) => open)).toEqual(["here", "", "", ""]);
  for (const { id, name, size, why } of all) {
    expect(JSON.parse(filesOf(before, id)["project.json"] ?? "").name).toBe(name);
    expect([size, why]).toEqual([sizeOf(before, id), ""]);
  }

  // Opening them, and loading the page again, leaves every byte and every time as it was.
  for (const [name, was] of left) {
    await goTo(page, name);
    const id = await idOf(page, name);
    for (const again of [false, true]) {
      if (again) await page.reload();
      await expect(title(page)).toHaveText(name);
      await expect(steps(page)).toHaveCount(was.steps.length);
      expect(await history(page)).toEqual(was);
      expect(await times()).toEqual(listed);
      expect(filesOf(await disk(page), id)).toEqual(filesOf(before, id));
    }
  }

  // The one that is open stays as it is, and so does the time. Another one is at its beginning.
  await goTo(page, "Two shots");
  const frame = page.getByLabel("Frame", { exact: true });
  await frame.fill("50");
  const itself = { project: await idOf(page, "Open now") };
  expect(await call(page, "project.openEarlier", itself)).toBe("Done");
  await expect(frame).toHaveValue("50");
  await press(page, "Play");
  await goTo(page, "Untitled 2");
  await expect(button(page, "Play")).toBeVisible();
  await expect(frame).toHaveValue("0");

  // A change after that is there when the page is loaded again, and so is all before it.
  await goTo(page, "Two shots");
  await rename(page, "Goes on");
  await expect(saved(page)).toHaveText("Saved");
  await expect(rows(page).first()).toContainText("Two shots");
  await page.reload();
  await expect(entity(page)).toContainText("Goes on (");
  for (let undone = 0; undone < 3; undone++) await press(page, "Undo");
  await expect(button(page, "Undo")).toBeDisabled();
  await expect(entity(page)).toHaveText("Floor (background)");
  expect(asked).toEqual([]);
});

test("what is done right before another one is opened is not lost", async ({ page }) => {
  test.setTimeout(600_000);
  await flushSlowly(page, 30);
  await start(page);
  await list(page);
  const last = new Map<string, string[]>();
  for (const name of ["Untitled 1", "Untitled 2"]) {
    await make(page, name);
    last.set(name, [`${name} first`]);
  }
  await page.evaluate(() => {
    const click = () =>
      Object.assign(window, { clicked: performance.timeOrigin + performance.now() });
    window.addEventListener("click", click, true);
  });
  const opened: number[] = [];
  for (let n = 1; n <= 50; n++) {
    const [from, to] = n % 2 ? ["Untitled 2", "Untitled 1"] : ["Untitled 1", "Untitled 2"];
    await entity(page).click();
    await page.getByLabel("Name", { exact: true }).fill(`n${n}`);
    // What stands in the field goes there first, though nobody pressed Enter.
    await openIt(page, to).click();
    opened[n] = await page.evaluate(() => Reflect.get(window, "clicked"));
    last.get(from)?.push(`n${n}`);
    const all = last.get(to) ?? [];
    await expect(title(page)).toHaveText(to);
    await expect(entity(page)).toHaveText(`${all.at(-1)} (background)`);
    // The first line is the beginning.
    await expect(steps(page)).toHaveCount(all.length + 1);
    await expect(button(page, "Undo")).toBeEnabled();
  }
  await press(page, "Undo");
  await expect(entity(page)).toHaveText("n47 (background)");
  expect(asked).toEqual([]);
  // Otherwise nothing was still on its way when the other one was opened.
  const all = await flushed(page);
  const late = opened.filter((at, n) => (all.find(([to]) => to >= n)?.[1] ?? 0) > at);
  expect(late.length).toBeGreaterThanOrEqual(40);
});

/** Presses without a pointer, as a screen reader does, or as an older WebKit does it for one. */
const pressed = (how: "click" | "mouse", what: Locator) =>
  what.evaluate((button: HTMLElement, how) => {
    if (how === "click") return button.click();
    for (const type of ["mousedown", "mouseup", "click"]) {
      button.dispatchEvent(new MouseEvent(type, { bubbles: true, cancelable: true }));
    }
  }, how);

for (const how of ["click", "mouse", "hand"] as const) {
  test(`what is half typed stays when something is pressed: ${how}`, async ({ page }) => {
    await start(page);
    await make(page, "Untitled 1");
    const name = page.getByLabel("Name", { exact: true });
    const press = (what: Locator) => (how === "hand" ? what.click() : pressed(how, what));
    const type = async (text: string) => {
      await entity(page).click();
      await name.fill(text);
      // A press that no click comes after.
      await name.click({ button: "right" });
    };
    const count = await steps(page).count();
    // It is one step, and that is the one that goes.
    await type("half 1");
    await press(button(page, "Undo"));
    await expect(entity(page)).toContainText("Untitled 1 first");
    await expect(button(page, "Redo")).toBeEnabled();
    await press(button(page, "Redo"));
    await expect(entity(page)).toContainText("half 1");
    await expect(steps(page)).toHaveCount(count + 1);

    await type("half 2");
    await press(button(page, "New: 3D"));
    await expect(title(page)).toHaveText("Untitled 2");
    await expect(entity(page)).not.toContainText("half");
    await rename(page, "second");
    const others = await steps(page).count();
    await list(page);
    await type("half 3");
    await press(openIt(page, "Untitled 1"));
    await expect(entity(page)).toContainText("half 2");
    await expect(steps(page)).toHaveCount(count + 2);
    await list(page);
    await openIt(page, "Untitled 2").click();
    await expect(entity(page)).toContainText("half 3");
    await expect(steps(page)).toHaveCount(others + 1);
  });
}

test("one that cannot be opened says why, and can be taken as it is", async ({ page }, info) => {
  await start(page);
  await list(page);
  const names = [1, 2, 3, 4, 5, 6].map((n) => `Untitled ${n}`);
  for (const name of names) await make(page, name);
  await expect(rows(page)).toHaveCount(6);
  await expect(rows(page).first()).toContainText("Open now");
  const [torn = "", gone = "", empty = "", strange = "", newer = "", now = ""] = await Promise.all(
    names.map((name) => idOf(page, name)),
  );
  const was = await disk(page);
  const part = (id: string, path: string, at = 0) => {
    const n = tables(was, id)[at]?.files[path];
    return n === undefined ? "" : `projects/${id}/parts/${n}`;
  };
  const inBoth = (path: string) => /^scenes/.test(path) && part(gone, path) === part(gone, path, 1);
  const both = Object.keys(filesOf(was, gone)).find(inBoth);
  const format = (id: string, to: string): [string, string] => {
    const path = part(id, "project.json");
    return [path, (was[path] ?? "").replace(/project\/\d+/, to)];
  };
  await write(page, [
    [`projects/${torn}/table.a`, "half"],
    [`projects/${torn}/table.b`, "half"],
    [part(gone, both ?? ""), null],
    [part(empty, "project.json"), ""],
    format(strange, "film/1"),
    format(newer, "project/999"),
    ["projects/br_never/table.a", "half"],
  ]);

  const says = async (id: string, why: string) => {
    await expect(row(page, id)).toContainText(`Cannot be opened: ${why}`);
    await expect(row(page, id).getByRole("button")).toHaveText("Download it as it is");
  };
  // The one that is open can still be written to.
  const others = async (inside = "") => {
    const all = Object.entries(await disk(page));
    const some = all.filter(([path]) => !path.includes(now) && path.startsWith(inside));
    return Object.fromEntries(some.map(([path, text]) => [path.slice(inside.length), text]));
  };
  const before = await others();
  await list(page);
  await says(torn, "it is damaged");
  await says(gone, "some of its files are gone");
  await says(empty, "its project.json is empty");
  await expect(rows(page)).toHaveCount(6);

  const take = async (id: string) => {
    const coming = page.waitForEvent("download");
    await row(page, id).getByRole("button").click();
    const file = await coming;
    const path = info.outputPath(`${id}.zip`);
    await file.saveAs(path);
    const unzip = (...how: string[]) => execFileSync("unzip", how, { encoding: "latin1" });
    const paths = unzip("-Z1", path).trim().split("\n");
    const files = Object.fromEntries(paths.map((one) => [one, unzip("-p", path, one)]));
    return { name: file.suggestedFilename(), files };
  };
  const { [both ?? ""]: _, ...rest } = filesOf(was, gone);
  expect(await take(gone)).toEqual({ name: "Untitled 2.zip", files: rest });
  expect(await take(torn)).toEqual({
    name: `${torn}.zip`,
    files: await others(`projects/${torn}/`),
  });
  expect(await others()).toEqual(before);

  // Neither by its name, nor when only the engine finds out that it cannot be opened.
  const why = "some of its files are gone";
  expect(await call(page, "project.openEarlier", { project: gone })).toBe(why);
  await expect(page.getByRole("alert")).toHaveText(why);
  await expect(title(page)).toHaveText("Untitled 6");
  await row(page, strange).getByRole("button", { name: "Open", exact: true }).click();
  await expect(page.getByRole("alert")).toContainText('not "film/1"');
  await says(strange, (await page.getByRole("alert").innerText()).trim());
  await expect.poll(() => taken(page)).toEqual([now]);
  await expect(saved(page)).toHaveText("Saved");
  await page.screenshot({ path: info.outputPath("projects.png") });
  await expect(title(page)).toHaveText("Untitled 6");
  await rename(page, "Goes on");
  await goTo(page, "Untitled 5");
  await expect(entity(page)).toHaveText("Untitled 5 first (background)");
  await expect(page.getByRole("note")).toContainText(
    "Read only: a newer version wrote project.json",
  );
  await goTo(page, "Untitled 6");
  await expect(entity(page)).toHaveText("Goes on (background)");
  await expect(page.getByRole("note")).toHaveCount(0);
  expect(filesOf(await disk(page), newer)["project.json"]).toContain("project/999");

  // One that is not there makes nothing.
  for (const name of ["project.openEarlier", "project.downloadEarlier"]) {
    expect(await call(page, name, { project: "br_none" })).toBe('"br_none" is not here');
  }
  expect(Object.keys(await disk(page)).join()).not.toContain("br_none");
});

test("the example is there once, until somebody changes it", async ({ page }, info) => {
  test.setTimeout(120_000);
  // Somebody who was never here before.
  await page.addInitScript(() => localStorage.removeItem("kopfkino.example"));
  const example = rows(page, "First film");
  const again = async () => {
    await press(page, "Open the example");
    await expect(title(page)).toHaveText("First film");
    await expect(saved(page)).toHaveText("Saved");
    await expect(button(page, "Undo")).toBeDisabled();
    await list(page);
    await expect(rows(page, "Open now")).toContainText("First film");
  };
  await start(page);
  await expect(title(page)).toHaveText("First film");
  await expect(saved(page)).toHaveText("Saved");
  for (let n = 1; n <= 10; n++) {
    // It is still open, or another one is, or the page is a new one.
    if (n % 3 === 0) await press(page, "New: 3D");
    if (n % 3 === 0) await expect(title(page)).toHaveText(`Untitled ${n / 3}`);
    if (n === 10) await page.reload();
    await again();
    await expect(example).toHaveCount(1);
  }
  const folders = Object.keys(await disk(page)).map((path) => path.split("/")[1]);
  expect(new Set(folders).size).toBe(1 + 4);

  const changed = (await example.getAttribute("data-project")) ?? "";
  const first = await entity(page).innerText();
  await rename(page, "Mine");
  await expect(saved(page)).toHaveText("Saved");
  await again();
  await expect(entity(page)).toHaveText(first);
  await expect(example).toHaveCount(2);
  const left = filesOf(await disk(page), changed);
  // To be given away does not make it new again.
  await row(page, changed).getByRole("button").click();
  await expect(entity(page)).toContainText("Mine (");
  const coming = page.waitForEvent("download");
  await press(page, "Download the project");
  await (await coming).saveAs(info.outputPath("mine.zip"));
  await expect(saved(page)).toHaveText("Saved");
  await again();
  await expect(entity(page)).toHaveText(first);
  await expect(example).toHaveCount(2);
  expect(filesOf(await disk(page), changed)).toEqual(left);
});

test("one that is open in another tab is left alone", async ({ page }) => {
  // Two pages draw at once, and the list is read twenty times.
  test.setTimeout(120_000);
  await start(page);
  await make(page, "Untitled 1");
  await expect(saved(page)).toHaveText("Saved");
  const other = await page.context().newPage();
  await start(other);
  await openShots(other);
  await rename(other, "First");
  await expect(saved(other)).toHaveText("Saved");
  for (const [here, name] of [
    [page, "Two shots"],
    [other, "Untitled 1"],
  ] as const) {
    await list(here);
    await expect(rows(here, name)).toContainText("Open in another tab");
    await expect(rows(here, name).getByRole("button")).toHaveCount(0);
    await expect(rows(here, "Open now")).toHaveCount(1);
    const said = await call(here, "project.openEarlier", { project: await idOf(here, name) });
    expect(said).toBe("it is open in another tab");
  }

  // To read the list while the other one writes breaks nothing there.
  const states = await saved(other).evaluateHandle((saved) => {
    const states = new Set<string | undefined>();
    const look = () => states.add(saved.dataset.saved);
    new MutationObserver(look).observe(saved, { attributeFilter: ["data-saved"] });
    return states;
  });
  let reads = 0;
  const reading = (async () => {
    for (; reads < 20; reads++) {
      const { all } = JSON.parse(await call(page, "project.list"));
      expect(all.map(({ why }: Project) => why)).toEqual(all.map(() => ""));
    }
  })();
  for (let n = 0; reads < 20; n++) await rename(other, `Name ${n}`);
  await reading;
  await expect(saved(other)).toHaveText("Saved");
  expect((await states.evaluate((all) => [...all])).sort()).toEqual(["saved", "saving"]);

  const name = await entity(other).innerText();
  await other.close();
  await list(page);
  await goTo(page, "Two shots");
  await expect(entity(page)).toHaveText(name);
});

test("what is not saved asks before another one opens", async ({ page }) => {
  await inSaver(
    page,
    `const files=FileSystemSyncAccessHandle.prototype;const {flush}=files;
    files.flush=function(){if(self.bad)throw new Error("no");flush.call(this)};`,
  );
  const bad = (bad: boolean) =>
    worker(page, "saver").evaluate((bad) => Object.assign(self, { bad }), bad);
  await start(page);
  for (const name of ["Untitled 1", "Untitled 2"]) await make(page, name);
  await list(page);
  await bad(true);
  await rename(page, "Second");
  await expect(saved(page)).toHaveText("Could not save: no");
  await openIt(page, "Untitled 1").click();
  await expect.poll(() => asked).toEqual([expect.stringContaining("is not saved")]);
  await expect(title(page)).toHaveText("Untitled 2");
  await expect.poll(() => taken(page)).toEqual([await idOf(page, "Untitled 2")]);
  await bad(false);
  await rename(page, "Third");
  await expect(saved(page)).toHaveText("Saved");
  await goTo(page, "Untitled 1");
  await goTo(page, "Untitled 2");
  await expect(entity(page)).toHaveText("Third (background)");
  await expect(steps(page)).toHaveCount(4);

  await bad(true);
  await rename(page, "Lost");
  await expect(saved(page)).toHaveText("Could not save: no");
  answer = "accept";
  await openIt(page, "Untitled 1").click();
  await expect(title(page)).toHaveText("Untitled 1");
  await expect(entity(page)).toHaveText("Untitled 1 first (background)");
  expect(asked).toHaveLength(2);
});

test("the list is read once at a time, and says how it is in the end", async ({ page }) => {
  await inSaver(
    page,
    `self.lists=[0,0];let now=0;const {getFile}=FileSystemFileHandle.prototype;
    FileSystemFileHandle.prototype.getFile=async function(){
      if(now)await new Promise((later)=>setTimeout(later,300));return getFile.call(this)};
    self.addEventListener("message",({data})=>{if(data.do!=="list")return;
      self.lists=[self.lists[0]+1,Math.max(self.lists[1],++now)]});
    const {postMessage}=self;
    self.postMessage=(says)=>{if(says.list)now--;postMessage.call(self,says)};`,
  );
  await start(page);
  await make(page, "Untitled 1");
  await list(page);
  const id = await idOf(page, "Open now");
  for (let n = 1; n <= 6; n++) {
    await rename(page, "long".repeat(100 * n));
    await expect(saved(page)).toHaveText("Saved");
    await page.waitForTimeout(250);
  }
  await expect(async () => {
    const size = (sizeOf(await disk(page), id) / 1000).toFixed(1);
    await expect(row(page, id)).toContainText(` ${size} KB `, { timeout: 1 });
  }).toPass({ timeout: 10_000 });
  const [all, atOnce] = await worker(page, "saver").evaluate(() => Reflect.get(self, "lists"));
  expect(all).toBeGreaterThan(2);
  expect(atOnce).toBe(1);
});

test("an earlier project is found by its name, in either language", async ({ page }) => {
  await start(page);
  for (const name of ["Untitled 1", "Untitled 2", "Untitled 3"]) await make(page, name);
  await expect(saved(page)).toHaveText("Saved");
  for (const [words, name, other] of [
    ["앞 작품", "Untitled 1", "Untitled 3"],
    ["earlier", "Untitled 3", "Untitled 1"],
  ] as const) {
    await page.keyboard.press("ControlOrMeta+k");
    const dialog = page.getByRole("dialog");
    await dialog.locator("input").fill(words);
    await dialog.getByRole("option", { name: "Open an earlier project" }).click();
    // Not the one that is open.
    await expect(dialog.getByRole("option")).toHaveCount(2);
    await expect(dialog.getByRole("option", { name: other })).toHaveCount(0);
    await dialog.locator("input").fill(name);
    await page.keyboard.press("Enter");
    await expect(title(page)).toHaveText(name);
    await expect(saved(page)).toHaveText("Saved");
  }
});

test("a page that is closed while it saves a project for the first time leaves none", async ({
  page,
}) => {
  await inSaver(
    page,
    `const files=FileSystemFileHandle.prototype;const {createSyncAccessHandle}=files;
    files.createSyncAccessHandle=function(){
      if(self.stuck===this.name)return new Promise(()=>{});return createSyncAccessHandle.call(this)};`,
  );
  answer = "accept";
  await start(page);
  await make(page, "Untitled 1");
  await expect(saved(page)).toHaveText("Saved");
  const before = Object.keys(await disk(page)).filter((path) => path.startsWith("projects/"));
  const mine = before[0]?.split("/")[1] ?? "";
  // The first part is the journal, and project.json comes after all others.
  for (const stuck of ["2", "3", "5"]) {
    await worker(page, "saver").evaluate((stuck) => Object.assign(self, { stuck }), stuck);
    await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
    const others = async () =>
      Object.keys(await disk(page)).filter(
        (path) => /^projects/.test(path) && !path.includes(mine),
      );
    await expect(async () => {
      const there = await others();
      expect(there.some((path) => path.endsWith(`/parts/${stuck}`))).toBe(true);
      expect(there.some((path) => path.includes("/table."))).toBe(true);
    }).toPass({ timeout: 10_000 });
    await page.reload();
    await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
    await expect(title(page)).toHaveText("Untitled 1");
    await expect(async () => expect(await others()).toEqual([])).toPass({ timeout: 10_000 });
    await list(page);
    await expect(rows(page)).toHaveCount(1);
    await page.keyboard.press("Escape");
  }
});

test("a page that is closed while it brings a project leaves nothing in the list", async ({
  page,
}, info) => {
  await inSaver(
    page,
    `const files=FileSystemFileHandle.prototype;const {createSyncAccessHandle}=files;
    files.createSyncAccessHandle=function(){
      if(self.stuck&&this.name==="2")return new Promise(()=>{});return createSyncAccessHandle.call(this)};
    self.order=[];const folders=FileSystemDirectoryHandle.prototype;const {keys}=folders;
    folders.keys=function(){if(this.name==="projects")order.push("looks");return keys.call(this)};
    const ports=MessagePort.prototype;const {postMessage}=ports;
    ports.postMessage=function(told,...more){
      if(told?.kept)order.push("reads");return postMessage.call(this,told,...more)};
    // Somebody writes to this one after it was looked at, and right before it is locked.
    const locks=LockManager.prototype;const {request}=locks;
    locks.request=async function(name,...more){
      for(const side of name==="kino:br_0late"?"ab":""){
        let at=await navigator.storage.getDirectory();
        for(const one of ["kino","projects","br_0late"])at=await at.getDirectoryHandle(one);
        const file=await at.getFileHandle("table."+side,{create:true});
        const writer=await file.createWritable();await writer.write("half");await writer.close()}
      return request.call(this,name,...more)};`,
  );
  await start(page);
  const folder = info.outputPath("project");
  cpSync("tests/projects/two-shots", folder, { recursive: true });
  const bricks = readFileSync("tests/pictures/bricks-color.png");
  for (const [entity, more] of [
    ["en_01kdvdna05e008000000000005", "one"],
    ["en_01kdvdna06e008000000000006", "two"],
  ] as const) {
    wears(folder, entity, `${more}.png`, Buffer.concat([bricks, Buffer.from(more)]));
  }
  // The second picture never gets in.
  await worker(page, "saver").evaluate(() => Object.assign(self, { stuck: true }));
  await page.getByLabel("Open a project folder").setInputFiles(folder);
  let left = "";
  const there = async (page: Page, id: string) =>
    Object.keys(await disk(page)).filter((path) => path.startsWith(`projects/${id}/`));
  await expect(async () => {
    const table = Object.keys(await disk(page)).find((path) => path.endsWith("table.a"));
    left = table?.split("/")[1] ?? "";
    expect(left).toMatch(/^br_/);
    // The first picture, and the place for the second.
    expect(await there(page, left)).toHaveLength(3);
  }).toPass({ timeout: 10_000 });
  const begun = await there(page, left);

  // Another tab does not say anything about it, and leaves it alone.
  const other = await page.context().newPage();
  await start(other);
  await make(other, "Untitled 1");
  await list(other);
  await expect(rows(other, "Open now")).toHaveCount(1);
  await expect(rows(other, "Cannot be opened")).toHaveCount(0);
  await expect(rows(other, "No name")).toHaveCount(0);
  await expect(saved(other)).toHaveText("Saved");
  const orderOf = () => worker(other, "saver").evaluate(() => Reflect.get(self, "order"));
  expect((await orderOf()).slice(0, 2)).toEqual(["reads", "looks"]);
  expect(await there(other, left)).toEqual(begun);

  // It is gone as soon as nobody works on it and somebody opens a page. What somebody else has put
  // there stays, and so does a project that is damaged: it can still be downloaded.
  await page.close();
  const others = ["mine/table.a", "br_0torn/table.a", "br_0torn/table.b", "br_0late/parts/1"];
  await write(
    other,
    others.map((path) => [`projects/${path}`, "half"]),
  );
  await other.reload();
  await expect(other.locator("main")).toHaveAttribute("data-state", "ready");
  await expect(async () => {
    // To read them fails while they are taken away.
    expect(await there(other, left)).toEqual([]);
  }).toPass({ timeout: 10_000 });
  // The project of the last visit did not wait for that.
  expect(await orderOf()).toEqual(["reads", "looks"]);
  await list(other);
  await expect(rows(other)).toHaveCount(3);
  await expect(rows(other, "Cannot be opened: it is damaged")).toHaveCount(2);
  const now = Object.keys(await disk(other)).map((path) => path.replace("projects/", ""));
  expect(now).toEqual(expect.arrayContaining([...others, "br_0late/table.a"]));
});
