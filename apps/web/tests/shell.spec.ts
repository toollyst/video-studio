import { cpSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, type Page, type TestInfo, test } from "@playwright/test";
import { ROOMS } from "../../../packages/editor/src/rooms.ts";
import { again, cardBack } from "./again.ts";
import { allPanels } from "./film.ts";
import { plainly } from "./looks.ts";

const BOX = "[data-now=pl_01kdvdna0ae00800000000000a]";

/** What the entities are called. Beside each name is a button that puts it into the scene. */
const ENTITIES = '[aria-label="Entities"] [aria-pressed]';

let errors: string[] = [];
test.beforeEach(({ context }) => plainly(context));
test.beforeEach(({ page }) => {
  errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
});
test.afterEach(() => expect(errors).toEqual([]));

async function open(page: Page, project = "tests/projects/two-shots") {
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles(project);
  // With a worker that is made slow this alone takes 4.5 s.
  await expect(page.getByLabel("Frame", { exact: true })).toBeVisible({ timeout: 15_000 });
}

/** A copy of a project in which one file is another one. */
function changed(
  info: TestInfo,
  project: string,
  ending: string,
  change: (text: string) => string,
) {
  const folder = info.outputPath("changed");
  cpSync(`tests/projects/${project}`, folder, { recursive: true });
  const names = readdirSync(folder, { recursive: true }).map(String);
  const file = join(folder, names.find((name) => name.endsWith(ending)) ?? "");
  writeFileSync(file, change(readFileSync(file, "utf8")));
  return folder;
}

/** Runs this in every worker before the engine is there. Counts the workers. */
async function inWorkers(page: Page, code: string) {
  const count = { workers: 0 };
  await page.route(/worker-.*\.js$/, async (route) => {
    count.workers++;
    const response = await route.fetch();
    await route.fulfill({ response, body: `${code}\n${await response.text()}` });
  });
  return count;
}

const chooseBox = (page: Page) => page.getByRole("button", { name: "Box (prop)" }).click();
const room = (page: Page, name: string) => page.locator(`[data-room=${name}]`);

/** Waits until the canvas shows this picture, or any other. */
async function shows(page: Page, picture: Buffer, wanted = true) {
  await expect(async () => {
    expect((await page.locator("[data-panel=view] canvas").screenshot()).equals(picture)).toBe(
      wanted,
    );
  }).toPass({ timeout: 10_000 });
}

test("a room only changes which panels are there", async ({ page }) => {
  await open(page);
  await allPanels(page);
  await chooseBox(page);
  await page.getByRole("slider", { name: "Time" }).fill("40");
  await page
    .locator("[data-panel=view] canvas")
    .evaluate((canvas) => canvas.setAttribute("data-first", ""));
  for (const [name, { panels }] of [...Object.entries(ROOMS), ["place", ROOMS.place] as const]) {
    await room(page, name).click();
    await expect(room(page, name)).toHaveAttribute("aria-pressed", "true");
    const there = await page
      .locator("[data-panel]")
      .evaluateAll((all) => all.map((panel) => panel.getAttribute("data-panel")));
    expect(there.sort()).toEqual(["all", "defaults", "top", "view", ...panels].sort());
    await expect(page.locator("[data-panel=view] canvas[data-first]")).toBeVisible();
    await expect(page.getByRole("button", { name: "Undo", exact: true })).toHaveCount(1);
    const has = (panel: string) => (panels as readonly string[]).includes(panel);
    if (has("timeline")) await expect(page.getByLabel("Frame", { exact: true })).toHaveValue("40");
    if (has("values")) await expect(page.getByLabel("Name")).toHaveValue("Box");
    if (has("sounds")) await expect(page.getByText("No track for sounds yet")).toBeVisible();
  }
});

test("everything in a project is in the lists", async ({ page }) => {
  // What `kino info` says about it, which is checked where that is.
  const info = JSON.parse(readFileSync("tests/info/eight-placed.json", "utf8"));
  await open(page, "tests/projects/eight-placed");
  await expect(page.getByRole("status")).toHaveText(info.name);
  const list = (name: string) => page.getByRole("list", { name }).getByRole("listitem");
  const rows = page.locator("[role=tree] [aria-selected]");
  await expect(page.locator(ENTITIES)).toHaveText([
    "Floor (background)",
    "Crate (prop)",
    "Ball (prop)",
    "Camera A (camera)",
    "Camera B (camera)",
  ]);
  await expect(page.locator(ENTITIES)).toHaveCount(info.entities);
  await expect(page.getByRole("heading", { name: "In 001 Yard" })).toBeVisible();
  await expect(rows).toHaveText([
    "Camera A (camera)",
    "Camera B (camera)",
    "Floor",
    "Crate",
    "Crate",
    "Top crate",
    "Ball",
    "Ball",
  ]);
  await expect(rows).toHaveCount(info.placements);
  await expect(rows.filter({ hasText: "(camera)" })).toHaveCount(info.cameras);
  await expect(list("Scenes")).toHaveCount(info.scenes);
  await expect(page.locator("[data-shot]")).toHaveCount(info.shots);
  await expect(page.getByRole("slider", { name: "Time" })).toHaveAttribute(
    "max",
    `${info.films[0].frames - 1}`,
  );

  // Another project begins at its beginning.
  await page.getByRole("slider", { name: "Time" }).fill("40");
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.getByRole("status")).toHaveText("Two shots");
  await expect(page.getByLabel("Frame", { exact: true })).toHaveValue("0");
});

test("the time can be dragged faster than pictures come, and the last one stays", async ({
  page,
}) => {
  await page.addInitScript(() => {
    const send = Worker.prototype.postMessage;
    Object.assign(window, { pictures: 0 });
    Worker.prototype.postMessage = function (this: Worker, ...all: unknown[]) {
      if ((all[0] as { do: string }).do === "lookFilm") (window as never as Counted).pictures++;
      return send.apply(this, all as Parameters<typeof send>);
    };
  });
  const canvas = page.locator("[data-panel=view] canvas");
  const at70 = /^now: 5\.78, /;
  await open(page);
  await chooseBox(page);
  await expect(page.locator(BOX)).toContainText("now: -10.00");
  const begin = await canvas.screenshot();
  const before = await page.evaluate(() => (window as never as Counted).pictures);
  await page.getByRole("slider", { name: "Time" }).evaluate(async (slider: HTMLInputElement) => {
    // The page overwrites `value` on the element itself to notice what a program puts in.
    const put = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
    for (let n = 1; n <= 200; n++) {
      put?.call(slider, n === 200 ? 70 : (n * 37) % 96);
      slider.dispatchEvent(new Event("input", { bubbles: true }));
      await new Promise((next) => {
        const { port1, port2 } = new MessageChannel();
        port1.onmessage = next;
        port2.postMessage(0);
      });
    }
  });
  await expect(page.locator(BOX)).toHaveText(at70);
  const asked = (await page.evaluate(() => (window as never as Counted).pictures)) - before;
  expect(asked).toBeGreaterThan(1);
  expect(asked).toBeLessThan(200);
  const dragged = await canvas.screenshot();

  // The browser kept the project.
  await page.goto("/");
  await chooseBox(page);
  await page.getByLabel("Frame", { exact: true }).fill("70");
  await expect(page.locator(BOX)).toHaveText(at70);
  await shows(page, begin, false);
  await shows(page, dragged);
});
type Counted = { pictures: number };

/** The canvas on the page and how many points it really has. The engine has to say the same. */
async function picture(page: Page) {
  const is = await page
    .locator("[data-panel=view] canvas")
    .evaluate((canvas: HTMLCanvasElement) => {
      const { width, height } = canvas.getBoundingClientRect();
      const { width: across, height: down } = canvas;
      return { width, height, across, down, scale: devicePixelRatio, said: canvas.dataset.size };
    });
  expect(is.said).toBe(`${is.across}x${is.down}`);
  return is;
}

/** No panel covers another, and the picture has as many points as the canvas covers. */
async function fits(page: Page, scale: number) {
  const { boxes, width, height } = await page.evaluate(() => {
    const panels = [...document.querySelectorAll("[data-panel]")];
    const boxes = panels.map((panel) => {
      const { left, top, right, bottom } = panel.getBoundingClientRect();
      return { left, top, right, bottom };
    });
    return { boxes, width: innerWidth, height: innerHeight };
  });
  expect(boxes).toHaveLength(9);
  for (const [at, a] of boxes.entries()) {
    expect(Math.min(a.left, a.top)).toBeGreaterThanOrEqual(0);
    expect(a.right).toBeLessThanOrEqual(width);
    expect(a.bottom).toBeLessThanOrEqual(height);
    for (const b of boxes.slice(at + 1)) {
      const across = Math.min(a.right, b.right) - Math.max(a.left, b.left);
      const down = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
      expect(Math.min(across, down)).toBeLessThanOrEqual(0.01);
    }
  }
  await expect(async () => {
    const is = await picture(page);
    expect(is.scale).toBe(scale);
    expect(Math.abs(is.across - is.width * scale)).toBeLessThanOrEqual(1);
    expect(Math.abs(is.down - is.height * scale)).toBeLessThanOrEqual(1);
    expect(Math.abs(is.down - (is.across * 1080) / 1920)).toBeLessThanOrEqual(1);
  }).toPass({ timeout: 10_000 });
  return width;
}

test("in a window of any width everything has its place", async ({ page }) => {
  await open(page);
  await allPanels(page);
  for (const width of [1024, 1280, 1920, 3840]) {
    await page.setViewportSize({ width, height: 900 });
    expect(await fits(page, 1)).toBe(width);
  }
});

test("a screen with finer points gets more of them", async ({ playwright, launchOptions }) => {
  // A page that only pretends to have finer points tells the canvas something else.
  const finer = ["--force-device-scale-factor=2", "--window-size=1280,1000"];
  const args = [...(launchOptions.args ?? []), ...finer];
  const browser = await playwright.chromium.launch({ ...launchOptions, args });
  const page = await browser.newPage({ viewport: null });
  await plainly(page.context());
  await open(page);
  await allPanels(page);
  expect(await fits(page, 2)).toBe(1280);
  await browser.close();
});

test("a film that is higher than wide is shown that way", async ({ page }, info) => {
  const size = '"size": [1080, 1920],\n  "order"';
  const high = changed(info, "two-shots", "film.json", (film) => film.replace('"order"', size));
  await open(page, high);
  await expect(async () => {
    const is = await picture(page);
    expect(is.down).toBeGreaterThan(260);
    expect(Math.abs(is.across - (is.down * 1080) / 1920)).toBeLessThanOrEqual(1);
    expect(Math.abs(is.down - is.height)).toBeLessThanOrEqual(1);
  }).toPass({ timeout: 10_000 });
});

test("a slow picture keeps no button waiting", async ({ page }, info) => {
  const slow = `{const say=self.postMessage.bind(self);self.postMessage=(m,...a)=>{
    const end=performance.now()+300;while(performance.now()<end);say(m,...a)}}`;
  const slowed = await inWorkers(page, slow);
  await open(page);
  await page.getByRole("slider", { name: "Time" }).fill("30");
  const times = await page.evaluate(async () => {
    const times: { changed: number; painted: number }[] = [];
    for (let n = 0; n < 20; n++) {
      const to = n % 2 ? "place" : "move";
      const slider = document.querySelector<HTMLInputElement>("input[type=range]");
      slider?.stepUp();
      slider?.dispatchEvent(new Event("change", { bubbles: true }));
      const begin = performance.now();
      document.querySelector<HTMLButtonElement>(`[data-room=${to}]`)?.click();
      while (!!document.querySelector("[data-panel=library]") !== (to === "place")) {
        await new Promise((later) => setTimeout(later));
      }
      const changed = performance.now() - begin;
      await new Promise((next) => requestAnimationFrame(next));
      times.push({ changed, painted: performance.now() - begin });
    }
    return times;
  });
  expect(slowed.workers).toBe(1);
  await expect(page.getByLabel("Frame", { exact: true })).toHaveValue("50");
  expect(Math.max(...times.map(({ changed }) => changed))).toBeLessThan(50);
  const painted = Math.max(...times.map(({ painted }) => painted));
  info.annotations.push({ type: "until the screen follows", description: `${painted} ms` });
});

/**
 * How many milliseconds the processor worked on the longest piece of what the page itself does.
 * What else runs on this computer makes a clock on the wall go on, and not this one.
 */
function longestWork(trace: Buffer): number {
  type Event = { ph: string; name: string; pid: number; tid: number; tdur?: number; args?: object };
  const { traceEvents: all }: { traceEvents: Event[] } = JSON.parse(trace.toString());
  const threads = all.filter(
    ({ name, args }) =>
      name === "thread_name" && (args as { name?: string }).name === "CrRendererMain",
  );
  const mine = new Set(threads.map(({ pid, tid }) => `${pid} ${tid}`));
  const works = all.filter(({ ph, pid, tid }) => ph === "X" && mine.has(`${pid} ${tid}`));
  return Math.max(0, ...works.map(({ tdur = 0 }) => tdur / 1000));
}

test("thousands of things in a scene do not slow down a hand", async ({ page, browser }, info) => {
  // What is measured here is how long single things take, not all of it.
  test.setTimeout(90_000);
  // Cameras, because no picture gets slower by them.
  const cameras = Array.from({ length: 20_000 }, (_, n) => {
    const id = `pl_01kdvdna0h${String(n).padStart(16, "0")}`;
    return `{"id":"${id}","entity":"en_01kdvdna07e008000000000007","order":"a8"}\n`;
  });
  // Nor by shadows: what is counted is until the picture is painted too.
  const add = (placements: string) =>
    placements.replace(/^(\{"id".*)\}$/gm, '$1,"show":{"shadow":false}}') + cameras.join("");
  const many = changed(info, "eight-placed", "placements.jsonl", add);
  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  const longest: number[] = [];
  for (const again of [false, true]) {
    await browser.startTracing(page, { categories: ["-*", "toplevel", "devtools.timeline"] });
    // Nothing is looked for by its label or role here. That alone makes such a long page slow.
    if (again) await page.reload();
    else await page.locator('[data-do="project.open"]').setInputFiles(many);
    // How long it takes is not what counts here, and the first time it can be a while.
    const all = page.locator("[role=tree] > div");
    await expect(all).toHaveCSS("height", `${20_010 * 24}px`, { timeout: 20_000 });
    await expect(page.locator('[aria-label="Frame"]')).toBeVisible();
    await expect(page.locator("[data-saved]")).toHaveText("Saved");
    longest.push(longestWork(await browser.stopTracing()));
  }
  const busy = await page.evaluate(async () => {
    /**
     * How long the editor works on this, without what the browser does then. The fastest of
     * many, because everything else that runs on this computer only makes it slower.
     */
    const after = async (does: (n: number) => void, many = 9) => {
      const times: number[] = [];
      for (let n = 0; n < many; n++) {
        const begin = performance.now();
        does(n);
        // React changes the page right after the event.
        await null;
        times.push(performance.now() - begin);
        await new Promise((later) => setTimeout(later, 100));
      }
      return Math.min(...times);
    };
    const slider = document.querySelector<HTMLInputElement>("input[type=range]");
    const rows = document.querySelectorAll<HTMLElement>("[role=tree] [aria-selected]");
    const time = await after(() => {
      slider?.stepUp();
      slider?.dispatchEvent(new Event("change", { bubbles: true }));
    }, 30);
    const choosing = await after((n) => rows[n]?.click());
    const room = (name: string) => document.querySelector<HTMLElement>(`[data-room=${name}]`);
    const [rooms, begin] = [[] as number[], () => performance.now()];
    for (let n = 0; n < 6; n++) {
      const began = begin();
      room(n % 2 ? "place" : "move")?.click();
      // Until it is painted, because the browser has to put all of it somewhere too.
      await new Promise((next) => requestAnimationFrame(() => setTimeout(next)));
      rooms.push(begin() - began);
      await new Promise((later) => setTimeout(later, 100));
    }
    const list = document.querySelector("[role=tree]");
    const [scrolling, made] = [[] as number[], new Set<number>()];
    // The cameras are the last group there is. To look for the style of a line would be slow.
    const [camera] = [...document.querySelectorAll<HTMLElement>("[aria-posinset]")].slice(-1);
    const above = Number.parseInt(camera?.style.top ?? "", 10) / 24 - Number(camera?.ariaPosInSet);
    // All of it in two hundred steps, and none of them leads to a line that is there already.
    for (let n = 1; list && n <= 200; n++) {
      const began = begin();
      list.scrollTop = (n / 200) * (list.scrollHeight - list.clientHeight);
      list.dispatchEvent(new Event("scroll"));
      const first = `[aria-posinset="${Math.floor(list.scrollTop / 24) - above}"]`;
      while (!list.querySelector(first)) {
        // A timer would wait four thousandths each time.
        await new Promise((next) => {
          const { port1, port2 } = new MessageChannel();
          port1.onmessage = next;
          port2.postMessage(0);
        });
      }
      scrolling.push(begin() - began);
      made.add(document.querySelectorAll("[role=treeitem]").length);
      await new Promise((next) => requestAnimationFrame(next));
    }
    scrolling.sort((a, b) => a - b);
    const last = document.querySelector<HTMLElement>("[role=treeitem]:last-child")?.style.top;
    const [scrolled, seldom, most] = [scrolling[99], scrolling[189], Math.max(...made)];
    return { time, choosing, room: Math.min(...rooms), scrolled, seldom, most, last };
  });
  info.annotations.push({ type: "busy", description: JSON.stringify({ longest, ...busy }) });
  await expect(page.locator('[aria-label="Frame"]')).toHaveValue("30");
  // What was chosen is still there, although it is far away by now.
  await expect(page.locator("[role=treeitem][aria-selected=true]")).toHaveCount(1);
  expect(busy.last).toBe(`${20_009 * 24}px`);
  expect(busy.most).toBeLessThan(200);
  // Half of them, within one of 60 pictures a second. It is 3 where nothing else runs, and up to
  // twice as much on the computers that test all of it.
  expect(busy.scrolled).toBeLessThan(16);
  expect(busy.room).toBeLessThan(100);
  expect(busy.time).toBeLessThan(10);
  // When something was changed there, and there is nothing to be seen, this says so.
  expect(Math.min(...longest)).toBeGreaterThan(10);
  // It is about 350, and all others are a good deal less than what they may be too.
  expect(Math.max(...longest)).toBeLessThan(1500);
  expect(busy.choosing).toBeLessThan(100);
});

test("the edges can be dragged, and this device remembers where they are", async ({ page }) => {
  await open(page);
  const left = page.locator("aside").first();
  const drag = async (by: number) => {
    const box = await page.locator("[data-edge=left]").boundingBox();
    const [x, y] = [(box?.x ?? 0) + 3, (box?.y ?? 0) + 50];
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + by, y, { steps: 5 });
    await page.mouse.up();
  };
  await expect(left).toHaveCSS("width", "237px");
  await drag(60);
  await expect(left).toHaveCSS("width", "297px");
  await open(page);
  await expect(left).toHaveCSS("width", "297px");
  await drag(500);
  await expect(left).toHaveCSS("width", "360px");
  await page.evaluate(() => localStorage.setItem("kopfkino.sizes", '{"left":"x"}'));
  await open(page);
  await expect(left).toHaveCSS("width", "237px");
});

test("a stopped engine starts again with everything that was done", async ({ page, browser }) => {
  await open(page);
  await chooseBox(page);
  await page.getByRole("slider", { name: "Time" }).fill("40");
  const [name, x] = [page.getByLabel("Name"), page.getByLabel("x", { exact: true })];
  await name.fill("Crate");
  await name.press("Enter");
  await expect(page.getByRole("button", { name: "Crate (prop)" })).toBeVisible();
  await x.fill("-7");
  await x.press("Enter");
  await expect(page.locator(BOX)).toContainText("now: 1.03,");
  await x.fill("-6");
  await x.press("Enter");
  await expect(page.locator(BOX)).toContainText("now: 2.03,");
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(page.locator(BOX)).toContainText("now: 1.03,");
  const before = await page.locator("[data-panel=view] canvas").screenshot();

  const [main, restart] = [page.locator("main"), page.getByRole("button", { name: "Restart" })];
  const crash = async () => (await browser.newBrowserCDPSession()).send("Browser.crashGpuProcess");
  const stops = () =>
    page
      .workers()
      .findLast((worker) => worker.url().includes("/worker-"))
      ?.evaluate(() => self.postMessage({ broken: "a test" }));
  await cardBack(page, crash);
  await shows(page, before);
  await again(page, async () => stops());
  await shows(page, before);
  await cardBack(page, crash);
  await shows(page, before);
  // Without its file there is no engine. Nothing is lost.
  await page.route(/worker-.*\.js$/, (route) => route.abort());
  await stops();
  await expect(page.getByRole("alert")).toContainText("the engine stopped");
  await expect(main).toHaveAttribute("data-state", "failed");
  await page.unroute(/worker-.*\.js$/);
  await restart.click();
  await expect(main).toHaveAttribute("data-state", "ready");
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Crate (prop)" })).toBeVisible();
  await expect(name).toHaveValue("Crate");
  await expect(page.getByLabel("Frame", { exact: true })).toHaveValue("40");
  await shows(page, before);
  await page.getByRole("button", { name: "Redo" }).click();
  await expect(page.locator(BOX)).toContainText("now: 2.03,");
  // The browser itself writes down that the card and the file were gone.
  errors = [];
});

/** The browser still has the page of before, and the server only the files of the new one. */
async function older(page: Page, file: RegExp) {
  const is = { old: true, pages: 0 };
  await page.route(file, (route) => (is.old ? route.fulfill({ status: 404 }) : route.fallback()));
  await page.route("/", async (route) => {
    const isPage = route.request().resourceType() === "document";
    if (isPage && ++is.pages > 1) is.old = false;
    if (isPage || !is.old) return route.fallback();
    const response = await route.fetch();
    const body = (await response.text()).replaceAll("/index-", "/index-new-");
    await route.fulfill({ response, body });
  });
  return is;
}

for (const file of [/\/index-.*\.js$/, /\/worker-.*\.js$/, /\/kino.*\.wasm$/, /\/saver-.*\.js$/]) {
  test(`a page gets its newer version when this is gone: ${file.source}`, async ({ page }) => {
    const is = await older(page, file);
    await page.goto("/");
    await expect(page.locator("[data-saved=saved]")).toBeVisible();
    await expect(page.getByRole("alert")).toHaveCount(0);
    expect(is.pages).toBe(2);
    // The browser itself writes down that the file was gone.
    errors = [];
  });
}

test("a page in use only says that there is a newer version", async ({ page }) => {
  await open(page);
  const is = await older(page, /\/worker-.*\.js$/);
  await page
    .workers()
    .find((worker) => worker.url().includes("/worker-"))
    ?.evaluate(() => self.postMessage({ broken: "a test" }));
  await expect(page.getByRole("alert")).toContainText("There is a newer version of this page");
  expect(is.pages).toBe(0);
  errors = [];
});

test("an engine that never came says nothing about saving", async ({ page }) => {
  const worker = /worker-.*\.js$/;
  await page.route(worker, (route) => route.abort());
  await page.goto("/");
  await expect(page.getByRole("alert")).toContainText("the engine stopped");
  await page.getByRole("button", { name: "Restart" }).click();
  await expect(page.getByRole("alert")).toContainText("the engine stopped");
  await page.waitForTimeout(500);
  await expect(page.locator("[data-saved]")).toHaveCount(0);
  await page.unroute(worker);
  await page.getByRole("button", { name: "Restart" }).click();
  await expect(page.locator("[data-saved=saved]")).toBeVisible();
  errors = [];
});

test("the graphics card can go away again and again", async ({ page }) => {
  test.setTimeout(90_000);
  // The engine gives away its card, which is there without asking anybody.
  await inWorkers(
    page,
    `{const {requestDevice}=GPUAdapter.prototype;
      GPUAdapter.prototype.requestDevice=async function(...all){
        return self.card=await requestDevice.apply(this,all)}}`,
  );
  // Nothing can be saved here, so all that was done is only in this page.
  await page.route(/saver-.*\.js$/, async (route) => {
    const response = await route.fetch();
    const none = "navigator.storage.getDirectory=()=>Promise.reject(new Error('no'));";
    await route.fulfill({ response, body: `${none}\n${await response.text()}` });
  });
  await open(page);
  await chooseBox(page);
  const name = page.getByLabel("Name");
  for (const is of ["Crate", "Case"]) {
    await name.fill(is);
    await name.press("Enter");
    await expect(page.getByRole("button", { name: `${is} (prop)` })).toBeVisible();
  }
  await page.getByRole("slider", { name: "Time" }).fill("40");
  await expect(page.locator(BOX)).toContainText("now: -1.97,");
  await page.evaluate(() => Object.assign(window, { same: true }));
  const before = await page.locator("[data-panel=view] canvas").screenshot();
  const said: string[] = [];
  for (let n = 0; n < 5; n++) {
    const engine = page.workers().findLast((worker) => worker.url().includes("/worker-"));
    const lose = () => engine?.evaluate(() => Reflect.get(self, "card").destroy());
    await cardBack(page, async () => {
      await lose();
      if (n < 2) return;
      said.push((await page.locator("[data-card=gone][role=alert]").textContent()) ?? "");
    });
    // The third time it asks whether less should be drawn, which takes some room.
    if (n === 2) await page.getByRole("button", { name: "Leave it as it is" }).click();
    await expect(page.getByRole("alert")).toHaveCount(0);
    await expect(name).toHaveValue("Case");
    await expect(page.getByLabel("Frame", { exact: true })).toHaveValue("40");
    await shows(page, before);
  }
  expect(said.map((why) => /again in (\d) s/.exec(why)?.[1])).toEqual(["1", "2", "4"]);
  expect(said[0]).toMatch(/^Getting the graphics card back\. .* It stopped: ./);
  expect(await page.evaluate(() => Reflect.get(window, "same"))).toBe(true);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(name).toHaveValue("Crate");
  await page.screenshot({ path: test.info().outputPath("after-five.png") });
  // The browser itself writes down that it was not saved.
  errors = [];
});

test("an engine that breaks down starts again too", async ({ page }) => {
  // The second command stops in the middle, the way it is when something in the engine panics.
  const breaks = `{const begin=WebAssembly.instantiateStreaming;let n=0;
    WebAssembly.instantiateStreaming=async(...all)=>{const {module,instance}=await begin(...all);
    const run=(...a)=>{if(++n===2)throw new WebAssembly.RuntimeError("unreachable");
      return instance.exports.engine_run(...a)};
    return {module,instance:{exports:{...instance.exports,engine_run:run}}}}}`;
  await inWorkers(page, breaks);
  await open(page);
  await chooseBox(page);
  const [name, x] = [page.getByLabel("Name"), page.getByLabel("x", { exact: true })];
  await name.fill("Crate");
  await name.press("Enter");
  await expect(page.getByRole("button", { name: "Crate (prop)" })).toBeVisible();
  await x.fill("-7");
  await again(page, () => x.press("Enter"));
  await expect(page.getByRole("alert")).toContainText("The last thing you did may be missing");
  await expect(name).toHaveValue("Crate");
  await expect(x).toHaveValue("-10");
});

test("an engine that breaks down twice so soon waits for somebody", async ({ page }) => {
  await open(page);
  const breaks = () => {
    const engine = page.workers().findLast((worker) => worker.url().includes("/worker-"));
    return engine?.evaluate(() => self.postMessage({ broken: "it fell over" }));
  };
  await again(page, async () => breaks());
  await breaks();
  const main = page.locator("main");
  await expect(main).toHaveAttribute("data-state", "failed");
  await expect(page.getByRole("alert")).toContainText("the engine stopped: it fell over");
  await page.waitForTimeout(1000);
  await expect(main).toHaveAttribute("data-state", "failed");
  await page.getByRole("button", { name: "Restart" }).click();
  await expect(main).toHaveAttribute("data-state", "ready");
  await expect(page.getByRole("button", { name: "Box (prop)" })).toBeVisible();
});

test("the values are those of what is chosen", async ({ page }) => {
  await open(page);
  const [name, x] = [page.getByLabel("Name"), page.getByLabel("x", { exact: true })];
  await page.getByRole("slider", { name: "Time" }).fill("40");
  await chooseBox(page);
  await expect(name).toHaveValue("Box");
  await expect(page.locator(BOX)).toContainText("now: -1.97,");
  const here = page.getByRole("tree", { name: "In this scene" });
  await here.getByRole("treeitem", { name: "Camera B (camera)" }).click();
  await expect(name).toHaveValue("Camera B");
  await expect(x).toHaveValue("12");
  await expect(page.getByLabel("turn y", { exact: true })).toHaveValue("60");
  // Nothing gets a camera to be bigger.
  await expect(page.getByLabel("size", { exact: true })).toHaveCount(0);
  await here.getByRole("treeitem", { name: "Box" }).click();
  await expect(name).toHaveValue("Box");
  await expect(x).toHaveValue("-10");
  await expect(page.locator(BOX)).toContainText("now: -1.97,");
});
