import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";

test("everybody can read what is new, the newest first", async ({ page }) => {
  await page.goto("/");
  const link = page.getByRole("link", { name: "What is new" });
  await expect(link).toHaveAttribute("href", "updates.html");
  await page.goto("/updates.html");
  const text = readFileSync("CHANGELOG.md", "utf8");
  const days = [...text.matchAll(/^## (.+)$/gm)].map(([, day]) => day ?? "");
  expect(days).toEqual(days.toSorted().reverse());
  await expect(page.getByRole("heading", { level: 2 })).toHaveText(days);
  await expect(page.getByRole("listitem")).toHaveCount(text.match(/^- /gm)?.length ?? 0);
  // Nothing of how it is written is left over.
  await expect(page.locator("main")).not.toContainText(/\*|\]\(/);
});
