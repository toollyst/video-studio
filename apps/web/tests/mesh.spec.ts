import { expect, test } from "@playwright/test";

test("what is chosen says what its shape is made of", async ({ page }, info) => {
  await page.goto("/");
  const open = page.getByLabel("Open a project folder");
  await expect(open).toBeEnabled();
  await open.setInputFiles("tests/projects/two-shots");
  const shape = page.getByRole("region", { name: "Shape" });
  const choose = (name: string) => {
    const all = page.getByRole("list", { name: "Entities", exact: true });
    return all
      .locator('[data-do="view.choose"]')
      .filter({ hasText: new RegExp(`^${name} \\(`) })
      .click();
  };
  await expect(shape).toHaveCount(0);
  await choose("Box");
  await expect(shape).toHaveText("8 points · 6 faces · 12 triangles · 0 parts · 1 uv set");
  await shape.scrollIntoViewIfNeeded();
  await page.screenshot({ path: info.outputPath("mesh.png") });
  await choose("Ball");
  // As many as `kino_mesh` counts in its own test.
  await expect(shape).toHaveText("1986 points · 2048 faces · 3968 triangles · 0 parts · 1 uv set");
  await choose("Floor");
  await expect(shape).toHaveText("4 points · 1 faces · 2 triangles · 0 parts · 1 uv set");
  await choose("Camera A");
  await expect(shape).toHaveText("it has no shape that can be read yet");
});
