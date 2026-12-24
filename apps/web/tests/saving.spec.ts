import { expect, type Page, test } from "@playwright/test";
import { said } from "./again.ts";

/** What the entities are called. Beside each name is a button that puts it into the scene. */
const ENTITIES = '[aria-label="Entities"] [aria-pressed]';

/** Whoever opens a folder gets one that only the browser has. It is empty the first time. */
async function chooses(page: Page, name: string) {
  await page.addInitScript((name) => {
    const choose = async () => {
      const root = await navigator.storage.getDirectory();
      return root.getDirectoryHandle(name, { create: true });
    };
    Object.assign(window, { showDirectoryPicker: choose });
  }, name);
}

async function openFolder(page: Page) {
  await chooses(page, "project");
  await page.goto("/");
  await page.getByRole("button", { name: "Open a folder" }).click();
  await expect(page.locator("[data-in=project]")).toHaveText("Saved");
}

/** One of the two workers: the engine, or the one that saves. */
function worker(page: Page, is: "worker" | "saver") {
  const found = page.workers().find((worker) => worker.url().includes(`/${is}-`));
  if (!found) throw new Error(`there is no ${is}`);
  return found;
}

test("what is done in a folder is saved, or it says why not", async ({ page }) => {
  const list = (name: string) => page.getByRole("list", { name }).getByRole("listitem");
  const saved = page.locator("[data-saved]");
  const rename = async (name: string) => {
    await page.getByLabel("Name").fill(name);
    await page.getByLabel("Name").press("Enter");
    await expect(page.locator(ENTITIES)).toHaveText([`${name} (prop)`]);
  };

  // No button makes an entity yet, so the first command goes straight to the engine.
  await openFolder(page);
  await expect(page.getByRole("status")).toHaveText("Untitled");
  await expect(page.locator(ENTITIES)).toHaveCount(0);
  const states = await said(saved, "data-saved");
  await worker(page, "worker").evaluate(() => {
    const args = {
      id: "en_01kdvdna05e008000000000005",
      name: "Box",
      kind: "shape",
      body: { shape: "box" },
    };
    const command = JSON.stringify({ name: "entity.create", by: "pe_me", args });
    self.dispatchEvent(new MessageEvent("message", { data: { do: "run", command } }));
  });
  await expect.poll(async () => (await states()).slice(0, 2)).toEqual(["saving", "saved"]);
  await expect(saved).toHaveText("Saved");

  await openFolder(page);
  await expect(list("History")).toHaveCount(2);
  await page.locator(ENTITIES).click();
  await rename("Crate");
  await expect(saved).toHaveText("Saved");

  // A slow disk, and then one that is full.
  const saver = worker(page, "saver");
  await saver.evaluate(() => {
    const files = FileSystemFileHandle.prototype;
    const right = files.createWritable;
    const how = { right, wait: 500, full: false };
    Object.assign(self, { how });
    files.createWritable = async function (options) {
      await new Promise((done) => setTimeout(done, how.wait));
      if (how.full) throw new Error("the disk is full");
      return right.call(this, options);
    };
  });
  const slowly = await said(saved, "data-saved");
  await rename("Slow");
  await expect.poll(async () => (await slowly()).slice(0, 2)).toEqual(["saving", "saved"]);
  await expect(saved).toHaveText("Saved");
  const make = (how: object) =>
    saver.evaluate((how) => Object.assign(Reflect.get(self, "how"), how), how);
  await make({ wait: 0, full: true });
  await rename("Full");
  await expect(saved).toHaveText("Could not save: the disk is full");
  await make({ full: false });
  await rename("Last");
  await expect(saved).toHaveText("Saved");

  await openFolder(page);
  await expect(page.locator(ENTITIES)).toHaveText(["Last (prop)"]);
  await expect(list("History")).toHaveCount(6);
  const undo = page.getByRole("button", { name: "Undo", exact: true });
  await undo.click();
  await expect(page.locator(ENTITIES)).toHaveText(["Full (prop)"]);
  await expect(saved).toHaveText("Saved");
});

test("where nothing can be saved, a project moves into a folder and is only lost on purpose", async ({
  page,
}) => {
  const list = (name: string) => page.getByRole("list", { name }).getByRole("listitem");
  const saved = page.locator("[data-saved]");
  const notSaved = /^Not saved: this browser does not let this page keep anything \(.+\)\.$/;
  const first = page.locator(ENTITIES).first();
  const undo = page.getByRole("button", { name: "Undo", exact: true });
  const asked: string[] = [];
  let answer = false;
  page.on("dialog", (dialog) => {
    asked.push(dialog.message());
    return answer ? dialog.accept() : dialog.dismiss();
  });
  const open = () => page.getByRole("button", { name: "Open a folder" }).click();
  const read = async () => {
    const choose = page.getByLabel("Open a project folder");
    await expect(choose).toBeEnabled();
    await choose.setInputFiles("tests/projects/two-shots");
  };
  const rename = async (name: string) => {
    await first.click();
    await page.getByLabel("Name").fill(name);
    await page.getByLabel("Name").press("Enter");
    await expect(first).toHaveText(`${name} (background)`);
  };

  await chooses(page, "mine");
  await page.route(/\/saver-.*\.js$/, async (route) => {
    const none = "navigator.storage.getDirectory=()=>Promise.reject(new Error('no'));";
    const response = await route.fetch();
    await route.fulfill({ response, body: `${none}\n${await response.text()}` });
  });
  await page.goto("/");
  await expect(saved).toHaveText(notSaved);
  await read();
  await expect(first).toHaveText("Floor (background)");
  await rename("An hour of work");
  await expect(saved).toHaveText(notSaved);
  await open();
  await expect(saved).toHaveText("Saved");
  await expect(first).toHaveText("An hour of work (background)");
  await undo.click();
  await expect(first).toHaveText("Floor (background)");
  await page.getByRole("button", { name: "Redo", exact: true }).click();
  await expect(first).toHaveText("An hour of work (background)");
  await expect(saved).toHaveText("Saved");

  // All of it is really there.
  await page.goto("/");
  await open();
  await expect(page.getByRole("status")).toHaveText("Two shots");
  await expect(page.locator(ENTITIES)).toHaveCount(5);
  await expect(page.locator("[data-shot]")).toHaveCount(2);
  await expect(first).toHaveText("An hour of work (background)");
  await expect(list("History")).toHaveCount(2);
  await expect(undo).toBeEnabled();

  // What is saved can be left without a word, and so can what nobody touched.
  await read();
  await expect(first).toHaveText("Floor (background)");
  await open();
  await expect(first).toHaveText("An hour of work (background)");
  await read();
  await expect(saved).toHaveText(notSaved);
  expect(asked).toEqual([]);

  // In both ways to open a project, nothing goes before somebody said so.
  await rename("Another hour");
  for (const way of [open, read]) {
    asked.length = 0;
    await way();
    await expect.poll(() => asked).toHaveLength(1);
    expect(asked[0]).toContain("is not saved, and opening this project loses it");
    await expect(undo).toBeEnabled();
    await expect(first).toHaveText("Another hour (background)");
    await expect(saved).toHaveText(notSaved);
  }
  answer = true;
  await open();
  await expect(first).toHaveText("An hour of work (background)");
  await expect(saved).toHaveText("Saved");
});

test("a new project can still get a set after it moved into a folder", async ({ page }) => {
  await chooses(page, "new");
  await page.goto("/");
  await page.getByRole("button", { name: "New: 3D" }).click();
  const choose = page.getByRole("group", { name: "Choose a set" });
  await expect(choose).toBeVisible();
  await page.getByRole("button", { name: "Open a folder" }).click();
  await expect(page.locator("[data-in=new]")).toHaveText("Saved");
  // It is the same when the project is opened another day.
  await page.reload();
  await expect(choose).toHaveCount(0);
  await page.getByRole("button", { name: "Open a folder" }).click();
  await expect(page.locator("[data-in=new]")).toHaveText("Saved");
  await expect(page.getByRole("status")).toHaveText("Untitled 1");
  await choose.getByRole("button", { name: "Blocks" }).click();
  await expect(page.getByRole("list", { name: "Entities" }).getByRole("listitem")).toHaveCount(10);
  await expect(page.locator("[data-saved]")).toHaveText("Saved");
});

test("a browser that cannot write to a folder does not promise to", async ({ page }) => {
  await page.addInitScript(() => Object.assign(window, { showDirectoryPicker: undefined }));
  await page.route(/\/saver-.*\.js$/, async (route) => {
    const none = "navigator.storage.getDirectory=()=>Promise.reject(new Error('no'));";
    const response = await route.fetch();
    await route.fulfill({ response, body: `${none}\n${await response.text()}` });
  });
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await expect(page.locator("[data-saved]")).toHaveText(
    "Not saved: this browser does not let this page keep anything (no).",
  );
  await expect(page.locator("[data-notice=none]")).not.toContainText("folder");
  await expect(page.getByRole("button", { name: "Open a folder" })).toHaveCount(0);
  await page.locator('[data-do="all.show"]').click();
  await page.getByLabel("Command", { exact: true }).selectOption("project.keepInBrowser");
  await page.getByRole("button", { name: "Do", exact: true }).click();
  await expect(page.getByLabel("Answer")).toContainText("this browser cannot keep projects");
});
