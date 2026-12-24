import { expect, type Page, test } from "@playwright/test";
import { preview } from "vite";

// Somebody who was never here before.
test.use({ storageState: { cookies: [], origins: [] } });

let errors: string[] = [];
test.beforeEach(({ page }) => {
  errors = [];
  page.on("pageerror", ({ message }) => errors.push(message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
});
test.afterEach(() => expect(errors).toEqual([]));

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const car = (page: Page) => page.getByLabel("Entities").locator("[aria-pressed]").nth(3);
const frame = async (page: Page) => +(await page.getByLabel("Frame", { exact: true }).inputValue());

async function plays(page: Page) {
  await expect(page.getByRole("status").first()).toHaveText("First film");
  await expect(button(page, "Stop")).toBeVisible();
  const before = await frame(page);
  await expect.poll(() => frame(page)).toBeGreaterThan(before);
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
  await expect(car(page)).toHaveText("Bus (prop)");
}

test("the example plays for whoever is here first, in a folder of a site too", async ({ page }) => {
  page.on("requestfailed", (request) => errors.push(request.url()));
  page.on("response", (answer) => answer.status() >= 400 && errors.push(answer.url()));
  const server = await preview({ root: "apps/web", base: "/video-studio/", preview: { port: 0 } });
  await page.goto(server.resolvedUrls?.local[0] ?? "");
  await plays(page);
  const canvas = page.locator("[data-panel=view] canvas");
  const before = await canvas.screenshot();
  await page.waitForTimeout(1000);
  expect((await canvas.screenshot()).equals(before)).toBe(false);
  await server.close();
});

test("whoever comes back finds what was open last, and it stands", async ({ page }) => {
  page.on("dialog", (dialog) => dialog.accept());
  await page.goto("/");
  await plays(page);
  await rename(page);
  await reload(page, "First film");
  await expect(car(page)).toHaveText("Bus (prop)");
  await button(page, "New: 3D").click();
  await reload(page, "Untitled 1");
  await page.keyboard.press("ControlOrMeta+k");
  await page.keyboard.type("example");
  await page.keyboard.press("Enter");
  await plays(page);
});

test("the example opens as new as it was, and what was open stays", async ({ page }) => {
  await page.goto("/");
  await expect.poll(() => frame(page)).toBeGreaterThan(30);
  await button(page, "Open the example").click();
  await expect.poll(() => frame(page), { intervals: [100] }).toBeLessThan(20);
  await plays(page);
  await rename(page);
  for (const answer of ["dismiss", "accept"] as const) {
    const asked = page.waitForEvent("dialog").then((dialog) => dialog[answer]());
    await button(page, "Open the example").click();
    await asked;
    await expect(car(page)).toHaveText(answer === "accept" ? "Car (prop)" : "Bus (prop)");
  }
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
  errors = errors.filter((why) => !why.includes("ERR_FAILED"));
});
