import { expect, test } from "@playwright/test";

test("a browser that cannot do it is told why", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-state", "failed");
  await expect(page.getByRole("status")).toContainText("no usable graphics card");
});
