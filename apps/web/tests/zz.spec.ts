import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { type Browser, expect, type Locator, type Page, test } from "@playwright/test";
import type { Views } from "../../../packages/api/src/types.ts";
import { again } from "./again.ts";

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

/** How far two pictures are apart at most, and how much of the first is not like its corner. */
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
    let [most, others] = [0, 0];
    for (const [n, value] of a.points.entries()) {
      most = Math.max(most, Math.abs(value - (b.points[n] ?? 0)));
      if (n % 4 === 0 && Math.abs(value - (a.points[0] ?? 0)) > 8) others++;
    }
    return { most, colorful: others / (a.points.length / 4) };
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
const shows = (page: Page, canvas: Locator, picture: Buffer, wanted = true) =>
  expect(async () => {
    const { most } = await compare(page, await shot(canvas), picture);
    expect(most <= 1).toBe(wanted);
  }).toPass({ timeout: 10_000, intervals: [50] });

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
        const usual = { what: "filmed", from: null, quality: 1, hidden: false, size: [640, 360] };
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

for (let round = 0; round < 90; round++)
  test(`swap ${round}`, async ({ page }) => {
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
    const waited = [await stamp(main), await stamp(small)];
    await press(page, "Swap");
    await what("above", "filmed");
    await shows(page, main, big, false);
    await shows(page, small, little, false);
    await press(page, "Swap");
    await what("filmed", "above");
    const stamps = [await stamp(main), await stamp(small)];
    for (let n = 0; n < 12; n++) {
      const now = await pictures();
      const far = [await compare(page, now[0], big), await compare(page, now[1], little)].map(
        (one) => one.most,
      );
      if (n > 8 && Math.max(...far) > 1) {
        const id = `${Date.now()}`;
        for (const [name, is] of [
          ["big", big],
          ["little", little],
          ["big-now", now[0]],
          ["little-now", now[1]],
        ] as const)
          writeFileSync(test.info().outputPath(`${name}.png`), is);
        throw new Error(`${id} ${far} ${stamps} ${waited}`);
      }
      if (Math.max(...far) <= 1) break;
      await page.waitForTimeout(100);
    }
    console.log(`fine ${stamps} ${waited}`);
  });
