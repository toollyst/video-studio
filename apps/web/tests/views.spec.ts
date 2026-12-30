import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { type Browser, expect, type Locator, type Page, test } from "@playwright/test";
import type { Views } from "../../../packages/api/src/types.ts";
import { again, cardBack } from "./again.ts";
import { plainly } from "./looks.ts";

const PROJECT = "tests/projects/two-shots";
const FILM = "fi_01kdvdna01e008000000000001";
const SCENE = "sc_01kdvdna02e008000000000002";
const [CAMERA, OTHER] = ["pl_01kdvdna0ce00800000000000c", "pl_01kdvdna0de00800000000000d"];
const [BOX, BALL] = ["en_01kdvdna05e008000000000005", "en_01kdvdna06e008000000000006"];
/** How often one picture gets another size. */
const SIZES = process.env.KINO_LONG ? 1000 : 100;

let errors: string[] = [];
const listen = (page: Page) => {
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
};
// Which pictures are drawn, and when. How good they are belongs to other tests.
test.beforeEach(({ context }) => plainly(context));
test.use({
  viewport: { width: 1600, height: 1000 },
  // With DEBUG=pw:browser it says why a graphics card was lost.
  launchOptions: [
    ({ launchOptions }, use) =>
      use({
        ...launchOptions,
        args: [...(launchOptions.args ?? []), "--enable-logging=stderr", "--v=1"],
      }),
    { scope: "worker" },
  ],
});
test.beforeEach(async ({ page }) => {
  errors = [];
  listen(page);
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles(PROJECT);
  await expect(page.getByLabel("Frame", { exact: true })).toBeVisible();
});
test.afterEach(() => expect(errors).toEqual([]));

/**
 * How far two pictures are apart at most and in how many values, and how much of the first is not
 * like its corner.
 */
async function compare(page: Page, first: Buffer, second: Buffer) {
  const both = [first, second].map((picture) => picture.toString("base64"));
  return page.evaluate(async (both) => {
    const read = async (text: string) => {
      const bytes = Uint8Array.from(atob(text), (letter) => letter.charCodeAt(0));
      const picture = await createImageBitmap(new Blob([bytes]));
      const { width, height } = picture;
      const to = new OffscreenCanvas(width, height).getContext("2d");
      to?.drawImage(picture, 0, 0);
      return { size: `${width}x${height}`, points: to?.getImageData(0, 0, width, height).data };
    };
    const [a, b] = [await read(both[0] ?? ""), await read(both[1] ?? "")];
    if (!a.points || !b.points || a.size !== b.size) throw new Error(`${a.size}, ${b.size}`);
    let [most, apart, others] = [0, 0, 0];
    for (const [n, value] of a.points.entries()) {
      const by = Math.abs(value - (b.points[n] ?? 0));
      most = Math.max(most, by);
      if (by > 1) apart++;
      if (n % 4 === 0 && Math.abs(value - (a.points[0] ?? 0)) > 8) others++;
    }
    return { most, apart, colorful: others / (a.points.length / 4) };
  }, both);
}

/**
 * Without the buttons that lie over it, which look different once they were pressed, and without
 * the names in a plan. The browser does not draw such letters and lines the same every time.
 */
const shot = (canvas: Locator) =>
  canvas.screenshot({
    style: "[data-panel=small] > * + *, [data-marks] { visibility: hidden }",
  });

/** Waits until this shows the same picture, or until it is another one. */
async function shows(page: Page, canvas: Locator, picture: Buffer, wanted = true) {
  let now = picture;
  const same = async () => {
    now = await shot(canvas);
    // The browser can leave a point or two of letters that are hidden for the picture.
    expect((await compare(page, now, picture)).apart <= 20).toBe(wanted);
  };
  try {
    await expect(same).toPass({ timeout: 10_000, intervals: [50] });
  } catch (why) {
    // Without these nobody could see what is different.
    for (const [name, is] of Object.entries({ wanted: picture, shown: now })) {
      writeFileSync(test.info().outputPath(`${name}.png`), is);
    }
    throw why;
  }
}

const view = (page: Page, id: string) => page.locator(`[data-view=${id}]`);
const stamp = async (canvas: Locator) => Number(await canvas.getAttribute("data-stamp"));
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();

/** What the engine says is on screen, asked for the way anybody can. */
async function views(page: Page): Promise<Views> {
  const command = page.getByLabel("Command", { exact: true });
  if (!(await command.isVisible())) await page.locator('[data-do="all.show"]').click();
  // Another one first, so that the last answer is gone.
  for (const name of ["engine.card", "engine.views"]) await command.selectOption(name);
  await press(page, "Do");
  const answer = page.getByLabel("Answer");
  await expect(answer).not.toBeEmpty();
  return JSON.parse(await answer.innerText());
}

/** Opens the second window for one of these. */
async function second(page: Page, shows: "Picture" | "Timeline" | "Library") {
  const opened = page.waitForEvent("popup");
  await page.getByText("Second window", { exact: true }).click();
  await press(page, shows);
  const there = await opened;
  listen(there);
  return there;
}

type Heard = { ok: boolean; why?: string; value: string; views?: Views };
type Own = { ask: (ask: object, canvas?: OffscreenCanvas) => Promise<Heard>; played: Views[] };
const LOOK = { do: "look", scene: SCENE, camera: CAMERA, placements: [], flicks: 0 };

/** One more engine beside the one of the page, with nothing on screen but what is asked for. */
async function own(page: Page) {
  const url =
    page
      .workers()
      .find((worker) => /\/worker-/.test(worker.url()))
      ?.url() ?? "";
  const names = readdirSync(PROJECT, { recursive: true }).map(String);
  const files = names
    .filter((name) => /\.jsonl?$/.test(name))
    .map((path) => ({ path, text: readFileSync(join(PROJECT, path), "utf8") }));
  await page.evaluate(
    async ({ url, files }) => {
      const worker = new Worker(url, { type: "module" });
      const waiting: ((heard: Heard) => void)[] = [];
      const played: Views[] = [];
      worker.onmessage = ({ data }) => {
        if ("ok" in data) waiting.shift()?.(data);
        else if (data.views) played.push(data.views);
        else if ("small" in data) Object.assign(window, { small: true });
        else if (!("jobs" in data || "written" in data)) console.error(JSON.stringify(data));
      };
      const ask: Own["ask"] = (ask, ...more) =>
        new Promise((heard) => {
          waiting.push(heard);
          worker.postMessage(ask, more as Transferable[]);
        });
      const { port1, port2 } = new MessageChannel();
      const told: string[] = [];
      port2.onmessage = ({ data }) => {
        told.push(data.do);
        if (data.do === "finish") port2.postMessage({ failed: "no" });
      };
      Object.assign(window, { ask, played, told });
      const start = { do: "start", saver: port1, lock: "own" };
      await ask(start, port1 as never);
      const bytes = files.map(({ path, text }) => ({
        path,
        bytes: new TextEncoder().encode(text),
      }));
      const { ok, why } = await ask({ do: "open", files: bytes, lose: true });
      if (!ok) throw new Error(why);
      document.body.replaceChildren();
    },
    { url, files },
  );
  const add = (id: string, change = {}) =>
    page.evaluate(
      async ({ id, change }) => {
        const canvas = document.createElement("canvas");
        canvas.dataset.own = id;
        canvas.style.cssText = "display:block;width:640px;height:360px";
        document.body.append(canvas);
        const quality = { points: 1, samples: 1, ways: 0, pictures: 1 };
        const usual = { what: "filmed", from: null, quality, hidden: false, size: [640, 360] };
        const offscreen = canvas.transferControlToOffscreen();
        const added = { do: "addView", view: { ...usual, ...change, id }, canvas: offscreen };
        const { ok, why } = await (window as never as Own).ask(added, offscreen);
        if (!ok) throw new Error(why);
      },
      { id, change },
    );
  /** Asks for one after another. */
  const ask = (asks: object[]) =>
    page.evaluate(async (asks) => {
      const heard: Heard[] = [];
      for (const one of asks) heard.push(await (window as never as Own).ask(one));
      return heard;
    }, asks);
  return { add, ask, canvas: (id: string) => page.locator(`[data-own=${id}]`) };
}

test("what was given out as a file is only that when nothing happened since", async ({ page }) => {
  const { ask } = await own(page);
  const command = '{"name":"project.rename","args":{"name":"New"},"by":"pe_me"}';
  const run = { do: "run", command };
  const given = async (asks: object[]) => {
    await ask(asks);
    // What the engine tells comes on its own way.
    await page.waitForTimeout(200);
    return page.evaluate(() => {
      const told = Reflect.get(window, "told") as string[];
      return told.splice(0).filter((one) => one === "exported").length;
    });
  };
  expect(await given([run, { do: "files" }])).toBe(0);
  expect(await given([{ do: "exported" }])).toBe(1);
  expect(await given([{ do: "files" }, run, { do: "exported" }])).toBe(0);
  expect(await given([{ do: "files" }, { do: "exported" }])).toBe(1);
});

test("four views always show the same moment, which is worked out once", async ({ page }) => {
  const { add, ask } = await own(page);
  // Five hundred pictures that a processor draws, and this is not about how they look.
  const size = [160, 90];
  await add("main", { size });
  const [one] = await ask([LOOK]);
  await add("other", { size, from: OTHER });
  await add("above", { size, what: "above" });
  await add("box", { size, what: { entity: BOX } });
  const all = await ask(Array.from({ length: 100 }, (_, n) => ({ ...LOOK, flicks: n * 2e7 })));
  // This one is only there when the card is done with all the others.
  await ask([{ do: "wantSmall", all: [{ of: { entity: BOX } }] }]);
  await page.waitForFunction(() => "small" in window);
  const [last] = await ask([
    { do: "play", command: `{"name":"play.toggle","args":{"film":"${FILM}"}}` },
  ]);
  expect(last?.ok).toBe(true);
  const pictures = () => page.evaluate(() => (window as never as Own).played);
  await expect.poll(async () => (await pictures()).length).toBeGreaterThan(5);
  await ask([{ do: "play", command: '{"name":"play.stop"}' }]);
  const played = await pictures();

  // What is on the card is there once, however many show it.
  expect(one?.views?.shapes.bytes).toBeGreaterThan(0);
  expect(all.at(-1)?.views?.shapes).toEqual(one?.views?.shapes);
  const said = all.map(({ views }) => views);
  for (const views of [...said, ...played]) {
    expect(views?.views.map(({ stamp, say }) => [stamp, say])).toEqual(
      Array.from({ length: 4 }, () => [views?.stamp, null]),
    );
  }
  expect(said.map((views) => views?.evaluated)).toEqual(said.map((views) => views?.stamp));
  expect(said.map((views) => views?.stamp)).toEqual(said.map((_, n) => n + 2));
});

test("it says what is drawn, and what stands still is ready", async ({ page }) => {
  const said = page.getByText(/^\d+ × \d+: [\d,]+ triangles in \d+ draws/);
  await expect(said).toHaveCount(0);
  await page.getByText("What is drawn", { exact: true }).click();
  // The floor and the ball, and the box that drives.
  await expect(said.first()).toContainText(
    "2 standing still, 1 that may move, 0 of them not in the picture, 0 hidden behind others",
  );
  await expect(said.first()).toContainText(
    /On the card: [\d.]+ of 1500\.0 MB \(pictures 0\.0, shadows [\d.]+, shapes [\d.]+, views [\d.]+\)/,
  );
  const sent = async () => Number((await said.first().innerText()).match(/(\d+) bytes sent/)?.[1]);
  await page.getByLabel("Frame", { exact: true }).fill("7");
  await page.getByLabel("Frame", { exact: true }).press("Enter");
  // A row has 176 bytes, and the box has one. The other two would have two more.
  await expect.poll(sent).toBeLessThan(500);
  expect(await sent()).toBeGreaterThan(176);
});

test("a view can get any size at any time", async ({ page }) => {
  test.setTimeout(SIZES * 1000);
  const { add, ask, canvas } = await own(page);
  await add("main");
  let seed = 7;
  const upTo = (most: number) => {
    seed = (seed * 48271) % 2147483647;
    return 1 + (seed % most);
  };
  const sizes = Array.from({ length: SIZES }, () => [upTo(4096), upTo(2160)]);
  sizes.splice(0, 2, [1, 1], [4096, 2160]);
  sizes.push([640, 360]);
  const heard = await ask(sizes.map((size) => ({ ...LOOK, views: [{ id: "main", size }] })));
  expect(heard.filter(({ ok }) => !ok)).toEqual([]);
  expect(heard.map(({ views }) => views?.views[0]?.size)).toEqual(sizes);
  await add("fresh");
  await ask([LOOK]);
  const fresh = await shot(canvas("fresh"));
  const { most, colorful } = await compare(page, fresh, await shot(canvas("main")));
  expect(most).toBeLessThanOrEqual(1);
  expect(colorful).toBeGreaterThan(0.01);
});

test("the card has finished a picture before its canvas changes", async ({ page }) => {
  const there = await second(page, "Picture");
  const both = [view(page, "main"), view(there, "second")];
  for (const canvas of both) await expect(canvas).toHaveAttribute("data-size", /x/);
  // How many pictures of the screen the card still works on, whenever a canvas changes.
  const watch = () => {
    const on = { screen: 0, changes: [] as number[] };
    Object.assign(self, { on });
    let shows = false;
    const next = GPUCanvasContext.prototype.getCurrentTexture;
    GPUCanvasContext.prototype.getCurrentTexture = function () {
      shows = true;
      return next.call(this);
    };
    const submit = GPUQueue.prototype.submit;
    GPUQueue.prototype.submit = function (work) {
      submit.call(this, work);
      if (!shows) return;
      shows = false;
      on.screen++;
      this.onSubmittedWorkDone().then(() => on.screen--);
    };
    const width = Object.getOwnPropertyDescriptor(OffscreenCanvas.prototype, "width");
    const set = function (this: OffscreenCanvas, to: number) {
      on.changes.push(on.screen);
      width?.set?.call(this, to);
    };
    Object.defineProperty(OffscreenCanvas.prototype, "width", { ...width, set });
  };
  for (const worker of page.workers()) await worker.evaluate(watch);
  await press(page, "Play");
  for (let n = 0; n < 8; n++) {
    const sizes = () => Promise.all(both.map((canvas) => canvas.getAttribute("data-size")));
    const before = await sizes();
    await page.setViewportSize({ width: 1000 + 60 * n, height: 900 });
    await there.setViewportSize({ width: 400 + 60 * n, height: 700 });
    await expect(async () => {
      for (const [at, size] of (await sizes()).entries()) expect(size).not.toBe(before[at]);
    }).toPass();
  }
  await there.close();
  const changes = async () => {
    const all = page.workers().map((worker) => worker.evaluate("self.on.changes"));
    return (await Promise.all(all)).flat() as number[];
  };
  await expect.poll(async () => (await changes()).length).toBeGreaterThan(16);
  expect((await changes()).filter((pictures) => pictures > 0)).toEqual([]);
});

test("what was pressed right when the card was lost is not forgotten in silence", async ({
  page,
}) => {
  await page.addInitScript(() => {
    const all: Worker[] = [];
    Object.assign(window, { all });
    window.Worker = class extends Worker {
      constructor(...how: ConstructorParameters<typeof Worker>) {
        super(...how);
        // Only an engine says that it broke down.
        if (String(how[0]).includes("/worker-")) all.push(this);
      }
    };
  });
  await page.reload();
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  const missing = page.getByText("The last thing you did may be missing");
  const lose = (name: string) =>
    page.evaluate((name) => {
      const { all } = window as unknown as { all: Worker[] };
      const buttons = [...document.querySelectorAll("button")];
      buttons.find(({ textContent }) => textContent === name)?.click();
      const lost = new MessageEvent("message", { data: { broken: "for this test" } });
      for (const worker of all.splice(0)) worker.dispatchEvent(lost);
    }, name);
  await again(page, () => lose("New: 3D"));
  await expect(missing).toBeVisible();
  // Nobody pressed anything since the page was opened, so there is nothing to say.
  await page.reload();
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  await expect(missing).toHaveCount(0);
  await again(page, () => lose("nothing"));
  await expect(missing).toHaveCount(0);
});

test("a second window shows the same, and nothing stops when it is closed", async ({
  page,
}, info) => {
  await page.addStyleTag({
    content: "main .canvas canvas { width: 640px !important; aspect-ratio: 16/9 !important }",
  });
  const there = await second(page, "Picture");
  await there.setViewportSize({ width: 640, height: 360 });
  const [here, other] = [view(page, "main"), view(there, "second")];
  for (const canvas of [here, other]) await expect(canvas).toHaveAttribute("data-size", "640x360");
  let last = await shot(here);
  for (const frame of ["20", "50", "80"]) {
    await page.getByRole("slider").fill(frame);
    await shows(page, here, last, false);
    last = await shot(here);
    await shows(page, other, last);
    expect((await compare(page, last, last)).colorful).toBeGreaterThan(0.01);
  }
  for (const [name, one] of [
    ["main", page],
    ["second", there],
  ] as const) {
    await one.screenshot({ path: info.outputPath(`${name}.png`) });
  }

  await page.getByRole("slider").fill("0");
  await press(page, "Play");
  await there.close();
  const close = page.getByRole("button", { name: "Close the second window" });
  await expect(close).toHaveCount(0, { timeout: 1000 });
  const before = await views(page);
  expect(before.views.map(({ id }) => id)).toEqual(["main", "plan"]);
  await expect
    .poll(async () => (await views(page)).views[0]?.drawn)
    .toBeGreaterThan(before.views[0]?.drawn ?? 0);
});

test("what is folded away is not drawn", async ({ page }) => {
  await page.locator("[data-room=shoot]").click();
  // Or a longer answer would leave less room for the picture, which is drawn again then.
  const over = "main [data-panel=all] { position: fixed; left: 0; bottom: 0; width: 200px }";
  await page.addStyleTag({ content: over });
  const [main, small] = [view(page, "main"), view(page, "small")];
  await expect(async () => {
    expect(await stamp(small)).toBe(await stamp(main));
    expect(await stamp(main)).toBeGreaterThan(0);
  }).toPass();
  const drawn = async () => {
    const all = (await views(page)).views;
    return ["main", "small"].map((id) => all.find((view) => view.id === id)?.drawn ?? -1);
  };
  await drawn();
  await press(page, "Hide");
  await expect(small).toBeHidden();
  const [first = 0, folded] = await drawn();
  for (let n = 1; n <= 20; n++) {
    const last = await stamp(main);
    await page.getByRole("slider").fill(`${n}`);
    await expect.poll(() => stamp(main)).toBeGreaterThan(last);
  }
  expect(await drawn()).toEqual([first + 20, folded]);
  await press(page, "Show");
  await expect
    .poll(async () => (await stamp(small)) - (await stamp(main)), { timeout: 5000 })
    .toBe(0);
});

test("the small picture shows something else, and changes places with the big one", async ({
  page,
}) => {
  await page.locator("[data-room=shoot]").click();
  const [main, small] = [view(page, "main"), view(page, "small")];
  const what = async (big: string, little: string) => {
    await expect(main).toHaveAttribute("data-what", big);
    await expect(small).toHaveAttribute("data-what", little);
  };
  await what("filmed", "above");
  const size = (await main.getAttribute("data-size"))?.split("x").map(Number) ?? [];
  await expect.poll(() => stamp(small)).toBeGreaterThan(0);
  // The small one lies over the big one, so a part of it is in the picture of that one too, and
  // so are its buttons, which come a little later.
  await expect(page.locator('[data-panel=small] [data-do="plan.cut"]')).toBeVisible();
  const pictures = async () => [await shot(main), await shot(small)] as const;
  let [big, little] = await pictures();
  // The first picture of a plan is not the last one, because the engine says what is in it.
  await expect(async () => {
    const before = [big, little] as const;
    [big, little] = await pictures();
    expect(big.equals(before[0]) && little.equals(before[1])).toBe(true);
  }).toPass();
  await press(page, "Swap");
  await what("above", "filmed");
  await shows(page, main, big, false);
  await shows(page, small, little, false);
  await press(page, "Swap");
  await what("filmed", "above");
  await shows(page, main, big);
  await shows(page, small, little);

  const choose = page.getByRole("combobox", { name: "Small picture" });
  await choose.selectOption("Chosen thing");
  await expect(page.getByText("Nothing is chosen", { exact: true }).last()).toBeVisible();
  await page.locator("[data-room=place]").click();
  await press(page, "Box (prop)");
  await page.locator("[data-room=shoot]").click();
  await what("filmed", BOX);
  await shows(page, small, little, false);
  const box = await shot(small);
  expect((await compare(page, box, box)).colorful).toBeGreaterThan(0.01);
  await page.locator("[data-room=place]").click();
  await press(page, "Ball (prop)");
  await page.locator("[data-room=shoot]").click();
  await what("filmed", BALL);
  await shows(page, small, box, false);

  await page.getByRole("combobox", { name: "Quality" }).selectOption("Fast");
  const half = size.map((side) => Math.round(side / 2)).join("x");
  await expect(main).toHaveAttribute("data-size", half);
});

test("a panel goes to the second window and comes back", async ({ page }) => {
  const main = view(page, "main");
  for (const [name, is] of [
    ["Timeline", "timeline"],
    ["Library", "library"],
  ] as const) {
    const there = await second(page, name);
    const panel = `[data-panel=${is}]`;
    await expect(there.locator(panel)).toHaveCount(1);
    await expect(page.locator(panel)).toHaveCount(0);
    if (is === "timeline") {
      const [last, before] = [await shot(main), await stamp(main)];
      await there.getByRole("slider").fill("70");
      await expect.poll(() => stamp(main)).toBeGreaterThan(before);
      await shows(page, main, last, false);
    }
    await there.close();
    await expect(page.locator(panel)).toHaveCount(1);
  }
});

test("a lost graphics card comes back with every picture", async ({ page, browser }) => {
  const crash = async (browser: Browser) =>
    (await browser.newBrowserCDPSession()).send("Browser.crashGpuProcess");
  await page.locator("[data-room=shoot]").click();
  const there = await second(page, "Picture");
  await page.getByRole("slider").fill("40");
  const all = [view(page, "main"), view(page, "small"), view(there, "second")];
  const drawn = () =>
    expect(async () => {
      const [first, ...others] = await Promise.all(all.map(stamp));
      expect(first).toBeGreaterThan(1);
      expect(others).toEqual([first, first]);
    }).toPass({ timeout: 10_000 });
  await drawn();
  await expect(page.getByLabel("Frame", { exact: true })).toHaveValue("40");
  const before: Buffer[] = [];
  for (const canvas of all) before.push(await shot(canvas));
  const same = async () => {
    for (const [n, canvas] of all.entries()) await shows(page, canvas, before[n] as Buffer);
  };
  await same();
  await cardBack(page, () => crash(browser));
  await same();
  await cardBack(page, () => crash(browser));
  await same();
  // The browser itself writes down that the card was gone.
  errors = [];
});
