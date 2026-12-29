import { expect, test } from "@playwright/test";

test("everybody can measure how fast it is on their own computer", async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto("/");
  const link = page.getByRole("link", { name: "Measure the speed" });
  await expect(link).toHaveAttribute("href", "speed.html");
  await page.goto("/speed.html?seconds=0.2&things=50");
  await page.getByRole("button", { name: "Measure" }).click();
  await expect(page.getByRole("status")).toHaveText("Done", { timeout: 90_000 });
  const said = page.locator("pre");
  await expect(said).toContainText("50 things, 5 move, 1 lamps, 320 x 180");
  await expect(said).toContainText(/a picture: \d.* ms/);
  await expect(said).toContainText(/playing: \d.* a second of/);
  await expect(said).toContainText(/one change \d.* ms/);
  await expect(page.getByRole("button", { name: "Copy" })).toBeEnabled();
});

test("without a graphics card a picture begins with half its points, until somebody chooses", async ({
  page,
}) => {
  await page.goto("/");
  const quality = page.getByRole("combobox", { name: "Quality" });
  // The browser of these tests has none.
  await expect(quality).toHaveValue("half");
  await quality.selectOption("Quarter");
  await page.reload();
  await expect(quality).toHaveValue("quarter");
});
