import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { said } from "./help/again.ts";
import { call } from "./help/kept.ts";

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
  await expect(saved).toHaveText("Saved", { timeout: 15_000 });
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

/** Changes files in a folder like another program: a new text, or nothing for one that goes. */
const outside = (page: Page, name: string, all: [path: string, text: string | null][]) =>
  page.evaluate(
    async ([name, all]) => {
      const root = await navigator.storage.getDirectory();
      const top = await root.getDirectoryHandle(name, { create: true });
      for (const [path, text] of all) {
        const [file = "", ...folders] = path.split("/").reverse();
        let folder = top;
        for (const one of folders.reverse()) {
          folder = await folder.getDirectoryHandle(one, { create: true });
        }
        if (text === null) {
          await folder.removeEntry(file);
          continue;
        }
        const writer = await (await folder.getFileHandle(file, { create: true })).createWritable();
        await writer.write(text);
        await writer.close();
      }
    },
    [name, all] as const,
  );

/** Every file in there, by its path. */
const inFolder = (page: Page, name: string): Promise<Record<string, string>> =>
  page.evaluate(async (name) => {
    const all: Record<string, string> = {};
    const walk = async (folder: FileSystemDirectoryHandle, inside: string) => {
      for await (const [name, one] of folder.entries()) {
        if (one instanceof FileSystemFileHandle) {
          all[inside + name] = await (await one.getFile()).text();
        } else await walk(one as FileSystemDirectoryHandle, `${inside}${name}/`);
      }
    };
    const folder = await (await navigator.storage.getDirectory()).getDirectoryHandle(name);
    // While the project is saved, a file can go or become another one after it was listed. Then
    // all is read again.
    const gone = ["NotFoundError", "NotReadableError"];
    for (let left = 5; ; left--) {
      try {
        await walk(folder, "");
        return all;
      } catch (error) {
        if (!left || !gone.includes((error as Error).name)) throw error;
        for (const path in all) delete all[path];
      }
    }
  }, name);

const records = (all: Record<string, string>) =>
  Object.fromEntries(Object.entries(all).filter(([path]) => !path.startsWith(".")));

/** The engine wrote the files, or tried to, and all of that is done. */
async function settles(page: Page) {
  await page.waitForTimeout(3000);
  await expect(page.locator("[data-saved]")).not.toHaveText("Saving…");
}

const BOX = "en_01kdvdna05e008000000000005";

/** A page that can open folders with the same project in them, each with another name. */
async function withFolders(page: Page) {
  const from = "tests/projects/two-shots";
  const paths = readdirSync(from, { recursive: true, withFileTypes: true })
    .filter((one) => one.isFile())
    .map((one) => join(one.parentPath, one.name).slice(from.length + 1));
  const shots = paths.map((path): [string, string] => [
    path.replaceAll("\\", "/"),
    readFileSync(join(from, path), "utf8"),
  ]);
  await page.addInitScript(() => {
    const choose = async () => {
      const root = await navigator.storage.getDirectory();
      return root.getDirectoryHandle(Reflect.get(window, "folder"));
    };
    Object.assign(window, { showDirectoryPicker: choose });
  });
  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  return async (folder: string) => {
    await outside(page, folder, shots);
    await page.evaluate((folder) => Object.assign(window, { folder }), folder);
    await page.getByRole("button", { name: "Open a folder" }).click();
    await expect(page.locator(`[data-in=${folder}]`)).toHaveText("Saved");
  };
}

test("what another program did in the folder is never overwritten", async ({ page }) => {
  // Once in a while CI does it a hundred times.
  const share = Number(process.env.KINO_KILLS ?? 20) / 200;
  const count = Math.max(10, Math.ceil(100 * share));
  test.setTimeout(60_000 + count * 15_000);
  const saved = page.locator("[data-saved]");
  const box = BOX;
  const open = await withFolders(page);
  const rename = (entity: string, name: string) => call(page, "entity.rename", { entity, name });
  const found: Record<string, number> = {};
  for (let n = 0; n < count; n++) {
    const folder = `folder${n}`;
    await open(folder);
    // As long as nobody else does anything there, nothing is in the way.
    expect(await rename(box, `Ours ${n}`)).toBe("Done: 1 changed");
    const path = `entities/${box}.json`;
    await expect
      .poll(async () => (await inFolder(page, folder))[path], { timeout: 10_000 })
      .toContain(`Ours ${n}`);
    await expect(saved).toHaveText("Saved");

    const before = await inFolder(page, folder);
    const id = `en_01kdvdna05e0080000${String(1000 + n).padStart(8, "0")}`;
    const where = n % 10 < 5 ? "same" : n % 10 < 9 ? "several" : "journal";
    const how = (["changed", "as long", "new", "gone"] as const)[(n + Math.floor(n / 10)) % 4];
    const text = before[path] ?? "";
    let theirs: [string, string | null] = [path, text.replace(`Ours ${n}`, `Another name ${n}`)];
    if (how === "as long") theirs = [path, text.replace(`Ours ${n}`, `Them ${n}`)];
    if (how === "new") theirs = [`entities/${id}.json`, text.replace(box, id)];
    if (how === "gone") theirs = [path, null];
    const journal = ".history/journal";
    if (where === "journal") theirs = [journal, `${before[journal]}another line\n`];
    expect(theirs[1]).not.toBe(before[theirs[0]] ?? "");
    await outside(page, folder, [theirs]);

    const args = { id, name: `Mine ${n}`, kind: "shape", body: { shape: "box" } };
    const isNew = how === "new" && where !== "journal";
    if (isNew) expect(await call(page, "entity.create", args)).toBe("Done: 1 changed");
    else expect(await rename(box, `Mine ${n}`)).toBe("Done: 1 changed");
    if (where === "several") {
      expect(await call(page, "project.rename", { name: `Mine too ${n}` })).toContain("Done");
      if (!isNew) expect(await call(page, "entity.create", args)).toBe("Done: 1 changed");
    }
    const why =
      where === "journal"
        ? "another program wrote to this folder"
        : `files in the folder changed outside: ${theirs[0]}`;
    await expect(saved).toHaveText(`Could not save: ${why}`, { timeout: 10_000 });
    const after = await inFolder(page, folder);
    const expected = { ...before, ...(theirs[1] === null ? {} : { [theirs[0]]: theirs[1] }) };
    if (theirs[1] === null) delete expected[theirs[0]];
    expect(records(after)).toEqual(records(expected));
    if (where === "journal") expect(after[journal]).toBe(theirs[1]);
    if (n % 3 === 0) {
      // Another engine has what was done here too, and writes no more than the one before.
      await call(page, "engine.restart");
      await expect(page.getByText(`Mine ${n} (`).first()).toBeAttached();
      expect(await rename(box, `Mine ${n} again`)).toBe("Done: 1 changed");
      await settles(page);
      await expect(saved).toHaveText(`Could not save: ${why}`);
      expect(records(await inFolder(page, folder))).toEqual(records(expected));
      expect(await rename(box, `Mine ${n}`)).toBe("Done: 1 changed");
    }
    // What was done here goes on in the browser.
    await page.getByRole("button", { name: "Keep it in this browser" }).first().click();
    await expect(page.locator("[data-in='']")).toHaveText("Saved");
    await expect(page.getByText(`Mine ${n} (`).first()).toBeAttached();
    expect(records(await inFolder(page, folder))).toEqual(records(expected));
    found[`${where} ${how}`] = (found[`${where} ${how}`] ?? 0) + 1;
  }
  console.log(`${count} of ${count} were noticed`, JSON.stringify(found));
});

test("a file that changed while it could not be written is not overwritten either", async ({
  page,
}) => {
  test.setTimeout(90_000);
  const saved = page.locator("[data-saved]");
  const open = await withFolders(page);
  const path = `entities/${BOX}.json`;
  const holds = (held: boolean) =>
    worker(page, "saver").evaluate((held) => Object.assign(self, { held }), held);
  await worker(page, "saver").evaluate((name) => {
    const { createWritable } = FileSystemFileHandle.prototype;
    FileSystemFileHandle.prototype.createWritable = function (how) {
      if (!Reflect.get(self, "held") || this.name !== name) return createWritable.call(this, how);
      throw new DOMException("another program has it", "NoModificationAllowedError");
    };
  }, `${BOX}.json`);
  for (const [folder, theirs, restarts] of [
    ["mine", false, false],
    ["restarted", false, true],
    ["theirs", true, false],
    ["both", true, true],
  ] as const) {
    await open(folder);
    await holds(true);
    // Another file of the same time is there already when this one fails.
    expect(await call(page, "project.rename", { name: `Name of ${folder}` })).toContain("Done");
    const ours = `Ours in ${folder}`;
    const args = { entity: BOX, name: ours };
    expect(await call(page, "entity.rename", args)).toBe("Done: 1 changed");
    await expect(saved).toHaveText("Could not save: another program has it", { timeout: 10_000 });
    const text = (await inFolder(page, folder))[path] ?? "";
    expect(text).not.toContain(ours);
    const other = text.replace(/"name": *"[^"]*"/, '"name":"Theirs"');
    expect(other).not.toBe(text);
    if (theirs) await outside(page, folder, [[path, other]]);
    await holds(false);
    if (restarts) await call(page, "engine.restart");
    await expect(page.getByText(`${ours} (`).first()).toBeAttached();
    expect(await call(page, "project.rename", { name: "Later" })).toContain("Done");
    await settles(page);
    const now = (await inFolder(page, folder))[path];
    if (!theirs) {
      await expect(saved).toHaveText("Saved");
      expect(now).toContain(ours);
      continue;
    }
    await expect(saved).toHaveText(`Could not save: files in the folder changed outside: ${path}`);
    expect(now).toBe(other);
    await page.getByRole("button", { name: "Keep it in this browser" }).first().click();
    await expect(page.locator("[data-in='']")).toHaveText("Saved");
    await expect(page.getByText(`${ours} (`).first()).toBeAttached();
  }
});
