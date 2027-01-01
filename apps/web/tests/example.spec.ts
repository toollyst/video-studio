import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import { preview } from "vite";
import { errors, listen } from "./help/film.ts";
import { inSaver } from "./help/saver.ts";

// Somebody who was never here before.
test.use({ storageState: { cookies: [], origins: [] } });

listen();

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const car = (page: Page) =>
  page
    .getByLabel("Entities")
    .locator("[aria-pressed]")
    .filter({ hasText: /^(Traveller|Bus) / });
const frame = async (page: Page) => +(await page.getByLabel("Frame", { exact: true }).inputValue());

/** Without a graphics card and with little else a picture of it can take seconds. */
const SLOW = { timeout: 45_000 };

async function plays(page: Page) {
  await expect(page.getByRole("status").first()).toHaveText("First light");
  await expect(button(page, "Stop")).toBeVisible();
  const before = await frame(page);
  await expect.poll(() => frame(page), SLOW).toBeGreaterThan(before);
}

/** Opens the page once more, when all is saved, as if nobody saw the example. Nothing plays. */
async function reload(page: Page, project: string) {
  await expect(page.getByRole("status").first()).toHaveText(project);
  await expect(page.locator("[data-saved]")).toHaveText("Saved");
  await page.evaluate(() => localStorage.clear());
  await page.reload();
  await expect(page.getByRole("status").first()).toHaveText(project);
  await page.waitForTimeout(1000);
  await expect(button(page, "Play")).toBeEnabled();
  expect(await frame(page)).toBe(0);
}

async function rename(page: Page) {
  await car(page).click();
  await page.getByLabel("Name").fill("Bus");
  await page.getByLabel("Name").press("Enter");
  await expect(car(page)).toHaveText("Bus (person)");
}

test("the example plays for whoever is here first, in a folder of a site too", async ({ page }) => {
  page.on("requestfailed", (request) => errors.push(request.url()));
  page.on("response", (answer) => answer.status() >= 400 && errors.push(answer.url()));
  const server = await preview({ root: "apps/web", base: "/video-studio/", preview: { port: 0 } });
  await page.goto(server.resolvedUrls?.local[0] ?? "");
  await plays(page);
  const canvas = page.locator("[data-panel=view] canvas");
  const before = await canvas.screenshot();
  const same = async () => (await canvas.screenshot()).equals(before);
  await expect.poll(same, SLOW).toBe(false);
  await server.close();
});

test("nothing of the beginning is left out, however long the first pictures take", async ({
  page,
}) => {
  await page.addInitScript(() => {
    const all: number[] = [];
    Object.assign(window, { seen: all });
    const look = () => {
      const now = document.querySelector<HTMLInputElement>('[aria-label="Frame"]')?.value;
      if (now && +now !== all.at(-1)) all.push(+now);
      requestAnimationFrame(look);
    };
    look();
  });
  await page.goto("/");
  const seen = () => page.evaluate(() => (window as unknown as { seen: number[] }).seen);
  await expect.poll(async () => (await seen()).length, SLOW).toBeGreaterThan(13);
  const all = await seen();
  const leaps = all.slice(1).map((at, n) => at - (all[n] ?? 0));
  // The first ones are no longer than what this computer needs for a picture later on.
  const [first, later] = [leaps.slice(0, 6), leaps.slice(6)];
  expect(Math.max(...first), `${all}`).toBeLessThanOrEqual(3 * Math.max(4, ...later));
});

// The example begins to play about now: before, while and after another project is asked for.
for (const wait of [0, 100, 300]) {
  test(`whoever begins a film of their own after ${wait} ms can work`, async ({ page }) => {
    await page.goto("/");
    await expect(page.getByRole("status").first()).toHaveText("First light");
    await page.waitForTimeout(wait);
    await button(page, "New: 3D").click();
    await expect(page.getByRole("status").first()).toHaveText(/^Untitled/);
    await expect(page.getByText("Getting this part…")).toHaveCount(0);
    await expect(button(page, "Play")).toBeEnabled();
  });
}

test("what is made while another project is on its way is in that one", async ({ page }) => {
  await page.goto("/");
  await plays(page);
  // At once, while the example still stands there.
  await page.evaluate(() => {
    const press = (name: string) => {
      const all = [...document.querySelectorAll("button")];
      all.find(({ textContent }) => textContent?.trim() === name)?.click();
    };
    press("+ Make");
    press("New: 3D");
  });
  await button(page, "Box").click();
  await page.getByLabel("Name of the new one").fill("Mine");
  await page.getByLabel("Name of the new one").press("Enter");
  await expect(page.getByRole("status").first()).toHaveText(/^Untitled/);
  await expect(button(page, "Mine (prop)")).toBeVisible();
  await expect(car(page)).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("another project takes the place of this one without moving what is below", async ({
  page,
}) => {
  await page.goto("/");
  await plays(page);
  // The markers of the example come a moment after its first picture.
  await expect(page.locator(".flags button").first()).toBeVisible();
  await page.evaluate(() => {
    const all = () => [...document.querySelectorAll("button")];
    const it = (name: string) => all().find(({ textContent }) => textContent?.trim() === name);
    const said = new Set<string>();
    const look = () => {
      // Where a hand is that wants to press it next.
      said.add(`+ Shot ${Math.round(it("+ Shot")?.getBoundingClientRect().y ?? -1)}`);
      for (const { textContent } of document.querySelectorAll("h2")) {
        if (textContent?.startsWith("No scene")) said.add(textContent);
      }
      document.body.dataset.said = [...said].join();
      requestAnimationFrame(look);
    };
    look();
    it("New: 3D")?.click();
  });
  await expect(page.getByRole("status").first()).toHaveText(/^Untitled/);
  await expect(page.getByRole("heading", { name: "In 001 Scene 1" })).toBeVisible();
  await expect(page.locator("body")).toHaveAttribute("data-said", /^\+ Shot \d+$/);
});

test("the list of the scene stays while the example begins to play", async ({ page }) => {
  await page.goto("/");
  await plays(page);
  await button(page, "New: 3D").click();
  await expect(page.getByRole("heading", { name: "In 001 Scene 1" })).toBeVisible();
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  await page.evaluate(() => {
    const said = new Set<string>();
    const look = () => {
      for (const { textContent } of document.querySelectorAll("h2")) {
        if (/^(No scene|In 0)/.test(textContent ?? "")) said.add(textContent ?? "");
      }
      document.body.dataset.said = [...said].join();
      requestAnimationFrame(look);
    };
    look();
  });
  await button(page, "Open the example").click();
  await plays(page);
  await page.waitForTimeout(1500);
  await expect(page.locator("body")).toHaveAttribute("data-said", /^In 001 Scene 1,In 001 [^,]+$/);
});

test("the project that was asked for last is open in the end", async ({ page }) => {
  await page.goto("/");
  await plays(page);
  for (const wait of [0, 5, 40]) {
    await page.evaluate(async (wait) => {
      const press = (name: string) =>
        [...document.querySelectorAll("button")]
          .find(({ textContent }) => textContent?.trim() === name)
          ?.click();
      press("New: 3D");
      await new Promise((resolve) => setTimeout(resolve, wait));
      // It is meant for the one that nobody will see.
      press("+ Shot");
      press("Open the example");
    }, wait);
    await expect(button(page, "Stop")).toBeVisible(SLOW);
    await page.waitForTimeout(1500);
    await expect(page.getByRole("status").first()).toHaveText("First light");
    await expect(button(page, "Undo")).toBeDisabled();
  }
});

test("the example plays also when it is asked for while it comes by itself", async ({ page }) => {
  await page.addInitScript(() => {
    const look = () => {
      const all = [...document.querySelectorAll("button")];
      const its = all.find(({ textContent }) => textContent?.trim() === "Open the example");
      if (its && !its.disabled) its.click();
      else requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  await page.goto("/");
  await expect.poll(() => frame(page), SLOW).toBeGreaterThan(30);
});

// It is about to play by itself, and both buttons still say what they do when nothing plays.
for (const [pressed, then] of [
  ["Play", "Stop"],
  ["First frame", "Play"],
] as const) {
  test(`"${pressed}" does what it says while the example opens`, async ({ page }) => {
    await page.goto("/");
    await plays(page);
    await page.evaluate((pressed) => {
      const press = (name: string) =>
        [...document.querySelectorAll("button")]
          .find(({ textContent }) => textContent?.trim() === name)
          ?.click();
      press("Stop");
      press("Open the example");
      const soon = new MutationObserver(() => {
        const top = document.querySelector("[role=status]")?.textContent;
        if (top !== "Opening…") return;
        soon.disconnect();
        setTimeout(() => press(pressed), 50);
      });
      soon.observe(document.body, { childList: true, characterData: true, subtree: true });
    }, pressed);
    if (then === "Stop") return plays(page);
    await expect(page.getByRole("status").first()).toHaveText("First light");
    await page.waitForTimeout(3000);
    await expect(button(page, then)).toBeVisible();
    expect(await frame(page)).toBe(0);
  });
}

test("whoever comes back finds what was open last, and it stands", async ({ page }) => {
  await page.goto("/");
  await plays(page);
  await rename(page);
  await reload(page, "First light");
  await expect(car(page)).toHaveText("Bus (person)");
  await button(page, "New: 3D").click();
  await reload(page, "Untitled 1");
  await page.keyboard.press("ControlOrMeta+k");
  await expect(page.getByRole("dialog").locator("input")).toBeFocused();
  await page.keyboard.type("example");
  await page.keyboard.press("Enter");
  await plays(page);
});

test("the example opens as new as it was, and what was open stays", async ({ page }) => {
  await page.goto("/");
  await expect.poll(() => frame(page), SLOW).toBeGreaterThan(30);
  await button(page, "Open the example").click();
  await expect.poll(() => frame(page), { intervals: [100] }).toBeLessThan(20);
  await plays(page);
  await rename(page);
  page.on("dialog", () => errors.push("somebody was asked"));
  await button(page, "Open the example").click();
  await expect(car(page)).toHaveText("Traveller (person)");
  await expect(button(page, "Undo")).toBeDisabled();
  await plays(page);
  const kept = await page.evaluate(async () => {
    const read = async (one: FileSystemDirectoryHandle | FileSystemFileHandle): Promise<string> => {
      if (one instanceof FileSystemFileHandle) return (await one.getFile()).text();
      let all = "";
      for await (const inside of one.values()) all += await read(inside);
      return all;
    };
    return localStorage["kopfkino.example"] + (await read(await navigator.storage.getDirectory()));
  });
  expect(kept).toMatch(/^seen.*"Bus"/s);
});

test("without the example the page can be used all the same", async ({ page }) => {
  await page.route(/\/example-.*\.js$/, (route) => route.abort());
  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  await expect(page.getByRole("status").first()).toHaveText("Untitled");
  await expect(page.getByRole("alert")).toContainText("The example could not be loaded");
  await button(page, "New: 3D").click();
  await expect(page.getByRole("status").first()).toHaveText("Untitled 1");
  const others = errors.filter((why) => !why.includes("ERR_FAILED"));
  errors.splice(0, errors.length, ...others);
});

test("whoever leaves before the example is saved sees it the next time", async ({ page }) => {
  const top = page.getByRole("status").first();
  // All of it is written but which project opens the next time.
  await inSaver(
    page,
    "const {getFileHandle}=FileSystemDirectoryHandle.prototype;" +
      "FileSystemDirectoryHandle.prototype.getFileHandle=function(name,how){" +
      'return how?.create&&name.startsWith("last.")?new Promise(()=>{}):' +
      "getFileHandle.call(this,name,how)};",
  );
  await page.goto("/");
  await expect(top).toHaveText("First light");
  await expect(page.getByLabel("Entities").locator("[aria-pressed]").first()).toBeVisible();
  await page.context().unroute(/\/saver-.*\.js$/);
  await page.reload();
  await expect(top).toHaveText("First light");
});

test("the example can be taken along whole, with its sound", async ({ page }, info) => {
  await page.goto("/");
  await expect(page.getByRole("status").first()).toHaveText("First light");
  const zip = async (name: string) => {
    const coming = page.waitForEvent("download");
    await button(page, "Download the project").click();
    const file = info.outputPath(name);
    await (await coming).saveAs(file);
    const all = execFileSync("unzip", ["-Z1", file]).toString().trim().split("\n");
    expect(new Set(all).size).toBe(all.length);
    const sounds = execFileSync("unzip", ["-p", file, "assets/*"]);
    const both = ["bell", "light"].map((name) =>
      readFileSync(`packages/editor/src/example/${name}.opus`),
    );
    expect(sounds.length).toBe(both.reduce((sum, { length }) => sum + length, 0));
    for (const one of both) expect(sounds.includes(one)).toBe(true);
    return all;
  };
  const first = await zip("first.zip");
  await page.reload();
  await expect(page.getByRole("status").first()).toHaveText("First light");
  expect(await zip("second.zip")).toEqual(first);
});
