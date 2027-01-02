import { execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { cpSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { crc32, deflateSync } from "node:zlib";
import { expect, type Locator, type Page, test } from "@playwright/test";
import { said } from "./help/again.ts";
import { listen, made, on, pathOf, start, wears } from "./help/film.ts";
import { plainly } from "./help/looks.ts";
import { film } from "./help/still.ts";

// The picture has room for exactly 960 × 540 then.
test.beforeEach(({ context }) => plainly(context));
test.use({ viewport: { width: 1601, height: 1200 } });
test.setTimeout(120_000);
listen();

const BRICKS = "tests/pictures/bricks-color.png";
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const screen = (page: Page) => film(page);
const box = (page: Page) => page.getByRole("button", { name: "Box (prop)", exact: true });

async function choose(page: Page, button: Locator, file: Parameters<Locator["setInputFiles"]>[0]) {
  const chooser = page.waitForEvent("filechooser");
  await button.click();
  // A browser forgets one that is in no page while somebody looks for a file.
  const field = (await chooser).element();
  expect(await field.evaluate((input) => input.isConnected)).toBe(true);
  await (await chooser).setFiles(file);
  await expect.poll(() => field.evaluate((input) => input.isConnected)).toBe(false);
}

/** The same picture without what it says about its colors. */
function unmarked(png: Buffer): Buffer {
  const parts = [png.subarray(0, 8)];
  for (let at = 8; at < png.length; ) {
    const next = at + 12 + png.readUInt32BE(at);
    const name = png.toString("latin1", at + 4, at + 8);
    if (["IHDR", "IDAT", "IEND"].includes(name)) parts.push(png.subarray(at, next));
    at = next;
  }
  return Buffer.concat(parts);
}

/** Of one color, with so many points on a side. */
function large(side: number, color = [0, 0, 0]): Buffer {
  const head = Buffer.from([0, 0, 0, 0, 0, 0, 0, 0, 8, 2, 0, 0, 0]);
  head.writeUInt32BE(side, 0);
  head.writeUInt32BE(side, 4);
  const chunk = (name: string, bytes: Buffer) => {
    const all = Buffer.alloc(12 + bytes.length);
    all.writeUInt32BE(bytes.length, 0);
    all.write(name, 4);
    bytes.copy(all, 8);
    all.writeUInt32BE(crc32(all.subarray(4, -4)), all.length - 4);
    return all;
  };
  const line = Buffer.from([0, ...Array(side).fill(color).flat()]);
  const points = deflateSync(Buffer.alloc(side * line.length, line));
  const begin = Buffer.from("89504e470d0a1a0a", "hex");
  const none = Buffer.alloc(0);
  return Buffer.concat([begin, chunk("IHDR", head), chunk("IDAT", points), chunk("IEND", none)]);
}

/** Opens one that is called "Two shots". */
async function project(page: Page, folder = "tests/projects/two-shots") {
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  const name = page.locator("strong[role=status]");
  if ((await name.textContent()) === "Two shots") {
    // Then only the new one is at its first frame.
    await field(page, "Frame").fill("1");
    await field(page, "Frame").press("Enter");
    await expect(field(page, "Frame")).toHaveValue("1");
  }
  await page.getByLabel("Open a project folder").setInputFiles(folder);
  await expect(name).toHaveText("Two shots");
  await expect(field(page, "Frame")).toHaveValue("0");
  await seen(page);
}

async function seen(page: Page) {
  await box(page).click();
  // It drives into the picture.
  await field(page, "Frame").fill("48");
  await field(page, "Frame").press("Enter");
  await expect(page.getByText("Preparing")).toHaveCount(0);
}

/** Whoever opens a folder gets this one, which only the browser has. It is empty at first. */
async function openFolder(page: Page, name: string) {
  await page.evaluate((name) => {
    const showDirectoryPicker = async () => {
      const root = await navigator.storage.getDirectory();
      return root.getDirectoryHandle(name, { create: true });
    };
    Object.assign(window, { showDirectoryPicker });
  }, name);
  await page.getByRole("button", { name: "Open a folder" }).click();
  await expect(page.locator(`[data-in=${name}]`)).toHaveText("Saved");
}

/** How many bytes a file has there. */
const sizeIn = (page: Page, path: string) =>
  page.evaluate(async (path) => {
    let folder = await navigator.storage.getDirectory();
    const parts = path.split("/");
    for (const part of parts.slice(0, -1)) folder = await folder.getDirectoryHandle(part);
    return (await (await folder.getFileHandle(parts.at(-1) ?? "")).getFile()).size;
  }, path);

/** Takes the file of a picture away from what the browser keeps, and all that was made of it. */
async function lose(page: Page, file: string) {
  const size = readFileSync(file).length;
  const lost = await page.evaluate(async (size) => {
    let folder = await (await navigator.storage.getDirectory()).getDirectoryHandle("kino");
    folder = await folder.getDirectoryHandle("projects");
    let lost = 0;
    for await (const name of folder.keys()) {
      const project = await folder.getDirectoryHandle(name);
      await project.removeEntry("cache", { recursive: true }).catch(() => {});
      const parts = await project.getDirectoryHandle("parts");
      for await (const part of parts.keys()) {
        // One that is being written gets its real name in the meantime.
        const handle = await parts.getFileHandle(part).catch(() => undefined);
        const file = await handle?.getFile().catch(() => undefined);
        if (file?.size === size) await parts.removeEntry(part).then(() => lost++);
      }
    }
    return lost;
  }, size);
  expect(lost).toBe(1);
}

/** Everything the page can do with a project, as a file. */
async function download(page: Page, to: string) {
  const coming = page.waitForEvent("download");
  await page.locator("[data-do='project.download']").first().click();
  await (await coming).saveAs(to);
  return execFileSync("unzip", ["-Z1", to]).toString().split("\n");
}

test("a picture is put on a box, changed, kept and taken out again", async ({ page }, info) => {
  await page.goto("/");
  await project(page);
  await expect(field(page, "Roughness")).toHaveValue("0.3");
  const without = await screen(page);
  /** Does something after which the picture is another one. */
  const changes = async (how: () => Promise<unknown>) => {
    const before = await screen(page);
    await how();
    await expect.poll(async () => (await screen(page)).equals(before)).toBe(false);
  };
  const add = page.getByLabel("Picture for base_color").first();
  const bad = { name: "bad.png", mimeType: "image/png", buffer: Buffer.from("no picture") };
  await choose(page, add, bad);
  const said = page.locator("fieldset").getByRole("alert");
  await expect(said).toContainText("bad.png: ");
  expect((await screen(page)).equals(without)).toBe(true);

  const bricks = unmarked(readFileSync(BRICKS));
  const file = { name: "bricks.png", mimeType: "image/png", buffer: bricks };
  await changes(() => choose(page, add, file));
  await expect(said).toHaveCount(0);
  await expect(page.getByText("bricks.png 256 × 256")).toBeVisible();
  const space = field(page, "color color space");
  await expect(space).toContainText("guessed");
  await changes(() => space.selectOption("linear"));
  await expect(space).not.toContainText("guessed");
  await page.getByText("Placing").click();
  await changes(async () => {
    await field(page, "color picture width").fill("0.5");
    await field(page, "color picture width").press("Enter");
  });

  // All of it is in the file, and nothing that can be made again.
  const zip = info.outputPath("it.zip");
  await download(page, zip);
  expect(execFileSync("unzip", ["-p", zip, pathOf(bricks)])).toEqual(bricks);
  const folder = info.outputPath("unpacked");
  execFileSync("unzip", ["-q", zip, "-d", folder]);
  expect(readdirSync(folder).filter((name) => name.startsWith("."))).toEqual([]);

  // The same after it was closed, and in another place.
  await expect(page.locator("[data-saved]")).toContainText("Saved");
  const now = await screen(page);
  const same = () => expect.poll(async () => (await screen(page)).equals(now)).toBe(true);
  await page.reload();
  await seen(page);
  await same();
  await openFolder(page, "elsewhere");
  expect(await sizeIn(page, `elsewhere/${pathOf(bricks)}`)).toBe(bricks.length);
  page.on("dialog", (dialog) => dialog.accept());
  await project(page, folder);
  await same();

  await page.getByLabel("Remove the picture of base_color").first().click();
  await expect.poll(async () => (await screen(page)).equals(without)).toBe(true);
  await changes(() => page.locator('[data-do="history.undo"]').first().click());
  await same();

  // Which way a surface faces is only drawn when a picture says it.
  await page.getByText("All values").click();
  const facing = page.locator("details > div").filter({ hasText: /^geometry_normal/ });
  await expect(facing).toContainText("kept, not drawn yet");
  const bumps = "tests/pictures/bricks-normal.png";
  await changes(() => choose(page, page.getByLabel("Picture for geometry_normal"), bumps));
  await expect(facing).toContainText("bricks-normal.png 256 × 256");
  await expect(facing).not.toContainText("kept, not drawn yet");
  await page.getByLabel("Remove the picture of geometry_normal").click();
  await expect(facing).toContainText("kept, not drawn yet");
  await page.getByText("All values").click();

  // While a large one is read, everything else goes on.
  const rough = page.getByLabel("Picture for specular_roughness").first();
  await choose(page, rough, { name: "l.png", mimeType: "image/png", buffer: large(4096) });
  await expect(page.getByText("Preparing 1 pictures…")).toBeVisible();
  await field(page, "Metal").fill("1");
  await field(page, "Metal").press("Enter");
  await expect(field(page, "Metal")).toHaveValue("1");
  await expect(page.getByText("Preparing 1 pictures…")).toBeVisible();
  await expect(page.getByText("l.png 4096 × 4096")).toBeVisible({ timeout: 60_000 });
  await expect(page.getByText("Preparing")).toHaveCount(0, { timeout: 60_000 });
});

/** Where the points of this picture of the page are, in the middle, that are so and were not. */
const middles = (page: Page, before: Buffer, now: Buffer) =>
  page.evaluate(
    async (two) => {
      const load = async (png: string) => {
        const image = await createImageBitmap(await (await fetch(png)).blob());
        const canvas = new OffscreenCanvas(image.width, image.height).getContext("2d");
        canvas?.drawImage(image, 0, 0);
        return canvas?.getImageData(0, 0, image.width, image.height).data ?? [];
      };
      const [was = [], is = []] = await Promise.all(two.map(load));
      const width = (await createImageBitmap(await (await fetch(two[0] ?? "")).blob())).width;
      const all = [0, 1, 2].map(() => ({ x: 0, y: 0, count: 0 }));
      for (let i = 0; i < is.length; i += 4) {
        const now = [...is.slice(i, i + 3)];
        if (now.every((x, n) => Math.abs(x - (was[i + n] ?? 0)) < 8)) continue;
        const most = Math.max(...now);
        const middle = all[now.indexOf(most)];
        if (!middle || now.filter((x) => x > 0.6 * most).length > 1) continue;
        middle.x += (i / 4) % width;
        middle.y += Math.floor(i / 4 / width);
        middle.count++;
      }
      return all.map(({ x, y, count }) => ({ x: x / count, y: y / count, count }));
    },
    [before, now].map((png) => `data:image/png;base64,${png.toString("base64")}`),
  );

test("a photo that a phone took upright stands upright", async ({ page }, info) => {
  await page.goto("/");
  await project(page);
  const without = await screen(page);
  const add = page.getByLabel("Picture for base_color").first();
  await choose(page, add, "tests/pictures/turned/jpeg-6.jpg");
  await expect(page.getByText("jpeg-6.jpg 48 × 37")).toBeVisible();
  await expect(page.getByText("Preparing")).toHaveCount(0);
  await expect.poll(async () => (await screen(page)).equals(without)).toBe(false);
  const now = await screen(page);
  await page.screenshot({ path: info.outputPath("upright.png") });
  // The scene has red at its top left, green at its top right and blue at its bottom left.
  const [red, green, blue] = await middles(page, without, now);
  expect(Math.min(red?.count ?? 0, green?.count ?? 0, blue?.count ?? 0)).toBeGreaterThan(100);
  expect(red?.x).toBeLessThan((green?.x ?? 0) - 20);
  expect(red?.y).toBeLessThan((blue?.y ?? 0) - 20);
});

test("one that is cancelled or left while it is read holds up no other", async ({ page }) => {
  // Nobody can say how long a large one takes, and this one is never read.
  const never = large(64);
  await page.route("**/worker-*.js", async (route) => {
    const response = await route.fetch();
    const deaf = `self.unheard = 0;
    self.Worker = class extends Worker {
      postMessage(ask) {
        if (ask.file?.size === ${never.length}) self.unheard++;
        else super.postMessage(ask);
      }
    };`;
    await route.fulfill({ response, body: `${deaf}\n${await response.text()}` });
  });
  await page.goto("/");
  await project(page);
  await page.locator('[data-do="jobs.show"]').click();
  const reads = async (times: number) => {
    const add = page.getByLabel("Picture for specular_roughness").first();
    await choose(page, add, { name: "never.png", mimeType: "image/png", buffer: never });
    await expect(page.getByText("Preparing 1 pictures…")).toBeVisible();
    const engine = page.workers().find((worker) => worker.url().includes("/worker-"));
    const unheard = () => engine?.evaluate(() => Reflect.get(self, "unheard"));
    await expect.poll(unheard).toBe(times);
  };
  const goesOn = async () => {
    await choose(page, page.getByLabel("Picture for base_color").first(), BRICKS);
    await expect(page.getByText("bricks-color.png 256 × 256")).toBeVisible({ timeout: 20_000 });
    await expect(page.getByText("Preparing")).toHaveCount(0);
  };
  await reads(1);
  await on(page).stop.click();
  await goesOn();
  await expect(page.locator("fieldset").getByText("it was cancelled")).toBeVisible();

  page.on("dialog", (dialog) => dialog.accept());
  await project(page);
  await reads(2);
  await project(page);
  await goesOn();
});

test("a zip has all pictures that can be read and names the others", async ({ page }, info) => {
  await page.addInitScript(() => {
    const says = async () => false;
    Object.assign(StorageManager.prototype, { persist: says, persisted: says });
  });
  await page.goto("/");
  await project(page);
  const rough = "tests/pictures/bricks-rough.png";
  for (const [name, file] of Object.entries({ base_color: BRICKS, specular_roughness: rough })) {
    await choose(page, page.getByLabel(`Picture for ${name}`).first(), file);
    await expect(page.getByText(`${file.slice(15)} 256 × 256`)).toBeVisible();
  }
  const [gone, there] = [BRICKS, rough].map((file) => pathOf(readFileSync(file)));
  const all = await download(page, info.outputPath("all.zip"));
  expect(all).toEqual(expect.arrayContaining([gone, there]));
  await expect(page.getByText("Not everything is in the zip")).toHaveCount(0);
  await expect(page.locator("[data-notice=exported]")).toHaveCount(0);
  await lose(page, BRICKS);
  await field(page, "Metal").fill("0.3");
  await field(page, "Metal").press("Enter");
  await expect(page.locator("[data-notice=exported]")).toHaveCount(1);
  const some = await download(page, info.outputPath("some.zip"));
  expect(some.filter((path) => path.startsWith("assets/"))).toEqual([there]);
  await expect(page.getByRole("alert")).toContainText("bricks-color.png: its file is missing");
  await page.waitForTimeout(500);
  await expect(page.locator("[data-notice=exported]")).toHaveCount(1);
});

test("a project whose picture is gone is opened without it, and it can come back", async ({
  page,
}, info) => {
  await page.goto("/");
  await project(page);
  const add = () => choose(page, page.getByLabel("Picture for base_color").first(), BRICKS);
  const again = async () => {
    await page.getByLabel("Remove the picture of base_color").first().click();
    await add();
  };
  const said = page.getByText("bricks-color.png: its file is missing");
  await add();
  await expect(page.getByText("bricks-color.png 256 × 256")).toBeVisible();
  await field(page, "Metal").fill("0.7");
  await field(page, "Metal").press("Enter");
  await expect(page.locator("[data-saved]")).toHaveText("Saved");
  await expect(page.getByText("Preparing")).toHaveCount(0);
  const whole = await screen(page);
  writeFileSync(info.outputPath("whole.png"), whole);
  const same = () =>
    expect(async () => {
      const now = await screen(page);
      // Whoever reads that they differ wants to see it.
      writeFileSync(info.outputPath("now.png"), now);
      expect(now.equals(whole)).toBe(true);
    }).toPass({ timeout: 15_000 });
  const opens = async () => {
    await page.reload();
    await expect(page.locator("strong[role=status]")).toHaveText("Two shots");
    await seen(page);
    await expect(field(page, "Metal")).toHaveValue("0.7");
    await expect(page.getByText("could not be opened")).toHaveCount(0);
  };
  await lose(page, BRICKS);
  await opens();
  await expect(said).toBeVisible();
  expect((await screen(page)).equals(whole)).toBe(false);

  await again();
  await expect(said).toHaveCount(0);
  await same();
  await opens();
  await expect(said).toHaveCount(0);
  await same();

  // What is gone keeps nobody from going somewhere else.
  await lose(page, BRICKS);
  await opens();
  await openFolder(page, "elsewhere");
  // It begins at its first frame, and what is typed before that is gone.
  await expect(field(page, "Frame")).toHaveValue("0");
  await seen(page);
  await expect(field(page, "Metal")).toHaveValue("0.7");
  await expect(said).toBeVisible();
  await again();
  await same();
  const bytes = readFileSync(BRICKS);
  expect(await sizeIn(page, `elsewhere/${pathOf(bytes)}`)).toBe(bytes.length);
});

test("a picture that is not what it was is told, and the right one can come back", async ({
  page,
}, info) => {
  const bricks = readFileSync(BRICKS);
  const spoiled = Buffer.from(bricks);
  // A single bit, where nobody sees it.
  spoiled[bricks.length - 1] = (spoiled.at(-1) ?? 0) ^ 1;
  await page.goto("/");
  await project(page);
  page.on("dialog", (dialog) => dialog.accept());
  const heading = page.getByRole("heading", { name: /^Problems/ });
  const wrong = page.getByRole("list", { name: "Problems" }).getByRole("button");
  const add = page.getByLabel("Picture for base_color").first();
  for (const is of [readFileSync("tests/pictures/wood-color.png"), spoiled]) {
    const folder = info.outputPath(`${is.length}`);
    cpSync("tests/projects/two-shots", folder, { recursive: true });
    wears(folder, "en_01kdvdna05e008000000000005", "bricks.png", bricks);
    writeFileSync(`${folder}/${pathOf(bricks)}`, is);
    await project(page, folder);
    await expect(heading).toHaveText("Problems (1)");
    await expect(wrong).toContainText("is not what it was");
    await expect(page.getByText(/^bricks\.png: .*is not what it was/)).toBeVisible();
    const unread = await screen(page);
    await wrong.click();
    await page.screenshot({ path: info.outputPath("wrong.png") });

    // The file that it was is enough, wherever it is put.
    await page.getByLabel("Remove the picture of base_color").first().click();
    await expect(heading).toHaveCount(0);
    await page.locator('[data-do="history.undo"]').first().click();
    await expect(heading).toHaveText("Problems (1)");
    const rough = page.getByLabel("Picture for specular_roughness").first();
    await choose(page, rough, BRICKS);
    await expect(page.getByText("bricks.png 256 × 256")).toBeVisible();
    await expect(heading).toHaveCount(0);
    await page.getByLabel("Remove the picture of specular_roughness").first().click();
    await expect.poll(async () => (await screen(page)).equals(unread)).toBe(false);
    await page.reload();
    await seen(page);
    await expect(page.getByText("bricks.png 256 × 256")).toBeVisible();
    await expect(heading).toHaveCount(0);
    // Another project says nothing about it.
    await project(page);
    await expect(heading).toHaveCount(0);
    await expect(add).toBeVisible();
  }
});

test("a project whose pictures have no room is not opened, and nothing is left of it", async ({
  page,
}, info) => {
  const folder = info.outputPath("project");
  cpSync("tests/projects/two-shots", folder, { recursive: true });
  // A good picture with much behind its end.
  const bytes = Buffer.concat([readFileSync(BRICKS), randomBytes(12 << 20)]);
  wears(folder, "en_01kdvdna05e008000000000005", "big.png", bytes);

  await page.goto("/");
  page.on("dialog", (dialog) => dialog.accept());
  await project(page);
  await field(page, "Metal").fill("1");
  await field(page, "Metal").press("Enter");
  await expect(page.locator("[data-saved]")).toHaveText("Saved");
  const only = async (more?: number) => {
    const { usage = 0 } = await page.evaluate(() => navigator.storage.estimate());
    const session = await page.context().newCDPSession(page);
    const quotaSize = more === undefined ? {} : { quotaSize: usage + more };
    const { origin } = new URL(page.url());
    await session.send("Storage.overrideQuotaForOrigin", { origin, ...quotaSize });
  };
  const projects = () =>
    page.evaluate(async () => {
      const kino = await (await navigator.storage.getDirectory()).getDirectoryHandle("kino");
      const all = [];
      for await (const name of (await kino.getDirectoryHandle("projects")).keys()) all.push(name);
      return all.sort();
    });
  const before = await projects();
  await only(4 << 20);
  await page.getByLabel("Open a project folder").setInputFiles(folder);
  // As much as there is room for is written first.
  const alert = page.getByRole("alert");
  await expect(alert).toContainText("there is no room left", { timeout: 20_000 });
  await expect(field(page, "Metal")).toHaveValue("1");
  expect(await projects()).toEqual(before);
  // The one that is open is still saved.
  await field(page, "Metal").fill("0.5");
  await field(page, "Metal").press("Enter");
  await expect(page.locator("[data-saved]")).toHaveText("Saved");

  await only();
  await project(page, folder);
  await expect(page.getByText("big.png 256 × 256")).toBeVisible();
  expect(await projects()).toHaveLength(before.length + 1);
});

type There = { path: string; size: number; end: number; sum: string };
/** Every file of the projects in the browser, its last byte, and the SHA-256 of all but copies. */
const there = (page: Page): Promise<There[]> =>
  page.evaluate(async () => {
    const all: There[] = [];
    const walk = async (folder: FileSystemDirectoryHandle, inside: string) => {
      for await (const [name, one] of folder.entries()) {
        const path = inside + name;
        if (one instanceof FileSystemFileHandle) {
          const file = await one.getFile();
          const bytes = path.includes("/cache/") ? new ArrayBuffer() : await file.arrayBuffer();
          const sum = [...new Uint8Array(await crypto.subtle.digest("SHA-256", bytes))]
            .map((byte) => byte.toString(16).padStart(2, "0"))
            .join("");
          const [end = -1] = new Uint8Array(await file.slice(-1).arrayBuffer());
          all.push({ path, size: file.size, end, sum });
        } else await walk(one as FileSystemDirectoryHandle, `${path}/`);
      }
    };
    const kino = await (await navigator.storage.getDirectory()).getDirectoryHandle("kino");
    await walk(await kino.getDirectoryHandle("projects"), "");
    return all;
  });
const copies = async (page: Page) =>
  (await there(page)).filter(({ path }) => path.includes("/cache/"));

/** Changes the last byte of each copy, which is in its smallest size, so nobody sees it. */
const mark = (page: Page, paths: string[]) =>
  page.evaluate(async (paths) => {
    const kino = await (await navigator.storage.getDirectory()).getDirectoryHandle("kino");
    const projects = await kino.getDirectoryHandle("projects");
    for (const path of paths) {
      const [id = "", , name = ""] = path.split("/");
      const cache = await (await projects.getDirectoryHandle(id)).getDirectoryHandle("cache");
      const file = await cache.getFileHandle(name);
      const position = (await file.getFile()).size - 1;
      const into = await file.createWritable({ keepExistingData: true });
      await into.write({ type: "write", position, data: new Uint8Array([7]) });
      await into.close();
    }
  }, paths);

/** Whether many points of this picture of the page are red, and whether many are blue. */
const mostly = (page: Page, png: Buffer) =>
  page.evaluate(
    async (png) => {
      const image = await createImageBitmap(await (await fetch(png)).blob());
      const canvas = new OffscreenCanvas(image.width, image.height).getContext("2d");
      canvas?.drawImage(image, 0, 0);
      const points = canvas?.getImageData(0, 0, image.width, image.height).data ?? [];
      let [red, blue] = [0, 0];
      for (let at = 0; at < points.length; at += 4) {
        const [r = 0, g = 0, b = 0] = points.slice(at, at + 3);
        if (r > 60 && r > 2 * Math.max(g, b)) red++;
        if (b > 60 && b > 2 * Math.max(g, r)) blue++;
      }
      return { red: red > 1000, blue: blue > 1000 };
    },
    `data:image/png;base64,${png.toString("base64")}`,
  );

test("without room the copies of pictures go, and the project is saved", async ({ page }, info) => {
  const used = () => page.evaluate(async () => (await navigator.storage.estimate()).usage ?? 0);
  /** Leaves so much more room than what is used now, which can be less than nothing. */
  const only = async (more?: number) => {
    const session = await page.context().newCDPSession(page);
    const quotaSize = more === undefined ? {} : { quotaSize: (await used()) + more };
    const { origin } = new URL(page.url());
    await session.send("Storage.overrideQuotaForOrigin", { origin, ...quotaSize });
  };
  const saved = page.locator("[data-saved]");
  const shots = () =>
    page
      .locator("[data-shot]")
      .evaluateAll((all) => all.map((one) => one.getAttribute("data-shot")));
  /** Adds one, and waits until that is saved. */
  const addShot = async () => {
    const [before, says] = [await shots(), await said(saved, "data-saved")];
    await page.getByRole("button", { name: "+ Shot" }).click();
    await expect(page.locator("[data-shot]")).toHaveCount(before.length + 1);
    await expect.poll(async () => (await says()).at(-1)).toMatch(/^(saved|failed)$/);
    await expect(saved).toHaveText("Saved");
  };
  /** Its shots are all there after the page was gone, and it looks the same. */
  const comesBack = async (look: Buffer | undefined) => {
    const before = await shots();
    await page.reload();
    await seen(page);
    expect(await shots()).toEqual(before);
    await looks(look);
  };
  const looks = async (look: Buffer | undefined) => {
    // A busy computer without a graphics card can take more than five seconds.
    const same = async () => look?.equals(await screen(page));
    await expect.poll(same, { timeout: 15_000 }).toBe(true);
    await expect(page.getByRole("heading", { name: /^Problems/ })).toHaveCount(0);
  };

  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  const all: { id: string; look: Buffer; picture: string }[] = [];
  for (const [name, color] of Object.entries({ red: [200, 0, 0], blue: [0, 0, 200] })) {
    const folder = info.outputPath(name);
    cpSync("tests/projects/two-shots", folder, { recursive: true });
    const project = readFileSync(`${folder}/project.json`, "utf8");
    writeFileSync(`${folder}/project.json`, project.replace("Two shots", name));
    const picture = large(2048, color);
    wears(folder, "en_01kdvdna05e008000000000005", "large.png", picture);
    await page.getByLabel("Open a project folder").setInputFiles(folder);
    await expect(page.locator("strong[role=status]")).toHaveText(name);
    await seen(page);
    // All sizes of it, with four bytes for each point.
    const whole = async () => (await copies(page)).filter(({ size }) => size > 22_369_620);
    await expect.poll(async () => (await whole()).length).toBe(all.length + 1);
    const [id = ""] = (await whole())
      .map(({ path }) => path.split("/")[0])
      .filter((id) => all.every((one) => one.id !== id));
    const look = await screen(page);
    expect(await mostly(page, look)).toEqual({ red: name === "red", blue: name === "blue" });
    all.push({ id, look, picture: pathOf(picture).slice(10, -4) });
  }
  const [red, blue] = all;
  const of = async (id = "") => (await copies(page)).filter(({ path }) => path.startsWith(id));
  const paths = (await copies(page)).map(({ path }) => path);
  await mark(page, paths);
  const both = await copies(page);
  expect(both.map(({ end }) => end)).toEqual(paths.map(() => 7));

  // As long as there is room, all copies stay, and nobody makes them again.
  await addShot();
  await comesBack(blue?.look);
  expect(await copies(page)).toEqual(both);

  // Those of the other project are enough.
  const before = await used();
  await only(-(1 << 20));
  await addShot();
  const after = await used();
  await page.screenshot({ path: info.outputPath("saved.png") });
  expect(await of(red?.id)).toEqual([]);
  expect(await of(blue?.id)).toEqual(both.filter(({ path }) => path.startsWith(blue?.id ?? "")));
  expect(before - after).toBeGreaterThan(0.9 * 22_369_620);
  await comesBack(blue?.look);

  // Now only its own are left.
  await only(-(1 << 20));
  await addShot();
  expect(await copies(page)).toEqual([]);
  await only();
  await comesBack(blue?.look);

  // The pictures themselves are what they were, and both projects look the same.
  for (const { id, picture } of all) {
    const parts = (await there(page)).filter(({ path }) => path.startsWith(`${id}/parts/`));
    expect(parts.map(({ sum }) => sum)).toContain(picture);
  }
  await page.locator('[data-do="project.list"]').click();
  await page.locator(`[data-project=${red?.id}]`).getByRole("button", { name: "Open" }).click();
  await expect(page.locator("strong[role=status]")).toHaveText("red");
  await seen(page);
  await looks(red?.look);
});

test("a project that can no more be saved takes its pictures along", async ({ page }) => {
  await page.goto("/");
  await project(page);
  await choose(page, page.getByLabel("Picture for base_color").first(), BRICKS);
  await expect(page.getByText("bricks-color.png 256 × 256")).toBeVisible();
  await openFolder(page, "first");
  const saver = page.workers().find((worker) => worker.url().includes("/saver-"));
  const cannotSave = async (name: string, metal: string) => {
    await saver?.evaluate(async (name) => {
      const root = await navigator.storage.getDirectory();
      const gone = await root.getDirectoryHandle(name);
      const files = FileSystemFileHandle.prototype;
      const right = files.createWritable;
      files.createWritable = async function (options) {
        if (await gone.resolve(this)) throw new Error("the disk is gone");
        return right.call(this, options);
      };
    }, name);
    await field(page, "Metal").fill(metal);
    await field(page, "Metal").press("Enter");
    await expect(page.locator("[data-saved]")).toHaveText("Could not save: the disk is gone");
  };
  const isThere = async (metal: string) => {
    await expect(field(page, "Metal")).toHaveValue(metal);
    await expect(page.getByText("bricks-color.png 256 × 256")).toBeVisible();
    await expect(page.getByText("its file is missing")).toHaveCount(0);
  };
  await cannotSave("first", "1");
  await openFolder(page, "second");
  await isThere("1");
  const bricks = readFileSync(BRICKS);
  expect(await sizeIn(page, `second/${pathOf(bricks)}`)).toBe(bricks.length);
  await cannotSave("second", "0.5");
  await page.getByRole("button", { name: "Keep it in this browser" }).click();
  await expect(page.locator('[data-in=""]')).toHaveText("Saved");
  await isThere("0.5");
  await page.reload();
  await seen(page);
  await isThere("0.5");
});

test("a film that is made right away has its pictures from the first frame on", async ({
  page,
}, info) => {
  await start(page, info, 58_800_000, 58_800_000);
  const folder = info.outputPath("project");
  wears(folder, "en_01kdvdna04e008000000000004", "bricks", readFileSync(BRICKS));
  const first = async (as: string) => {
    await on(page).pictures.click();
    const zip = await made(info, "Two shots-pictures.zip", as);
    return execFileSync("unzip", ["-p", zip, "film-000000.png"], { maxBuffer: 1 << 26 });
  };
  const without = await first("without.zip");
  page.on("dialog", (dialog) => dialog.accept());
  await page.getByLabel("Open a project folder").setInputFiles(folder);
  await expect(page.locator("[data-shot]").first()).toBeVisible();
  const now = await first("now.zip");
  await expect(page.getByText("Preparing")).toHaveCount(0);
  expect((await first("later.zip")).equals(now)).toBe(true);
  expect(now.equals(without)).toBe(false);
});

test("a film that is made without a picture says which one", async ({ page }, info) => {
  await start(page, info, 58_800_000, 58_800_000);
  const says = on(page).jobs.locator("output");
  const missing = says.filter({ hasText: "Not shown: bricks.png: its file is missing" });
  const films = async (are: number) => {
    await on(page).make.click();
    await made(info, "Two shots.mp4", "film.mp4");
    await on(page).pictures.click();
    await made(info, "Two shots-pictures.zip", "pictures.zip");
    await expect(says.filter({ hasText: "4 frames, 0.167 s, " }).last()).toBeVisible();
    await expect(missing).toHaveCount(are);
    await expect(says.filter({ hasText: "Not shown" })).toHaveCount(are);
  };
  await films(0);
  const folder = info.outputPath("project");
  const bricks = readFileSync(BRICKS);
  wears(folder, "en_01kdvdna04e008000000000004", "bricks.png", bricks);
  rmSync(`${folder}/${pathOf(bricks)}`);
  page.on("dialog", (dialog) => dialog.accept());
  await page.getByLabel("Open a project folder").setInputFiles(folder);
  await expect(page.locator("[data-shot]").first()).toBeVisible();
  await films(2);
  await page.screenshot({ path: info.outputPath("not-shown.png") });
});

test("a film on its way keeps its pictures when another project is opened", async ({
  page,
}, info) => {
  const [bricks, wood] = [BRICKS, "tests/pictures/wood-color.png"].map((it) => readFileSync(it));
  if (!bricks || !wood) throw new Error("there are two");
  // The second one is not read before somebody says so.
  const slow = `let late = [];
  self.read = () => {
    const all = late;
    late = undefined;
    for (const go of all) go();
  };
  self.Worker = class extends Worker {
    postMessage(ask, ...more) {
      const go = () => super.postMessage(ask, ...more);
      if (late && ask.file?.size === ${wood.length}) late.push(go);
      else go();
    }
  }`;
  await start(page, info, 58_800_000, 58_800_000, slow);
  const folder = info.outputPath("project");
  wears(folder, "en_01kdvdna04e008000000000004", "bricks", bricks);
  wears(folder, "en_01kdvdna05e008000000000005", "wood", wood);
  page.on("dialog", (dialog) => dialog.accept());
  await page.getByLabel("Open a project folder").setInputFiles(folder);
  await expect(page.getByText("Preparing 1 pictures…")).toBeVisible();
  await on(page).pictures.click();
  await expect(on(page).jobs.filter({ hasText: "0 / 4" })).toHaveCount(1);
  await page.getByRole("button", { name: "New: 3D" }).click();
  await expect(page.locator("strong[role=status]")).not.toHaveText("Two shots");
  const engine = page.workers().find((worker) => worker.url().includes("/worker-"));
  const its = made(info, "Two shots-pictures.zip", "away.zip");
  await engine?.evaluate("self.read()");
  const away = await its;

  await page.getByLabel("Open a project folder").setInputFiles(folder);
  await expect(page.locator("strong[role=status]")).toHaveText("Two shots");
  // Another film begins with its own size.
  await page.locator('[data-do="export.size"]').selectOption("720");
  await on(page).pictures.click();
  const stayed = await made(info, "Two shots-pictures.zip", "stayed.zip");
  await expect(page.getByText("its file is missing")).toHaveCount(0);
  expect(readFileSync(away).equals(readFileSync(stayed))).toBe(true);
});

/**
 * How far two pictures of the screen are apart: how many points outside of a circle differ by more
 * than two steps, and by how many steps the points inside of it differ on average.
 */
const apart = (page: Page, two: Buffer[], circle: number[]) =>
  page.evaluate(
    async ([two, [across = 0, down = 0, radius = 0]]) => {
      const load = async (text: string) => {
        const file = await (await fetch(`data:image/png;base64,${text}`)).blob();
        const picture = await createImageBitmap(file);
        const at = new OffscreenCanvas(picture.width, picture.height).getContext("2d");
        at?.drawImage(picture, 0, 0);
        return at?.getImageData(0, 0, picture.width, picture.height);
      };
      const [a, b] = await Promise.all(two.map(load));
      if (!a || !b || a.width !== b.width || a.height !== b.height) throw new Error("other sizes");
      let [outside, sum, inside] = [0, 0, 0];
      for (let i = 0; i < a.data.length; i += 4) {
        const by = [0, 1, 2].map((n) => Math.abs((a.data[i + n] ?? 0) - (b.data[i + n] ?? 0)));
        const [x, y] = [(i / 4) % a.width, Math.floor(i / 4 / a.width)];
        if (Math.hypot(x - across, y - down) > radius) outside += Number(Math.max(...by) > 2);
        else [sum, inside] = [sum + by.reduce((all, one) => all + one) / 3, inside + 1];
      }
      return { outside, inside: sum / inside };
    },
    [two.map((bytes) => bytes.toString("base64")), circle] as const,
  );

/** The engine outside of the browser is checked against the same picture. */
test("wood and bricks look like they do outside of the browser", async ({ page }, info) => {
  await page.goto("/");
  await page.locator('button[data-do="project.new"]').first().click();
  // Until it is open, what is done goes into the project that is still there.
  await expect(page.getByRole("status").first()).toHaveText("Untitled 1");
  await page.locator('button[data-do="all.show"]').click();
  const does = async (name: string, args: string) => {
    await field(page, "Command").selectOption(name);
    await field(page, "Arguments").fill(args);
  };
  const press = page.getByRole("button", { name: "Do", exact: true });
  const lines = readFileSync("tests/commands/pictures.txt", "utf8").split("\n");
  const commands = lines
    .filter((line) => line && !line.startsWith("#"))
    .map((line) => {
      const [name = ""] = line.split(" ");
      return { name, args: JSON.parse(line.slice(name.length)) };
    });
  await does("batch", JSON.stringify({ name: "All", commands }));
  await press.click();
  await page.getByRole("combobox", { name: "Show" }).selectOption({ label: "Pictures" });
  await expect(page.getByText("bricks-color.png: its file is missing")).toBeVisible();
  // They can also come later.
  await does("picture.add", "{}");
  for (const name of readdirSync("tests/pictures").filter((name) => name.endsWith(".png"))) {
    await choose(page, press, `tests/pictures/${name}`);
    await expect(page.getByLabel("Answer")).toContainText(name);
  }
  // The ball is seen at a slant around its edge. How many points of a picture are read there is up
  // to the card.
  const ball = [702, 340, 154];
  const expected = readFileSync("tests/images/pictures.png");
  await expect(async () => {
    const now = await screen(page);
    writeFileSync(info.outputPath("pictures.png"), now);
    const { outside, inside } = await apart(page, [now, expected], ball);
    expect(outside).toBeLessThanOrEqual(100);
    expect(inside).toBeLessThanOrEqual(1);
  }).toPass({ timeout: 20_000 });
});
