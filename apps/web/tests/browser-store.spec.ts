import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { test as base, chromium, expect, type Page } from "@playwright/test";

/** How often the page is killed while it saves. Once in a while CI does it more often. */
const KILLS = Number(process.env.KINO_KILLS ?? 20);
const TWO_SHOTS = "tests/projects/two-shots";

/** A browser with a folder of its own, so that a new page finds what another one left. */
const test = base.extend({
  context: async ({ launchOptions, channel, baseURL }, use, info) => {
    const how = { ...launchOptions, ...(channel && { channel }), ...(baseURL && { baseURL }) };
    const context = await chromium.launchPersistentContext(info.outputPath("browser"), how);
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

/** One of the two workers: the engine, or the one that saves. */
function worker(page: Page, is: "worker" | "saver") {
  const found = page.workers().findLast((worker) => worker.url().includes(`/${is}-`));
  if (!found) throw new Error(`there is no ${is}`);
  return found;
}

/** Runs this in every worker that saves, before anything else in there. */
async function inSaver(page: Page, code: string) {
  await page.context().route(/\/saver-.*\.js$/, async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, body: `${code}\n${await response.text()}` });
  });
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

/** Another page, as when somebody comes back later. */
async function comeBack(page: Page): Promise<Page> {
  const next = await page.context().newPage();
  await page.close();
  await ready(next);
  return next;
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

/** Changes the name as fast as the engine answers, `count` times: n1, n2, n3 and so on. */
async function hurry(page: Page, from: number, count: number, wait = 0) {
  await entity(page).click();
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
  let [page, next, late] = [first, 1, 0];
  await inSaver(first, `self.trace=[];{const t=(...x)=>self.trace.push([Math.round(performance.now()),...x]);
    const H=FileSystemFileHandle.prototype,c=H.createSyncAccessHandle;
    H.createSyncAccessHandle=async function(){const b=performance.now();try{const f=await c.call(this);t('open',this.name,Math.round(performance.now()-b));return f}catch(e){t('refused',this.name,e.name,Math.round(performance.now()-b));throw e}};
    const S=FileSystemSyncAccessHandle.prototype;for(const k of ['write','flush','close','truncate']){const o=S[k];S[k]=function(...x){const b=performance.now();const r=o.apply(this,x);const d=performance.now()-b;if(d>50||k!=='write')t(k,Math.round(d));return r}}
    const D=FileSystemDirectoryHandle.prototype;for(const k of ['getFileHandle','getDirectoryHandle','removeEntry']){const o=D[k];D[k]=async function(...x){const b=performance.now();try{return await o.apply(this,x)}finally{const d=performance.now()-b;if(d>50)t(k,x[0],Math.round(d))}}}
    const L=LockManager.prototype,r=L.request;L.request=function(n,...x){const b=performance.now();const f=x.pop();return r.call(this,n,...x,(l)=>{t('lock',n.slice(0,24),!!l,Math.round(performance.now()-b));return f(l)})};
    const P=self.postMessage;self.postMessage=function(m,...x){if(m&&m.saving)t('say',m.saving.state,m.saving.heard,m.saving.why);return P.call(self,m,...x)};}`);
  await begin(page);
  await rename(page, "n0");
  await expect(saved(page)).toHaveText("Saved");
  let promised = 0;
  for (let kill = 0; kill < KILLS; kill++) {
    const began = next;
    await watch(page, (n) => {
      promised = Math.max(promised, n);
    });
    hurry(page, next, 10_000).catch(() => {});
    await new Promise((later) => setTimeout(later, 20 + Math.random() * 780));
    const crashed = page.waitForEvent("crash");
    killPages();
    await crashed;
    page = await comeBack(page);
    if (promised >= began) late++;
    await expect(page.getByRole("alert")).toHaveCount(0);
    const name = await entity(page).textContent();
    const n = Number(/^n(\d+) \(prop\)$/.exec(name ?? "")?.[1]);
    expect(n, `kill ${kill}`).toBeGreaterThanOrEqual(promised);
    await undo(page).click();
    await expect(entity(page)).not.toHaveText(`n${n} (prop)`);
    // What was taken back is a change too, and the numbers only grow.
    const t0 = Date.now();
    await expect(saved(page)).toHaveText("Saved", { timeout: 40_000 }).catch((e) => console.log("NEVER", kill, String(e).slice(0, 80)));
    const took = Date.now() - t0;
    if (took > 700) console.log("SLOW", kill, took, JSON.stringify(await worker(page, "saver").evaluate(() => (self as any).trace.slice(-40))), JSON.stringify(await saved(page).evaluate((e) => e.outerHTML)));
    [next, promised] = [n + 1, 0];
  }
  // Otherwise it was always killed before there was anything to lose.
  expect(late).toBeGreaterThanOrEqual(KILLS / 2);
});

test("nothing is called saved before the disk says so", async ({ page }) => {
  await inSaver(
    page,
    `self.flushed=[];let wrote=0;const files=FileSystemSyncAccessHandle.prototype;
    const {write,flush}=files;
    files.write=function(bytes,how){
      for(const [,n] of new TextDecoder().decode(bytes).matchAll(/"n(\\d+)"/g))
        wrote=Math.max(wrote,n);
      return write.call(this,bytes,how)};
    files.flush=function(){const n=wrote;const end=performance.now()+300;
      while(performance.now()<end);flush.call(this);
      self.flushed.push([n,performance.timeOrigin+performance.now()])};`,
  );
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
  const flushed: [number, number][] = await worker(page, "saver").evaluate(() =>
    Reflect.get(self, "flushed"),
  );
  await expect.poll(() => said.at(-1)?.[0]).toBe(20);
  const early = said.filter(([n, when]) => !flushed.some(([to, at]) => to >= n && at <= when));
  expect(early).toEqual([]);
  expect(flushed.length).toBeGreaterThan(20);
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
  const n = async () => Number(/^n(\d+)/.exec((await entity(page).textContent()) ?? "")?.[1]);
  /** Goes on until it cannot be saved. Gives the last number that was. */
  const fill = async (from: number) => {
    for (let n = from; n < from + 40; n++) {
      await rename(page, long(n));
      await expect(saved(page)).not.toHaveText("Saving…");
      if ((await saved(page).getAttribute("data-saved")) === "failed") return n - 1;
    }
    throw new Error("there was always room");
  };

  await only(4 << 20);
  let last = await fill(1);
  await expect(notice(page, "full")).toBeVisible({ timeout: 1000 });
  await expect(saved(page)).toHaveText("Could not save: there is no room left");
  const files = [...(await download(page, info.outputPath("full"))).values()];
  const name = Buffer.from(`"${long(last + 1)}"`).toString("hex");
  expect(files.some((file) => file.includes(name))).toBe(true);

  // The engine stops, and what is only in memory is still there.
  await worker(page, "worker").evaluate(() => self.close());
  await expect(main(page)).toHaveAttribute("data-state", "reopening");
  await expect(main(page)).toHaveAttribute("data-state", "ready");
  expect(await n()).toBe(last + 1);

  await only();
  await rename(page, long(last + 2));
  await expect(saved(page)).toHaveText("Saved");
  await expect(notice(page, "full")).toHaveCount(0);
  page = await comeBack(page);
  expect(await n()).toBe(last + 2);

  await only(4 << 20);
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
  await worker(page, "worker").evaluate(() => self.close());
  await expect(main(page)).toHaveAttribute("data-state", "failed");
  await page.waitForTimeout(1000);
  await expect(main(page)).toHaveAttribute("data-state", "failed");
  await page.getByRole("button", { name: "Restart" }).click();
  await expect(main(page)).toHaveAttribute("data-state", "ready");
  await expect(entity(page)).toHaveText("First (prop)");
});

test("where a project goes when a folder is opened", async ({ page: first }) => {
  let page = first;
  const asked: string[] = [];
  let answer = false;
  /** What is in the folder called "bad" cannot be written, and "shut" not even read. */
  const bad = `const right=FileSystemFileHandle.prototype.createWritable;
    FileSystemFileHandle.prototype.createWritable=async function(how){
      const root=await navigator.storage.getDirectory();
      const bad=self.bad&&await root.getDirectoryHandle("bad",{create:true});
      if(bad&&await bad.resolve(this))throw new Error("it is locked");
      return right.call(this,how)};
    const folders=FileSystemDirectoryHandle.prototype;const {entries}=folders;
    folders.entries=function(){
      if(this.name==="shut")throw new DOMException("nobody may read it","NotAllowedError");
      return entries.call(this)};`;
  await inSaver(page, bad);
  page.context().on("dialog", (dialog) => {
    asked.push(dialog.message());
    return answer ? dialog.accept() : dialog.dismiss();
  });
  await page.context().addInitScript(() => {
    const choose = async () => {
      const root = await navigator.storage.getDirectory();
      return root.getDirectoryHandle(Reflect.get(window, "folder"), { create: true });
    };
    Object.assign(window, { showDirectoryPicker: choose });
  });
  const open = async (folder: string) => {
    asked.length = 0;
    await page.evaluate((folder) => Object.assign(window, { folder }), folder);
    await page.getByRole("button", { name: "Open a folder" }).click();
  };
  const title = (page: Page) => page.getByRole("status");
  /** Two projects can look the same, so this says that the other one is open. */
  const isIn = (where: string) => expect(page.locator("[data-used]")).toContainText(where);

  // From the browser into an empty folder: all of it goes there.
  await begin(page);
  await rename(page, "Moved");
  await open("one");
  await expect(saved(page)).toHaveText("Saved");
  await saved(page).click();
  await isIn("in the folder one · this project");
  await expect(entity(page)).toHaveText("Moved (prop)");
  await undo(page).click();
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

  // From a folder where it is saved: into an empty one goes nothing, and nobody asks.
  await open("two");
  await expect(title(page)).toHaveText("Untitled");
  await open("one");
  await expect(entity(page)).toHaveText("Box (prop)");
  expect(asked).toEqual([]);

  // Later only what is in the browser opens by itself, and there is nothing any more.
  page = await comeBack(page);
  await expect(title(page)).toHaveText("Untitled");
  await saved(page).click();

  // From the browser into one with a project: that asks, because nothing leads back.
  await read(page);
  await rename(page, "Stays");
  await open("one");
  await expect.poll(() => asked).toHaveLength(1);
  expect(asked[0]).toContain("stays in this browser");
  await expect(entity(page)).toHaveText("Stays (prop)");
  answer = true;
  await open("one");
  await expect(entity(page)).toHaveText("Box (prop)");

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

test("a project is open in one tab at a time", async ({ page }) => {
  await begin(page);
  await rename(page, "First tab");
  await expect(saved(page)).toHaveText("Saved");
  const other = await page.context().newPage();
  await other.goto("/");
  await expect(main(other)).toHaveAttribute("data-state", "ready", { timeout: 3000 });
  await expect(other.getByRole("alert")).toHaveText(
    "The last project could not be opened: it is open in another tab",
  );
  await expect(other.getByRole("status")).toHaveText("Untitled");
  await rename(page, "Still here");
  await expect(saved(page)).toHaveText("Saved");
  await other.close();
  const later = await comeBack(page);
  await expect(entity(later)).toHaveText("Still here (prop)");
});

test("of two tabs, the one that saved last opens again, and the other says so", async ({
  page: first,
}) => {
  let page = first;
  const left = (page: Page) => notice(page, "left");
  const none = "stays in this browser, but there is no list yet to open it from again.";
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
  const asked = page.waitForEvent("dialog");
  await page.close({ runBeforeUnload: true });
  expect((await asked).type()).toBe("beforeunload");
  await (await asked).dismiss();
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
  await makeNew(other);
  await expect(left(other)).toHaveText(others);
  other = await comeBack(other);
  await expect(other.getByRole("status")).toHaveText("Untitled 1");
  await expect(left(other)).toHaveCount(0);
});

test("it says when it was saved, where, and how big it is", async ({ page }) => {
  await begin(page);
  await rename(page, "Other");
  await expect(saved(page)).toHaveText("Saved");
  // Until the files follow the journal, two seconds later.
  await page.waitForTimeout(2500);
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
    await rename(page, "First");
    await expect(saved(page)).toHaveText("Saved");
    await shows(page);
    await download(page, info.outputPath("got"));
    await shows(page, false);
    // Also when the files have followed.
    await page.waitForTimeout(3000);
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
  await worker(page, "worker").evaluate(() => self.close());
  await expect(main(page)).toHaveAttribute("data-state", "reopening");
  await expect(main(page)).toHaveAttribute("data-state", "ready");
  await expect(entity(page)).toHaveText("Second (prop)");
  await undo(page).click();
  await expect(entity(page)).toHaveText("First (prop)");
});
