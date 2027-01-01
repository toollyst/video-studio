import { expect, test } from "@playwright/test";
import { trial } from "./help/trial.ts";

test("a new way for pictures shows every shot before and after, and a shot can keep the old one", async ({
  page,
}, info) => {
  await trial(page);
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles("tests/projects/two-shots");
  await expect(page.getByLabel("Frame", { exact: true })).toBeVisible();
  await page.getByText("Inside the project").click();
  await page.getByText("Ways of calculating").click();
  const light = page
    .getByRole("table", { name: "Ways of calculating" })
    .getByRole("row", { name: /^Light on surfaces/ });
  await expect(light).toHaveText("Light on surfaces1Look at every shot (2)");
  await light.getByRole("button", { name: "Look at every shot" }).click();
  const says = page.locator("details output", { hasText: "looked at" });
  const shots = page.getByRole("list", { name: "What changes with light 2" }).getByRole("listitem");
  await expect(says).toHaveText("2 of 2 shots looked at, 2 of them change");
  await expect(shots).toHaveText([
    /\d+\.\d % different, most in frame \d+now \(1\)new \(2\)Keep this shot as it is$/,
    /\d+\.\d % different, most in frame \d+now \(1\)new \(2\)Keep this shot as it is$/,
  ]);
  await expect(shots.locator("canvas:not([data-drawn='0'])")).toHaveCount(4);
  await shots.first().scrollIntoViewIfNeeded();
  await page.screenshot({ path: info.outputPath("compare.png"), fullPage: true });

  const first = shots.filter({ hasText: "001-0010" });
  await first.getByRole("button", { name: "Keep this shot as it is" }).click();
  await expect(light).toContainText("On their own: 001-0010 (1)");
  await light.getByRole("button", { name: "Use the new way" }).click();
  await expect(light).toHaveText(/^Light on surfaces2newestOn their own: 001-0010 \(1\)/);
  // Now only the one that stayed as it was would change.
  await expect(says).toHaveText("2 of 2 shots looked at, 1 of them change");
  await expect(shots).toHaveCount(1);
  await first.getByRole("button", { name: "As the project" }).click();
  await expect(light).toHaveText("Light on surfaces2newest");
});
