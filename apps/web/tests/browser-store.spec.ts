import { execFileSync } from "node:child_process";
import { cpSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { test as base, chromium, expect, type Page } from "@playwright/test";
import { again, said } from "./help/again.ts";
import { flushed, flushSlowly, inSaver, worker } from "./help/saver.ts";

/** How often the page is killed while it saves. Once in a while CI does it more often. */
const KILLS = Number(process.env.KINO_KILLS ?? 20);
const TWO_SHOTS = "tests/projects/two-shots";

/** A browser with a folder of its own, so that a new page finds what another one left. */
const test = base.extend({
  context: async ({ launchOptions, channel, baseURL }, use, info) => {
    const how = { ...launchOptions, ...(channel && { channel }), ...(baseURL && { baseURL }) };
    const context = await chromium.launchPersistentContext(info.outputPath("browser"), how);
    await context.addInitScript(() => localStorage.setItem("kopfkino.example", "seen"));
    await use(context);
    await context.close();
  },
});

const saved = (page: Page) => page.locator("[data-saved]");
const notice = (page: Page, of: string) => page.locator(`[data-notice="${of}"]`);
const entity = (page: Page) =>
  page.getByRole("list", { name: "Entities" }).locator("[aria-pressed]").nth(1);
const steps = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const undo = (page: Page) => page.getByRole("button", { name: "Undo", exact: true });
const main = (page: Page) => page.locator("main");

/**
 * Folders that only the browser has. What is in the one called "bad" cannot be written while
 * `self.bad` is set, and otherwise takes `self.slow` milliseconds. "shut" cannot even be read.
 */
async function folders(page: Page) {
  const bad = `const right=FileSystemFileHandle.prototype.createWritable;
    FileSystemFileHandle.prototype.createWritable=async function(how){
      const root=await navigator.storage.getDirectory();
      const bad=await root.getDirectoryHandle("bad",{create:true});
      if(await bad.resolve(this)){
        await new Promise((done)=>setTimeout(done,self.slow??0));
        if(self.bad)throw new Error("it is locked")}
      return right.call(this,how)};
    const folders=FileSystemDirectoryHandle.prototype;const {entries}=folders;
    folders.entries=function(){
      if(this.name==="shut")throw new DOMException("nobody may read it","NotAllowedError");
      return entries.call(this)};`;
  await inSaver(page, bad);
  await page.context().addInitScript(() => {
    const choose = async () => {
      const root = await navigator.storage.getDirectory();
      return root.getDirectoryHandle(Reflect.get(window, "folder"), { create: true });
    };
    Object.assign(window, { showDirectoryPicker: choose });
  });
}

async function choose(page: Page, folder: string) {
  await page.evaluate((folder) => Object.assign(window, { folder }), folder);
  await page.getByRole("button", { name: "Open a folder" }).click();
}

async function ready(page: Page) {
  await page.goto("/");
  await expect(main(page)).toHaveAttribute("data-state", "ready");
}

/** The page as somebody finds it who had a project with two shots open. */
async function begin(page: Page) {
  await ready(page);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(saved(page)).toHaveText("Saved");
  await read(page);
  await expect(entity(page)).toHaveText("Box (prop)");
}

const read = (page: Page) => page.getByLabel("Open a project folder").setInputFiles(TWO_SHOTS);

async function rename(page: Page, name: string) {
  await entity(page).click();
  await page.getByLabel("Name").fill(name);
  await page.getByLabel("Name").press("Enter");
  await expect(entity(page)).toHaveText(`${name} (prop)`);
}

/** Gives the project as the files that somebody gets who downloads it. */
async function download(page: Page, folder: string): Promise<Map<string, string>> {
  const coming = page.waitForEvent("download");
  await page.locator('[data-do="project.download"]').first().click();
  const file = await coming;
  expect(file.suggestedFilename()).toBe("Two shots.zip");
  await file.saveAs(`${folder}.zip`);
  execFileSync("unzip", ["-t", `${folder}.zip`]);
  execFileSync("unzip", ["-q", `${folder}.zip`, "-d", folder]);
  return filesIn(folder);
}

function filesIn(folder: string): Map<string, string> {
  const all = readdirSync(folder, { recursive: true, withFileTypes: true });
  const files = all.filter((one) => one.isFile()).map((one) => join(one.parentPath, one.name));
  return new Map(files.sort().map((it) => [it.slice(folder.length + 1), readFileSync(it, "hex")]));
}

/** Does this, and waits for what comes two seconds after the journal: the files are saved too. */
async function filesFollow(page: Page, does: () => Promise<unknown>) {
  const states = await said(saved(page), "data-saved");
  await does();
  const times = async () => (await states()).filter((state) => state === "saved").length;
  await expect.poll(times, { timeout: 10_000 }).toBeGreaterThan(1);
}

/** Another page, as when somebody comes back later. */
async function comeBack(page: Page): Promise<Page> {
  const next = await page.context().newPage();
  await page.close();
  await ready(next);
  return next;
}

/** Says what it was that never came, instead of waiting until the test is out of time. */
async function within<T>(ms: number, what: string, coming: Promise<T>): Promise<T> {
  let timer: NodeJS.Timeout | undefined;
  const late = new Promise<never>((_, no) => {
    timer = setTimeout(() => no(new Error(`${what} takes more than ${ms} ms`)), ms);
  });
  return Promise.race([coming, late]).finally(() => clearTimeout(timer));
}

/** Tells the test, whenever it says that all is saved, which number the name has then. */
async function watch(page: Page, tell: (n: number, when: number) => void) {
  await page.exposeFunction("tell", tell);
  await page.evaluate(() => {
    const look = () => {
      if (document.querySelector("[data-saved=saved]") === null) return;
      const [, n] = /n(\d+)x* \(/.exec(document.querySelector("main")?.textContent ?? "") ?? [];
      const now = performance.timeOrigin + performance.now();
      if (n) (window as unknown as { tell: typeof tell }).tell(Number(n), now);
    };
    new MutationObserver(look).observe(document, {
      attributes: true,
      characterData: true,
      childList: true,
      subtree: true,
    });
  });
}

/** Without the field for the name nothing would be typed, and nothing could be lost. */
async function field(page: Page) {
  await entity(page).click();
  await expect(page.getByLabel("Name")).toBeVisible();
}

/** Changes the name as fast as the engine answers, `count` times: n1, n2, n3 and so on. */
async function hurry(page: Page, from: number, count: number, wait = 0) {
  await field(page);
  await page.evaluate(
    async ([from, count, wait]) => {
      const value = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value");
      const input = document.querySelector<HTMLInputElement>("[aria-label=Name]");
      for (let n = from; input && n < from + count; n++) {
        value?.set?.call(input, `n${n}`);
        input.dispatchEvent(new Event("input", { bubbles: true }));
        await new Promise((later) => setTimeout(later));
        input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
        while (!document.querySelector("main")?.textContent?.includes(`n${n} (`)) {
          await new Promise((later) => setTimeout(later));
        }
        await new Promise((later) => setTimeout(later, wait));
      }
    },
    [from, count, wait] as const,
  );
}

/** Ends every page of this test at once, the way the system does it. */
function killPages() {
  const all = execFileSync("ps", ["-eo", "pid=,ppid=,args="], { encoding: "utf8" });
  const rows = all.split("\n").map((row) => row.trim().split(/ +/));
  const ours = new Set([String(process.pid)]);
  for (let size = 0; size < ours.size; ) {
    size = ours.size;
    for (const [pid = "", parent = ""] of rows) if (ours.has(parent)) ours.add(pid);
  }
  const pages = rows.filter(([pid = ""]) => ours.has(pid));
  const killed = pages.filter((row) => row.includes("--type=renderer"));
  for (const [pid] of killed) process.kill(Number(pid), "SIGKILL");
  expect(killed.length).toBeGreaterThan(0);
}

test("a page that is killed loses nothing that was called saved", async ({ page: first }) => {
  test.skip(process.platform === "win32", "there is no ps to find the pages with");
  test.setTimeout(60_000 + KILLS * 6000);
  let [page, next, late] = [first, KILLS, 0];
  await begin(page);
  // One to take back after each kill, also when every page is killed before it has saved anything.
  await hurry(page, 0, KILLS);
  await expect(saved(page)).toHaveText("Saved");
  const number = async () =>
    Number(/^n(\d+) \(prop\)$/.exec((await entity(page).textContent()) ?? "")?.[1]);
  let promised = KILLS - 1;
  for (let kill = 0; kill < KILLS; kill++) {
    const began = next;
    await watch(page, (n) => {
      promised = Math.max(promised, n);
    });
    await field(page);
    hurry(page, next, 10_000).catch(() => {});
    await new Promise((later) => setTimeout(later, 20 + Math.random() * 780));
    const crashed = page.waitForEvent("crash");
    killPages();
    await crashed;
    // Nobody waits until the dead one is closed: the browser does not always say so.
    page.close().catch(() => {});
    page = await within(20_000, "a new page", page.context().newPage());
    await within(20_000, "opening it", ready(page));
    if (promised >= began) late++;
    await expect(page.getByRole("alert")).toHaveCount(0);
    const n = await number();
    expect(n, `kill ${kill}`).toBeGreaterThanOrEqual(promised);
    await undo(page).click();
    await expect(entity(page)).not.toHaveText(`n${n} (prop)`);
    // What was taken back is a change too, and the numbers only grow. A busy disk took more than
    // four seconds for the first save after a kill, all of it to write down what it was given.
    await expect(saved(page)).toHaveText("Saved", { timeout: 30_000 });
    [next, promised] = [n + 1, await number()];
  }
  // Otherwise it was always killed before there was anything to lose. With a disk that is busy
  // all the time it is a quarter.
  expect(late).toBeGreaterThanOrEqual(KILLS / 5);
});

test("nothing is called saved before the disk says so", async ({ page }) => {
  await flushSlowly(page, 100);
  await begin(page);
  // Every file of the project takes its time.
  const slowly = { timeout: 30_000 };
  await expect(saved(page)).toHaveText("Saved", slowly);
  const said: [number, number][] = [];
  await watch(page, (n, when) => said.push([n, when]));
  for (let n = 1; n <= 20; n += 5) {
    await hurry(page, n, 5, 40);
    await expect(saved(page)).toHaveText("Saved", slowly);
  }
  const all = await flushed(page);
  await expect.poll(() => said.at(-1)?.[0]).toBe(20);
  const early = said.filter(([n, when]) => !all.some(([to, at]) => to >= n && at <= when));
  expect(early).toEqual([]);
  expect(all.length).toBeGreaterThan(20);
});

test("what the browser kept is the same, byte for byte", async ({ page }, info) => {
  await begin(page);
  await rename(page, "Another");
  await rename(page, "Box");
  await expect(saved(page)).toHaveText("Saved");
  const later = await comeBack(page);
  await expect(steps(later)).toHaveCount(3);
  expect(await download(later, info.outputPath("got"))).toEqual(filesIn(TWO_SHOTS));
});

test("without any room it says so, and nothing is broken", async ({ page: first }, info) => {
  test.setTimeout(90_000);
  let page = first;
  await begin(page);
  const long = (n: number) => `n${n}${"x".repeat(200_000)}`;
  const only = async (more?: number) => {
    const { origin } = new URL(page.url());
    const { usage = 0 } = await page.evaluate(() => navigator.storage.estimate());
    const session = await page.context().newCDPSession(page);
    const quotaSize = more === undefined ? {} : { quotaSize: usage + more };
    await session.send("Storage.overrideQuotaForOrigin", { origin, ...quotaSize });
  };
  // A name cannot be that long.
  const by = () => page.getByLabel("Made by", { exact: true });
  const fillWith = async (text: string) => {
    await entity(page).click();
    await by().fill(text);
    await by().press("Enter");
    await expect(by()).not.toHaveAttribute("data-unsent");
    await expect(by()).toHaveValue(text);
  };
  const n = async () => {
    await entity(page).click();
    await expect(by()).toHaveValue(/^n/);
    return Number(/^n(\d+)/.exec(await by().inputValue())?.[1]);
  };
  /** Goes on until it cannot be saved. Gives the last number that was. */
  const fill = async (from: number) => {
    for (let n = from; n < from + 40; n++) {
      await fillWith(long(n));
      await expect(saved(page)).not.toHaveText("Saving…");
      if ((await saved(page).getAttribute("data-saved")) === "failed") return n - 1;
    }
    throw new Error("there was always room");
  };

  await only(1 << 20);
  let last = await fill(1);
  await expect(notice(page, "full")).toBeVisible({ timeout: 1000 });
  await expect(saved(page)).toHaveText("Could not save: there is no room left");
  const files = [...(await download(page, info.outputPath("full"))).values()];
  const text = Buffer.from(`"${long(last + 1)}"`).toString("hex");
  expect(files.some((file) => file.includes(text))).toBe(true);

  // The engine stops, and what is only in memory is still there.
  await again(page, () => worker(page, "worker").evaluate(() => self.close()));
  expect(await n()).toBe(last + 1);

  // With room again it is saved, and nobody has to do anything.
  await only();
  await expect(saved(page)).toHaveText("Saved", { timeout: 15_000 });
  await expect(notice(page, "full")).toHaveCount(0);
  page = await comeBack(page);
  expect(await n()).toBe(last + 1);
  await fillWith(long(last + 2));
  await expect(saved(page)).toHaveText("Saved");
  page = await comeBack(page);
  expect(await n()).toBe(last + 2);

  await only(1 << 20);
  last = await fill(last + 3);
  page = await comeBack(page);
  expect(await n()).toBe(last);
});

test("when little room is left, it says so too", async ({ page }) => {
  const little = "{quota:1e9,usage:95e7}";
  await inSaver(page, `navigator.storage.estimate=async()=>(${little});`);
  await ready(page);
  await expect(notice(page, "full")).toHaveText("Not enough space. Download the project");
});

test("an engine that is gone comes back by itself", async ({ page }) => {
  await begin(page);
  await rename(page, "First");
  await rename(page, "Last");
  await worker(page, "worker").evaluate(() => self.close());
  const begun = Date.now();
  await expect(page.getByRole("status")).toHaveText("Opening again…");
  await expect(main(page)).toHaveAttribute("data-state", "ready");
  expect(Date.now() - begun).toBeLessThan(5000);
  await expect(entity(page)).toHaveText("Last (prop)");
  await expect(steps(page)).toHaveCount(3);
  await undo(page).click();
  await expect(entity(page)).toHaveText("First (prop)");
  await expect(saved(page)).toHaveText("Saved");

  // So soon after that it would only go on and on.
  const states = await said(main(page), "data-state");
  await worker(page, "worker").evaluate(() => self.close());
  await expect(main(page)).toHaveAttribute("data-state", "failed");
  await page.waitForTimeout(500);
  expect(await states()).toEqual(["failed"]);
  await page.getByRole("button", { name: "Restart" }).click();
  await expect(main(page)).toHaveAttribute("data-state", "ready");
  await expect(entity(page)).toHaveText("First (prop)");
});

test("where a project goes when a folder is opened", async ({ page: first }) => {
  let page = first;
  const asked: string[] = [];
  let answer = false;
  await folders(page);
  page.context().on("dialog", (dialog) => {
    asked.push(dialog.message());
    return answer ? dialog.accept() : dialog.dismiss();
  });
  const open = async (folder: string) => {
    asked.length = 0;
    await choose(page, folder);
  };
  const title = (page: Page) => page.getByRole("status");
  /** Two projects can look the same, so this says that the other one is open. */
  const isIn = (where: string) => expect(page.locator("[data-used]")).toContainText(where);

  // From the browser into an empty folder: all of it goes there.
  await begin(page);
  for (const name of ["One", "Two", "Moved"]) await rename(page, name);
  await open("one");
  await expect(saved(page)).toHaveText("Saved");
  await saved(page).click();
  await isIn("in the folder one · this project");
  await expect(entity(page)).toHaveText("Moved (prop)");
  await expect(steps(page)).toHaveCount(4);
  for (let undone = 0; undone < 3; undone++) await undo(page).click();
  await expect(entity(page)).toHaveText("Box (prop)");
  await expect(saved(page)).toHaveText("Saved");

  // One that cannot be read says why, and everything stays as it was.
  await open("shut");
  await expect(page.getByRole("alert")).toHaveText("nobody may read it");
  await isIn("in the folder one · this project");
  await rename(page, "Goes on");
  await expect(saved(page)).toHaveText("Saved");
  await undo(page).click();
  await expect(entity(page)).toHaveText("Box (prop)");
  await expect(saved(page)).toHaveText("Saved");

  // From a folder where it is saved into an empty one: all of it goes there too, and what is
  // done from then on does not change the one that it was in.
  await open("two");
  await isIn("in the folder two · this project");
  await expect(entity(page)).toHaveText("Box (prop)");
  await rename(page, "In two");
  await expect(saved(page)).toHaveText("Saved");
  await open("one");
  await expect(entity(page)).toHaveText("Box (prop)");
  await open("two");
  await expect(entity(page)).toHaveText("In two (prop)");
  await open("one");
  await expect(entity(page)).toHaveText("Box (prop)");
  expect(asked).toEqual([]);

  // Later only what is in the browser opens by itself, and there is nothing any more.
  page = await comeBack(page);
  await expect(title(page)).toHaveText("Untitled");
  await saved(page).click();

  // From the browser into one with a project: the list leads back to what stays, and to what
  // went to an empty folder before.
  await read(page);
  await expect(entity(page)).toHaveText("Box (prop)");
  await rename(page, "Stays");
  await open("one");
  await expect(entity(page)).toHaveText("Box (prop)");
  expect(asked).toEqual([]);
  await page.locator('[data-do="project.list"]').click();
  const kept = page.getByRole("list", { name: "Projects" }).getByRole("listitem");
  await expect(kept).toHaveText([/^Two shots .* Open$/, /^Two shots .* Open$/]);
  for (const [at, name] of ["Stays", "Moved"].entries()) {
    await kept.nth(at).getByRole("button").click();
    await isIn("in this browser");
    await expect(entity(page)).toHaveText(`${name} (prop)`);
    await open("one");
    await expect(entity(page)).toHaveText("Box (prop)");
  }

  // From a folder that cannot be written: into an empty one goes all of it.
  await read(page);
  await isIn("in this browser");
  await open("bad");
  await isIn("in the folder bad");
  await rename(page, "First");
  await expect(saved(page)).toHaveText("Saved");
  await worker(page, "saver").evaluate(() => Object.assign(self, { bad: true }));
  await rename(page, "Second");
  await expect(saved(page)).toHaveText("Could not save: it is locked");
  answer = false;
  await open("one");
  await expect.poll(() => asked).toHaveLength(1);
  expect(asked[0]).toContain("is not saved, and opening this project loses it");
  await expect(entity(page)).toHaveText("Second (prop)");
  await open("three");
  await isIn("in the folder three");
  await expect(entity(page)).toHaveText("Second (prop)");
  await expect(steps(page)).toHaveCount(3);
  await undo(page).click();
  await expect(entity(page)).toHaveText("First (prop)");
  await expect(saved(page)).toHaveText("Saved");
  expect(asked).toEqual([]);

  // Into one with a project only on purpose, and then what could not be saved is gone.
  await open("bad");
  await isIn("in the folder bad");
  await expect(steps(page)).toHaveCount(2);
  await rename(page, "Third");
  await expect(saved(page)).toHaveText("Could not save: it is locked");
  answer = true;
  await open("one");
  await expect(entity(page)).toHaveText("Box (prop)");
  await expect(saved(page)).toHaveText("Saved");
  expect(asked).toHaveLength(1);
});

const reopen = (page: Page) => page.getByRole("button", { name: "Open it again" });
const projects = async (page: Page) => {
  await page.locator('[data-do="project.list"]').click();
  return page.getByRole("list", { name: "Projects" }).getByRole("listitem");
};
/** Where the open one is, whatever it is called. */
const isIn = async (page: Page, where: string) => {
  await saved(page).click();
  await expect(page.locator("[data-used]")).toContainText(where);
  await saved(page).click();
};

test("a name that is typed while the project goes to a folder is not lost", async ({ page }) => {
  await folders(page);
  await begin(page);
  await rename(page, "Before");
  for (const [at, folder] of ["one", "two", "three"].entries()) {
    await page.evaluate((folder) => Object.assign(window, { folder }), folder);
    await page.evaluate(async (name) => {
      const choose = Reflect.get(window, "showDirectoryPicker") as () => Promise<unknown>;
      const field = document.querySelector<HTMLInputElement>(
        "[data-panel=values] [aria-label=Name]",
      );
      const button = [...document.querySelectorAll("button")].find(
        ({ textContent }) => textContent?.trim() === "Open a folder",
      );
      if (!field || !button) throw new Error("not there");
      const chosen = new Promise((done) => {
        const showDirectoryPicker = async () => {
          const it = await choose();
          done(it);
          return it;
        };
        Object.assign(window, { showDirectoryPicker });
      });
      button.click();
      await chosen;
      Object.assign(window, { showDirectoryPicker: choose });
      // By now the page has asked for it, and the answer needs longer.
      await new Promise((done) => setTimeout(done));
      field.focus();
      const { set } = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value") ?? {};
      set?.call(field, name);
      field.dispatchEvent(new InputEvent("input", { bubbles: true }));
      const enter = { key: "Enter", bubbles: true, cancelable: true };
      field.dispatchEvent(new KeyboardEvent("keydown", enter));
    }, `After ${at}`);
    await saved(page).click();
    await expect(page.locator("[data-used]")).toContainText(`in the folder ${folder}`);
    await saved(page).click();
    await expect(entity(page)).toHaveText(`After ${at} (prop)`);
    await expect(page.getByLabel("Name")).toHaveValue(`After ${at}`);
    await expect(saved(page)).toHaveText("Saved");
  }
});

test("what was done in a folder is one press away the next time", async ({ page: first }, info) => {
  let page = first;
  await folders(page);
  await begin(page);
  await rename(page, "Before");
  await choose(page, "one");
  await rename(page, "After");
  await expect(saved(page)).toHaveText("Saved");
  await expect(notice(page, "again")).toHaveCount(0);

  // Looking is no work, so it is still there after another visit.
  for (let times = 0; times < 2; times++) {
    page = await comeBack(page);
    await expect(page.getByRole("status")).toHaveText("Untitled");
    await expect(notice(page, "again")).toHaveText(
      "Last time you worked in the folder one. Open it again",
    );
  }
  const kept = await projects(page);
  await expect(kept).toHaveCount(1);
  await expect(kept).toHaveText(/ KB · Old since .+: it goes on in the folder one Open$/);
  await page.screenshot({ path: info.outputPath("again.png") });
  await reopen(page).click();
  await expect(entity(page)).toHaveText("After (prop)");
  await expect(notice(page, "again")).toHaveCount(0);
  await isIn(page, "in the folder one");
  await rename(page, "Goes on");
  await expect(saved(page)).toHaveText("Saved");

  // The old one can still be opened. As soon as something is done in it, it is one of its own.
  page = await comeBack(page);
  const rows = await projects(page);
  await rows.getByRole("button", { name: "Open" }).click();
  await expect(entity(page)).toHaveText("Before (prop)");
  await expect(rows).toHaveText(/Old since/);
  await expect(reopen(page)).toBeVisible();
  await rename(page, "Another way");
  await expect(rows).not.toHaveText(/Old since/);
  page = await comeBack(page);
  await expect(entity(page)).toHaveText("Another way (prop)");
  await expect(notice(page, "again")).toHaveCount(0);
});

test("a folder that cannot be opened again says why, and nothing goes there", async ({
  page: first,
}) => {
  let page = first;
  await folders(page);
  await page.context().addInitScript(() => {
    const all = FileSystemHandle.prototype as unknown as Record<string, unknown>;
    all.queryPermission = async () => Reflect.get(window, "may") ?? "granted";
    all.requestPermission = async () => {
      // The browser only asks right after somebody pressed something.
      if (!navigator.userActivation.isActive) throw new DOMException("no press", "SecurityError");
      return Reflect.get(window, "says");
    };
  });
  await begin(page);
  await choose(page, "one");
  // What is chosen on the way there is chosen afterwards.
  await rename(page, "Far away");
  await expect(saved(page)).toHaveText("Saved");
  await read(page);
  // Until it is open, a press still means the one before.
  await expect(entity(page)).toHaveText("Box (prop)");
  await rename(page, "Here");
  // There is a project in it already, so nothing moves.
  await choose(page, "one");
  await expect(entity(page)).toHaveText("Far away (prop)");
  await expect(saved(page)).toHaveText("Saved");

  // The one in the browser opens as always, and the folder is only named.
  page = await comeBack(page);
  await expect(entity(page)).toHaveText("Here (prop)");
  await expect(reopen(page)).toBeVisible();
  await page.evaluate(() => Object.assign(window, { may: "prompt", says: "denied" }));
  await reopen(page).click();
  await expect(page.getByRole("alert")).toHaveText(
    "the browser does not let this page into the folder one",
  );
  await expect(entity(page)).toHaveText("Here (prop)");
  await page.evaluate(() => Object.assign(window, { says: "granted" }));
  await reopen(page).click();
  await expect(entity(page)).toHaveText("Far away (prop)");
  await expect(saved(page)).toHaveText("Saved");

  page = await comeBack(page);
  await expect(reopen(page)).toBeVisible();
  const empty = () =>
    page.evaluate(async () => {
      const root = await navigator.storage.getDirectory();
      const one = await root.getDirectoryHandle("one");
      const names: string[] = [];
      for await (const name of (one as unknown as { keys(): AsyncIterable<string> }).keys()) {
        names.push(name);
      }
      for (const name of names) await one.removeEntry(name, { recursive: true });
      return names.length;
    });
  expect(await empty()).toBeGreaterThan(2);
  await reopen(page).click();
  await expect(page.getByRole("alert")).toHaveText("no project is in the folder one any more");
  await expect(entity(page)).toHaveText("Here (prop)");
  await isIn(page, "in this browser");
  await rename(page, "Still here");
  await expect(saved(page)).toHaveText("Saved");
  expect(await empty()).toBe(0);
});

test("a browser that cannot keep a folder still says which one it was", async ({ page: first }) => {
  await folders(first);
  await inSaver(first, "IDBObjectStore.prototype.put=()=>{throw new Error('it cannot')};");
  await begin(first);
  await choose(first, "one");
  await rename(first, "After");
  await expect(saved(first)).toHaveText("Saved");
  const page = await comeBack(first);
  await expect(notice(page, "again")).toHaveText(
    "Last time you worked in the folder one. Open a folder and choose it to go on there.",
  );
});

test("of a folder and another tab, the one in which something was done last counts", async ({
  page: first,
}) => {
  await folders(first);
  await begin(first);
  await rename(first, "In the browser");
  await expect(saved(first)).toHaveText("Saved");
  let second = await first.context().newPage();
  await ready(second);
  await choose(second, "one");
  await isIn(second, "in the folder one");
  await second.locator('[data-do="project.openExample"]').waitFor();
  await expect(saved(second)).toHaveText("Saved");
  second = await comeBack(second);
  await expect(reopen(second)).toBeVisible();
  await rename(first, "Later");
  await expect(saved(first)).toHaveText("Saved");
  await first.close();
  second = await comeBack(second);
  await expect(entity(second)).toHaveText("Later (prop)");
  await expect(notice(second, "again")).toHaveCount(0);
});

for (const [to, way] of [
  ["another", "into another folder"],
  ["", "into the browser"],
  ["", "into the browser while something is still written"],
] as const) {
  test(`all of a project leaves a folder that takes nothing: ${way}`, async ({ page }, info) => {
    const make = (how: object) =>
      worker(page, "saver").evaluate((how) => Object.assign(self, how), how);
    await folders(page);
    await begin(page);
    await choose(page, "bad");
    await expect(page.locator("[data-in=bad]")).toHaveText("Saved");
    await make({ bad: true });
    await rename(page, "Second");
    await expect(saved(page)).toHaveText("Could not save: it is locked");
    const keep = page.getByRole("button", { name: "Keep it in this browser" });
    if (to) await choose(page, to);
    else if (way === "into the browser") await keep.click();
    else {
      // The button is only there while it fails.
      await page.locator('[data-do="all.show"]').click();
      await page.getByLabel("Command", { exact: true }).selectOption("project.keepInBrowser");
      await make({ bad: false, slow: 1000 });
      await rename(page, "Third");
      await expect(saved(page)).toHaveText("Saving…");
      await page.getByRole("button", { name: "Do", exact: true }).click();
    }
    await expect(page.locator(`[data-in="${to}"]`)).toHaveText("Saved", { timeout: 20_000 });
    await expect(keep).toHaveCount(0);
    const files = await download(page, info.outputPath("before"));
    const name = await entity(page).innerText();
    expect(name).toMatch(/Second|Third/);

    const later = await comeBack(page);
    if (to) await choose(later, to);
    await expect(entity(later)).toHaveText(name);
    expect(await download(later, info.outputPath("after"))).toEqual(files);
    await undo(later).click();
    await expect(entity(later)).not.toHaveText(name);
  });
}

test("a file that is empty is named, also the next time", async ({ page }, info) => {
  const folder = info.outputPath("two-shots");
  cpSync(TWO_SHOTS, folder, { recursive: true });
  const film = [...filesIn(folder).keys()].find((path) => path.endsWith("film.json")) ?? "";
  writeFileSync(join(folder, film), "");
  const says = (page: Page) => page.getByText(`${film}, line 1: this file is empty`);
  await ready(page);
  await page.getByLabel("Open a project folder").setInputFiles(folder);
  await expect(says(page)).toBeInViewport();
  await expect(saved(page)).toHaveText("Saved");
  const later = await comeBack(page);
  await expect(says(later)).toBeInViewport();
  expect((await download(later, info.outputPath("got"))).get(film)).toBe("");
});

test("a project is open in one tab at a time", async ({ page }) => {
  await begin(page);
  await rename(page, "First tab");
  await expect(saved(page)).toHaveText("Saved");
  const other = await page.context().newPage();
  await other.goto("/");
  await expect(main(other)).toHaveAttribute("data-state", "ready", { timeout: 3000 });
  await expect(other.getByRole("alert")).toHaveCount(0);
  await expect(entity(other)).toHaveText("First tab (prop)");
  const editing = other.locator("[data-editing]");
  await expect(editing).toContainText("Being edited in another tab");
  await expect(page.locator("[data-editing]")).toHaveCount(0);
  await rename(page, "Still here");
  await expect(entity(other)).toHaveText("Still here (prop)");
  await expect(saved(page)).toHaveText("Saved");
  await other.close();
  const later = await comeBack(page);
  await expect(entity(later)).toHaveText("Still here (prop)");
  await expect(later.locator("[data-editing]")).toHaveCount(0);
});

test("of two tabs, the one that saved last opens again, and the other says so", async ({
  page: first,
}) => {
  let page = first;
  const left = (page: Page) => notice(page, "left");
  const none = "stays in this browser. Projects opens it again.";
  const [mine, others] = [
    `This project ${none} Download the project`,
    `The project of another tab ${none}`,
  ];
  const makeNew = async (page: Page, title = "Untitled 1") => {
    await page.getByRole("button", { name: "New: 3D" }).click();
    await expect(page.getByRole("status")).toHaveText(title);
    await expect(saved(page)).toHaveText("Saved");
  };
  const another = async () => {
    const other = await page.context().newPage();
    await ready(other);
    return other;
  };
  await begin(page);
  await rename(page, "First");
  await expect(saved(page)).toHaveText("Saved");
  await expect(left(page)).toHaveCount(0);

  // Only one thing is done in the other one, and now that is the last.
  let other = await another();
  await makeNew(other);
  await expect(left(page)).toHaveText(mine);
  await expect(left(other)).toHaveCount(0);
  // Going on here takes that back.
  await rename(page, "Second");
  await expect(left(page)).toHaveCount(0);
  await expect(left(other)).toHaveText(mine);
  // Also when the other one is gone, and then only this one is there to speak for it.
  await makeNew(other, "Untitled 2");
  await expect(left(page)).toHaveText(mine);
  await other.close();
  for (const name of ["Third", "Fourth"]) await rename(page, name);
  await expect(saved(page)).toHaveText("Saved");
  await expect(left(page)).toHaveText(others);
  page = await comeBack(page);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(entity(page)).toHaveText("Fourth (prop)");

  // The same when it is the first one that is gone.
  other = await another();
  await page.close();
  await makeNew(other, "Untitled 3");
  await expect(left(other)).toHaveText(others);
  other = await comeBack(other);
  await expect(other.getByRole("status")).toHaveText("Untitled 3");
  await expect(left(other)).toHaveCount(0);
});

test("it says when it was saved, where, and how big it is", async ({ page }) => {
  await begin(page);
  await filesFollow(page, () => rename(page, "Other"));
  await saved(page).click();
  const about = page.locator("[data-used]");
  await expect(about).toHaveText(/^Saved at \d\d:\d\d:\d\d · in this browser · this project .* KB/);
  const sizes = await page.evaluate(async () => {
    const root = await navigator.storage.getDirectory();
    const projects = await (await root.getDirectoryHandle("kino")).getDirectoryHandle("projects");
    const sums: number[] = [];
    for await (const project of projects.values()) {
      const folder = project as FileSystemDirectoryHandle;
      const tables = ["table.a", "table.b"].map(async (name) => {
        const text = await (await (await folder.getFileHandle(name)).getFile()).text();
        return JSON.parse(text.slice(65)) as { n: number; files: Record<string, number> };
      });
      const [newest] = (await Promise.all(tables)).sort((a, b) => b.n - a.n);
      const parts = await folder.getDirectoryHandle("parts");
      const sized = Object.values(newest?.files ?? {}).map(
        async (part) => (await (await parts.getFileHandle(String(part))).getFile()).size,
      );
      sums.push((await Promise.all(sized)).reduce((all, one) => all + one, 0));
    }
    return { sums, usage: (await navigator.storage.estimate()).usage };
  });
  expect(sizes.sums).toHaveLength(1);
  await expect(about).toHaveAttribute("data-used", `${sizes.sums[0]} ${sizes.usage}`);
});

for (const keeps of [false, true]) {
  test(`a browser that ${keeps ? "keeps" : "may lose"} the project`, async ({ page }, info) => {
    await page.context().addInitScript((keeps) => {
      const says = async () => keeps;
      Object.assign(StorageManager.prototype, { persist: says, persisted: says });
    }, keeps);
    const shows = (page: Page, is = true) =>
      expect(notice(page, "exported")).toHaveCount(is && !keeps ? 1 : 0);
    await begin(page);
    await shows(page, false);
    await filesFollow(page, async () => {
      await rename(page, "First");
      await expect(saved(page)).toHaveText("Saved");
      await shows(page);
      await download(page, info.outputPath("got"));
      await shows(page, false);
    });
    await shows(page, false);
    let later = await comeBack(page);
    await expect(entity(later)).toHaveText("First (prop)");
    await shows(later, false);
    await rename(later, "Second");
    await shows(later);
    await expect(saved(later)).toHaveText("Saved");
    later = await comeBack(later);
    await expect(entity(later)).toHaveText("Second (prop)");
    await shows(later);
  });
}

test("a download that goes wrong is none", async ({ page }) => {
  await page.context().addInitScript(() => {
    const says = async () => false;
    Object.assign(StorageManager.prototype, { persist: says, persisted: says });
  });
  await begin(page);
  await rename(page, "First");
  await expect(notice(page, "exported")).toHaveCount(1);
  await page.evaluate(() => {
    const right = window.Blob;
    const wrong = class {
      constructor() {
        throw new Error("no room for the file");
      }
    };
    Object.assign(window, { right, Blob: wrong });
  });
  await page.locator('[data-do="project.download"]').first().click();
  await expect(page.getByRole("alert")).toContainText("no room for the file");
  await page.waitForTimeout(500);
  await expect(notice(page, "exported")).toHaveCount(1);
  await page.evaluate(() => Object.assign(window, { Blob: Reflect.get(window, "right") }));
  const coming = page.waitForEvent("download");
  await page.locator('[data-do="project.download"]').first().click();
  await coming;
  await expect(notice(page, "exported")).toHaveCount(0);
});

test("whoever closes the page is asked only when something is not saved", async ({ page }) => {
  await inSaver(
    page,
    `const files=FileSystemSyncAccessHandle.prototype;const {flush}=files;
    files.flush=function(){if(self.bad)throw new Error("no");flush.call(this)};`,
  );
  await begin(page);
  await rename(page, "First");
  await expect(saved(page)).toHaveText("Saved");
  const bad = (bad: boolean) =>
    worker(page, "saver").evaluate((bad) => Object.assign(self, { bad }), bad);
  await bad(true);
  await rename(page, "Second");
  await expect(saved(page)).toHaveText("Could not save: no");
  // Opening another project, and closing the page.
  let asked = page.waitForEvent("dialog");
  await read(page);
  expect((await asked).message()).toContain("is not saved");
  await (await asked).dismiss();
  asked = page.waitForEvent("dialog");
  await page.close({ runBeforeUnload: true });
  expect((await asked).type()).toBe("beforeunload");
  await (await asked).dismiss();
  await bad(false);
  await rename(page, "Third");
  await expect(saved(page)).toHaveText("Saved");
  page.on("dialog", () => expect("somebody").toBe("asked"));
  const closed = page.waitForEvent("close");
  await page.close({ runBeforeUnload: true });
  await closed;
});

test("where nothing can be saved, another engine does it all again", async ({ page }) => {
  await inSaver(page, "navigator.storage.getDirectory=()=>Promise.reject(new Error('no'));");
  await ready(page);
  await expect(saved(page)).toHaveAttribute("data-saved", "none");
  await read(page);
  await rename(page, "First");
  await rename(page, "Second");
  await again(page, () => worker(page, "worker").evaluate(() => self.close()));
  await expect(entity(page)).toHaveText("Second (prop)");
  await undo(page).click();
  await expect(entity(page)).toHaveText("First (prop)");
});
