import { execFileSync } from "node:child_process";
import { cpSync, readFileSync, writeFileSync } from "node:fs";
import { test as base, type CDPSession, chromium, expect, type Page } from "@playwright/test";
import { said } from "./again.ts";
import { on as film } from "./film.ts";
import { call, disk, filesOf } from "./kept.ts";
import { inSaver, worker } from "./saver.ts";

/** How much of all this is done. Once in a while CI does everything. */
const SHARE = Number(process.env.KINO_KILLS ?? 20) / 200;
const times = (all: number) => Math.max(2, Math.ceil(all * SHARE));
const TWO_SHOTS = "tests/projects/two-shots";

/** A browser of its own, which can say what each of its processes does. */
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
const editing = (page: Page) => page.locator("[data-editing]");
const isIn = (page: Page, state: string) =>
  expect(editing(page)).toHaveAttribute("data-editing", state);
/** Whatever is done here goes to the project. */
const isHere = (page: Page, timeout = 5000) =>
  expect(page.locator("[data-editing]:not([data-editing=here])")).toHaveCount(0, { timeout });
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const title = (page: Page) => page.getByRole("status").first();
const isDone = /^Done: \d+ changed$/;
const [SCENE, BOX] = ["sc_01kdvdna02e008000000000002", "en_01kdvdna05e008000000000005"];
const NOT_HERE = "this project is being edited in another tab (use project.editHere)";
const TAKEN = "Another tab took this project over. What you did last is only here.";

let made = 100;
const newId = (is: "en" | "pl") => `${is}_01kdvdna05e0080000${String(++made).padStart(8, "0")}`;
/** Makes something with this name, and gives the answer. */
const add = (page: Page, name: string) =>
  call(page, "entity.create", {
    id: newId("en"),
    name,
    kind: "shape",
    body: { shape: "box" },
  });

async function open(page: Page) {
  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
}

async function another(page: Page) {
  const other = await page.context().newPage();
  await open(other);
  return other;
}

/** Two tabs with the same project. The first one changes it. */
async function two(page: Page, folder = TWO_SHOTS): Promise<[Page, Page]> {
  await open(page);
  await page.getByLabel("Open a project folder").setInputFiles(folder);
  await expect(title(page)).toHaveText("Two shots");
  await expect(saved(page)).toHaveText("Saved");
  const other = await another(page);
  await isIn(other, "tab");
  await expect(title(other)).toHaveText("Two shots");
  return [page, other];
}

/**
 * The files of the project as the engine of this page has them. The page hears nothing of it.
 * When nothing comes it says who does not answer, instead of waiting until the test is over.
 */
async function files(page: Page): Promise<string> {
  let end: ReturnType<typeof setTimeout> | undefined;
  const none = new Promise<string>((late) => {
    end = setTimeout(late, 20_000, "");
  });
  const is = await Promise.race([filesOfEngine(page), none]);
  clearTimeout(end);
  if (is) return is;
  const runs = worker(page, "worker").evaluate(() => "runs, and something keeps its row of asks");
  const engine = await Promise.race([
    runs,
    new Promise((late) => setTimeout(late, 3000, "stands")),
  ]);
  const shown = await page.evaluate(() => document.visibilityState);
  throw new Error(`no files came in 20 seconds: the engine ${engine}, and its page is ${shown}`);
}

const filesOfEngine = (page: Page): Promise<string> =>
  worker(page, "worker").evaluate(
    () =>
      new Promise((done) => {
        const say = self.postMessage;
        const hear = (said: { value?: unknown }, ...rest: []) => {
          const { value } = said;
          if (typeof value !== "string" || !value.startsWith('[{"path":')) {
            return say.call(self, said, ...rest);
          }
          Object.assign(self, { postMessage: say });
          done(value);
        };
        Object.assign(self, { postMessage: hear });
        self.dispatchEvent(new MessageEvent("message", { data: { do: "files" } }));
      }),
  );

const same = (page: Page, as: string, timeout = 5000) =>
  expect.poll(() => files(page), { timeout, intervals: [20] }).toBe(as);

const idOf = (page: Page) =>
  page.evaluate(async () => {
    const { held } = await navigator.locks.query();
    return held?.map(({ name }) => /^kino:(.*)/.exec(name ?? "")?.[1]).find((id) => id) ?? "";
  });

/** The same as `files`, from what is written in the browser. */
async function written(page: Page): Promise<string> {
  const all = Object.entries(filesOf(await disk(page), await idOf(page)));
  const ours = all.filter(([path]) => !/^(\.|assets\/)/.test(path));
  const text = ([path, text]: [string, string]) => ({ path, text });
  return `${JSON.stringify(ours.sort(([a], [b]) => (a < b ? -1 : 1)).map(text))}\n`;
}

/** Everything is in its files, and nothing more is written. */
async function rests(page: Page) {
  const is = await files(page);
  await expect.poll(() => written(page), { timeout: 10_000 }).toBe(is);
  await expect(saved(page)).toHaveText("Saved");
}

/** Nobody waits for the project any more, and whoever has it wrote everything down. */
async function allRest(...pages: Page[]) {
  for (const page of pages) {
    await expect(page.locator("[data-editing=waiting]")).toHaveCount(0, { timeout: 15_000 });
    await expect(saved(page)).toHaveText("Saved", { timeout: 15_000 });
  }
  const elsewhere = "[data-editing]:not([data-editing=here])";
  for (const page of pages) if (!(await page.locator(elsewhere).count())) await rests(page);
}

/** Closes all, and gives what somebody finds who comes later. */
async function later(...pages: Page[]): Promise<string> {
  const [first] = pages;
  if (!first) throw new Error("no page");
  const next = await first.context().newPage();
  for (const page of pages) await page.close();
  await open(next);
  await isHere(next);
  return files(next);
}

/** Every saver writes down when it changed who edits. */
const watch = (page: Page) =>
  inSaver(
    page,
    `self.turns=[];const {postMessage}=self;self.postMessage=function(said,...rest){
      const is=said.saving?.editing;
      if(is&&self.turns.at(-1)?.[1]!==is)self.turns.push([performance.timeOrigin+performance.now(),is]);
      return postMessage.call(self,said,...rest)};`,
  );

const turnsOf = (page: Page): Promise<[when: number, is: string][]> =>
  worker(page, "saver").evaluate(() => Reflect.get(self, "turns"));

/** At no time more than one of these edited the project. */
async function neverBoth(...pages: Page[]) {
  const all = await Promise.all(
    pages.map(async (page, who) => {
      const turns = await turnsOf(page);
      return turns.map(([when, is]) => ({ when, who, here: is === "here" }));
    }),
  );
  const here = new Set<number>();
  // The first page had another project before, and this one alone.
  const turns = all.flat().sort((a, b) => a.when - b.when);
  for (const { who, here: is } of turns.filter(({ here }, n) => !here || n > 0)) {
    if (is) here.add(who);
    else here.delete(who);
    expect(here.size).toBeLessThan(2);
  }
  return turns.length;
}

test("nothing that was done is lost, in turns and both at once", async ({ page }) => {
  test.setTimeout(60_000 + times(200) * 4000);
  await watch(page);
  const tabs = await two(page);
  const [done, half] = [[] as string[], times(200) / 2];
  const does = async (page: Page, name: string) => {
    const is = await add(page, name);
    if (isDone.test(is)) done.push(name);
    else expect(is).toBe(NOT_HERE);
  };
  for (let n = 0; n < half; n++) {
    const page = tabs[n % 2 ? 0 : 1] as Page;
    await press(page, "Edit here");
    await isHere(page);
    await does(page, `turn ${n}`);
  }
  expect(done).toHaveLength(half);
  let refused = 0;
  for (let n = 0; n < half; n++) {
    const before = done.length;
    await Promise.all(
      tabs.map(async (page, tab) => {
        // Whoever has it has no such button.
        await page.evaluate(() =>
          document.querySelector<HTMLElement>("[data-do='project.editHere']")?.click(),
        );
        await does(page, `both ${n} ${tab}`);
      }),
    );
    refused += before + 2 - done.length;
  }
  expect(done.length).toBeGreaterThan(half);
  expect(await neverBoth(...tabs)).toBeGreaterThan(half);
  // Done is not saved yet. Whoever closes a page that is still saving loses what was done last.
  await allRest(...tabs);
  const all = await later(...tabs);
  for (const name of done) expect(all).toContain(`\\"${name}\\"`);
  console.log(`${done.length} were done, ${refused} were refused, none is lost`);
});

test("after it went back and forth both show the same, and that is what is saved", async ({
  page,
}) => {
  test.setTimeout(60_000 + times(50) * 5000);
  const tabs = await two(page);
  for (let n = 0; n < times(50); n++) {
    const [from, to] = n % 2 ? tabs.toReversed() : tabs;
    if (!from || !to) return;
    await press(to, "Edit here");
    await isHere(to);
    await isIn(from, "tab");
    expect(await add(to, `Hand ${n}`)).toMatch(isDone);
  }
  const last = tabs[times(50) % 2] as Page;
  await isHere(last);
  const is = await files(last);
  expect(is).toContain(`Hand ${times(50) - 1}`);
  for (const page of tabs) await same(page, is);
  await rests(last);
  expect(await later(...tabs)).toBe(is);
});

/** The process of a page: the one that works while this page does. */
async function processOf(page: Page, browser: CDPSession): Promise<number> {
  const all = async () => {
    const { processInfo } = await browser.send("SystemInfo.getProcessInfo");
    const pages = processInfo.filter(({ type }) => type === "renderer");
    return new Map(pages.map(({ id, cpuTime }) => [id, cpuTime]));
  };
  // However busy this computer is, none of the others works as much.
  for (;;) {
    const before = await all();
    await page.evaluate(() => {
      for (const end = performance.now() + 400; performance.now() < end; );
    });
    const now = [...(await all())];
    const worked = now.map(([id, time]) => [id, time - (before.get(id) ?? 0)] as const);
    const [[most, long] = [0, 0], [, next] = [0, 0]] = worked.sort(([, a], [, b]) => b - a);
    if (long > 0.1 && long > 3 * next) return most;
  }
}

test("when the tab that has it dies, the other one goes on by itself", async ({ page }) => {
  test.skip(process.platform === "win32", "a page cannot be killed alone there");
  test.setTimeout(60_000 + times(50) * 20_000);
  let [has, looks] = await two(page);
  const all = page.context().browser();
  if (!all) throw new Error("no browser");
  const browser = await all.newBrowserCDPSession();
  const waits: number[] = [];
  for (let n = 0; n < times(50); n++) {
    expect(await add(has, `Kept ${n}`)).toMatch(isDone);
    await expect(saved(has)).toHaveText("Saved");
    const process = await processOf(has, browser);
    const crash = has.waitForEvent("crash");
    execFileSync("kill", ["-9", String(process)]);
    const begin = performance.now();
    await crash;
    let is = "";
    for (let more = 0; !isDone.test(is); more++) {
      is = await add(looks, `Next ${n} ${more}`);
      expect(performance.now() - begin, is).toBeLessThan(5000);
    }
    waits.push(performance.now() - begin);
    await expect(looks.getByText(`Kept ${n} (`).first()).toBeAttached();
    has.close().catch(() => {});
    [has, looks] = [looks, await another(looks)];
    await isIn(looks, "tab");
  }
  console.log(`the other one goes on after ${Math.max(...waits).toFixed()} ms at most`);
  const now = await files(has);
  for (let n = 0; n < times(50); n++) expect(now).toContain(`Kept ${n}`);
  await same(looks, now);
});

/** Nothing gets into or out of the one that saves for so long. */
const stop = (page: Page, ms: number) =>
  worker(page, "saver").evaluate((ms) => {
    setTimeout(() => {
      for (const end = performance.now() + ms; performance.now() < end; );
    });
  }, ms);

test("a tab that hangs loses its turn, and overwrites nothing when it wakes up", async ({
  page,
}) => {
  const count = Math.max(3, times(10));
  test.setTimeout(60_000 + count * 40_000);
  await watch(page);
  let [has, other] = await two(page);
  const waits: number[] = [];
  for (let n = 0; n < count; n++) {
    const isLate = n % 2 === 0;
    expect(await add(has, `Just ${n}`)).toMatch(isDone);
    await expect(saved(has)).toHaveText("Saved");
    // Mostly it is not in the files yet, and the one that hangs holds the journal.
    if (n % 3 === 2) await rests(has);
    await stop(has, 8000);
    // This one cannot be saved any more.
    if (isLate) expect(await add(has, `Late ${n}`)).toMatch(isDone);
    await press(other, "Edit here");
    await expect(editing(other)).toHaveText("Waiting for the other tab…");
    await isHere(other, 10_000);
    const [asked, got] = (await turnsOf(other)).slice(-2);
    expect([asked?.[1], got?.[1]]).toEqual(["waiting", "here"]);
    waits.push((got?.[0] ?? 0) - (asked?.[0] ?? 0));
    expect(waits.at(-1)).toBeLessThan(5000);
    // It can be saved here too, before anything else is done.
    await expect(saved(other)).toHaveText("Saved");
    expect(await files(other)).toContain(`Just ${n}`);
    expect(await add(other, `Other ${n}`)).toMatch(isDone);
    await expect(saved(other)).toHaveText("Saved");
    const is = await files(other);
    expect(is).not.toContain(`Late ${n}`);
    if (!isLate) {
      await expect(editing(has)).toContainText("Being edited in another tab", { timeout: 10_000 });
      await same(has, is);
    } else {
      await expect(editing(has)).toContainText(TAKEN, { timeout: 10_000 });
      const no = "another tab took this project over";
      expect(await add(has, "No")).toContain(no);
      if (n % 4 === 0) {
        await press(has, "Keep mine as a new project");
        await isHere(has);
        await expect(saved(has)).toHaveText("Saved");
        const mine = await files(has);
        expect(mine).toContain(`Late ${n}`);
        expect(mine).not.toContain(`Other ${n}`);
        expect(await add(has, "Mine")).toMatch(isDone);
        await expect(saved(has)).toHaveText("Saved");
        await has.close();
        has = await another(other);
        // It opens what somebody worked on last, and that was the copy.
        expect(await files(has)).toContain(`Late ${n}`);
        await has.close();
        expect(await add(other, "Again")).toMatch(isDone);
        await expect(saved(other)).toHaveText("Saved");
        has = await another(other);
      } else {
        await press(has, "Follow the other tab");
        await isIn(has, "tab");
        await same(has, is);
      }
    }
    // What the one that woke up wrote is not in there.
    expect(await add(other, `After ${n}`)).toMatch(isDone);
    await same(has, await files(other));
    [has, other] = [other, has];
  }
  console.log(`it goes on without it after ${Math.max(...waits).toFixed()} ms at most`);
  const is = await files(has);
  expect(await later(has, other)).toBe(is);
});

test("what one tab does is seen in the other one, which stays where it is", async ({ page }) => {
  test.setTimeout(60_000 + times(100) * 4000);
  const [has, looks] = await two(page);
  const frame = looks.getByLabel("Frame", { exact: true });
  const play = looks.locator('[data-do="play.toggle"]');
  await frame.fill("40");
  const chosen = looks.getByRole("list", { name: "Entities" }).locator("[aria-pressed]").nth(1);
  await chosen.click();
  await expect(chosen).toHaveAttribute("aria-pressed", "true");
  const states = await said(looks.locator("main"), "data-state");
  const waits: number[] = [];
  const steps = ["make", "change", "undo", "redo", "remove"];
  let [id, before] = ["", await files(has)];
  for (let n = 0; n < times(100); n++) {
    const step = steps[n % steps.length];
    if (step === "make") {
      id = newId("pl");
      await call(has, "placement.drop", { id, scene: SCENE, entity: BOX });
    } else if (step === "change") await add(has, `Seen ${n}`);
    else if (step === "remove") await call(has, "placement.delete", { placement: id });
    else await press(has, step === "undo" ? "Undo" : "Redo");
    const begin = performance.now();
    await expect.poll(() => files(has), { intervals: [20] }).not.toBe(before);
    before = await files(has);
    await same(looks, before, 2000);
    waits.push(performance.now() - begin);
    await expect(frame).toHaveValue("40");
    await expect(chosen).toHaveAttribute("aria-pressed", "true");
  }
  console.log(`it is seen after ${Math.max(...waits).toFixed()} ms at most`);
  // Also while the film plays there.
  await frame.fill("0");
  const plays = await said(play, "aria-pressed");
  await play.click();
  await expect.poll(async () => Number(await frame.inputValue())).toBeGreaterThan(3);
  await add(has, "While it plays");
  await same(looks, await files(has), 2000);
  const at = Number(await frame.inputValue());
  await expect.poll(async () => Number(await frame.inputValue())).toBeGreaterThan(at + 5);
  await expect.poll(plays, { timeout: 20_000 }).toEqual(["true", "false"]);
  await expect(frame).toHaveValue("95");
  expect(await states()).toEqual([]);
});

test("a tab that only looks changes nothing, and can do everything else", async ({
  page,
}, info) => {
  test.setTimeout(120_000);
  const folder = info.outputPath("small");
  cpSync(TWO_SHOTS, folder, { recursive: true });
  const settings = `${folder}/films/fi_01kdvdna01e008000000000001/film.json`;
  const text = readFileSync(settings, "utf8").replace('"order"', '"size":[320,180],"order"');
  writeFileSync(settings, text);
  const [has, looks] = await two(page, folder);
  await rests(has);
  const [is, all] = [await files(has), await disk(has)];
  expect(await add(looks, "No")).toBe(NOT_HERE);
  // Whatever it is that is pressed says why it does nothing.
  await press(looks, "New film");
  await expect(looks.getByText(NOT_HERE.split(" (")[0] ?? "").first()).toBeVisible();
  const canvas = await looks.locator("[data-panel=view] canvas").boundingBox();
  if (!canvas) throw new Error("no picture");
  await looks.mouse.move(canvas.x + canvas.width / 2, canvas.y + canvas.height / 2);
  await looks.mouse.down();
  await looks.mouse.move(canvas.x + 20, canvas.y + 20, { steps: 5 });
  await looks.mouse.up();
  const choosing = looks.waitForEvent("filechooser");
  const added = call(looks, "picture.add").catch(() => "");
  await (await choosing).setFiles("tests/pictures/bricks-color.png");
  expect(await added).toBe(NOT_HERE);
  expect(await files(looks)).toBe(is);

  const { make, pictures } = film(looks);
  await looks.locator('[data-do="export.open"]').click();
  for (const [button, name] of [
    [make, /\.mp4$/],
    [pictures, /\.zip$/],
  ] as const) {
    const coming = looks.waitForEvent("download", { timeout: 60_000 });
    await button.click();
    expect((await coming).suggestedFilename()).toMatch(name);
  }
  const [project] = await Promise.all([
    looks.waitForEvent("download"),
    looks.locator('[data-do="project.download"]').first().click(),
  ]);
  await project.saveAs(info.outputPath("two-shots.zip"));
  execFileSync("unzip", ["-tq", info.outputPath("two-shots.zip")]);
  await expect(saved(looks)).toHaveText("Saved");
  const frames = await call(looks, "film.frames", { film: "fi_01kdvdna01e008000000000001" });
  expect(frames).toContain('"frames":96');
  expect(await disk(has)).toEqual(all);
  // Nothing waits to be saved, so nobody is asked whether to stay.
  const asks: string[] = [];
  looks.on("dialog", (ask) => {
    asks.push(ask.type());
    ask.accept();
  });
  await looks.reload();
  await isIn(looks, "tab");
  expect(asks).toEqual([]);
});

test("a tab that cannot save keeps its turn, and the other one hears why", async ({ page }) => {
  await inSaver(
    page,
    `const {flush}=FileSystemSyncAccessHandle.prototype;
    FileSystemSyncAccessHandle.prototype.flush=function(){
      if(self.full)throw new DOMException("full","QuotaExceededError");flush.call(this)};`,
  );
  const [has, other] = await two(page);
  const full = (full: boolean) =>
    worker(has, "saver").evaluate((full) => Object.assign(self, { full }), full);
  await full(true);
  expect(await add(has, "First")).toMatch(isDone);
  await expect(saved(has)).toContainText("Could not save");
  await press(other, "Edit here");
  await expect(editing(other)).toContainText("it cannot be saved there");
  await expect(editing(other)).toContainText("Being edited in another tab");
  await isHere(has);
  expect(await add(has, "Second")).toMatch(isDone);
  await full(false);
  expect(await add(has, "Third")).toMatch(isDone);
  await expect(saved(has)).toHaveText("Saved");
  await press(other, "Edit here");
  await isHere(other);
  const is = await files(other);
  for (const name of ["First", "Second", "Third"]) expect(is).toContain(`\\"${name}\\"`);
});

test("reloading, going away and back, and another project keep it whole", async ({ page }) => {
  test.setTimeout(120_000);
  const [first, second] = await two(page);
  expect(await add(first, "Before")).toMatch(isDone);
  // Whoever waits gets it from a page that begins again.
  await first.reload();
  await expect(editing(second)).toHaveText("You can edit here now");
  expect(await add(second, "In the second")).toMatch(isDone);
  await expect(editing(second)).toHaveCount(0);
  await isIn(first, "tab");
  await same(first, await files(second));

  await second.goto("about:blank");
  await expect(editing(first)).toHaveText("You can edit here now");
  expect(await add(first, "In the first")).toMatch(isDone);
  await second.goBack();
  await expect(second.locator("main")).toHaveAttribute("data-state", "ready");
  await isIn(second, "tab");
  await same(second, await files(first));

  // Going to another project leaves this one to the other tab, with all that was done just now.
  expect(await add(first, "Just now")).toMatch(isDone);
  const is = await files(first);
  await press(first, "New: 3D");
  await expect(title(first)).toHaveText("Untitled 1");
  await expect(editing(second)).toHaveText("You can edit here now");
  expect(await files(second)).toBe(is);
  await isHere(first);
  expect(await add(first, "Elsewhere")).toMatch(isDone);
  expect(await files(second)).toBe(is);

  // An engine that is gone comes back to the same turn.
  await press(first, "Projects");
  const row = first.locator("[data-project]").filter({ hasText: "Open in another tab" });
  await row.getByRole("button", { name: "Open", exact: true }).click();
  await isIn(first, "tab");
  await same(first, is);
  await call(first, "engine.restart");
  await expect(title(first)).toHaveText("Two shots");
  await isIn(first, "tab");
  expect(await add(first, "No")).toBe(NOT_HERE);
  await press(first, "Edit here");
  await isHere(first);
  expect(await add(first, "Yes")).toMatch(isDone);
  await same(second, await files(first));
});
