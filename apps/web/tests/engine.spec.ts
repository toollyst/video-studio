import { expect, test } from "@playwright/test";

test("a project goes in and the right picture comes out", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));

  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  await expect(page.getByRole("status")).toHaveText("Untitled");

  // The same picture that the desktop engine is checked against.
  await page.getByRole("slider").fill("3");
  await expect(async () => {
    const picture = await page.locator("canvas").screenshot();
    expect(picture).toMatchSnapshot("test-card.png", { threshold: 0.02, maxDiffPixels: 0 });
  }).toPass({ timeout: 10_000 });

  expect(errors).toEqual([]);
});

test("when the graphics card stops, the page says so", async ({ page, browser }) => {
  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  const chromium = await browser.newBrowserCDPSession();
  await chromium.send("Browser.crashGpuProcess");
  await expect(page.locator("main")).toHaveAttribute("data-state", "failed");
  await expect(page.getByRole("status")).toContainText("the graphics card stopped");
});
