import { expect, type Page, test } from "@playwright/test";

async function open(page: Page, project: string) {
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles(`tests/projects/${project}`);
  await expect(page.getByLabel("Frame", { exact: true })).toBeVisible();
}

const inside = (page: Page) => page.getByRole("list", { name: "Inside the project" });
const sleeping = (page: Page) => page.getByRole("list", { name: "Written, does nothing yet" });
const field = (page: Page, name: string) =>
  page.getByRole("group", { name: "All fields" }).getByLabel(name, { exact: true });

async function enter(page: Page, name: string, text: string) {
  await field(page, name).fill(text);
  await field(page, name).press("Enter");
}

test("every field can be written, taken back and is there again", async ({ page }) => {
  await open(page, "two-shots");
  await page.getByText("Inside the project").click();
  await expect(sleeping(page)).toBeEmpty();
  await inside(page).getByRole("button", { name: "Layer 1" }).click();
  await expect(field(page, "weight")).toHaveValue("");

  await enter(page, "weight", "0.5");
  await expect(field(page, "weight")).not.toHaveAttribute("data-unsent");
  await expect(field(page, "weight")).toHaveValue("0.5");
  await expect(sleeping(page)).toBeEmpty();
  // A layer that is about some parts is left out as a whole, and that is not nothing.
  await enter(page, "mask", '["armL"]');
  await expect(field(page, "mask")).not.toHaveAttribute("data-unsent");
  await expect(field(page, "mask")).toHaveValue('["armL"]');
  await expect(sleeping(page)).toBeEmpty();
  const face = '{"smile":{"keys":[{"t":0,"v":1}]}}';
  await enter(page, "face", face);
  const asleep = page.getByText("written, does nothing yet", { exact: true });
  await expect(asleep).toHaveCount(1);
  await expect(sleeping(page)).toHaveText("Box · takes 0 layers 0 face");
  await page.locator('[data-do="history.undo"]').first().click();
  await expect(field(page, "face")).toHaveValue("");
  await expect(sleeping(page)).toBeEmpty();
  await page.locator('[data-do="history.redo"]').first().click();
  await expect(field(page, "face")).toHaveValue(face);
  await expect(field(page, "weight")).toHaveValue("0.5");

  // What is no value is not sent, and what the engine does not take is said where that always is.
  await enter(page, "weight", "0,5");
  await expect(field(page, "weight")).toHaveAttribute("data-unsent");
  await expect(page.getByRole("group", { name: "All fields" })).toContainText("JSON");
  await field(page, "weight").fill("{");
  await field(page, "weight").press("Tab");
  await expect(page.getByRole("group", { name: "All fields" })).toContainText("property name");
  await expect(field(page, "weight")).toHaveValue("{");
  await enter(page, "weight", '"much"');
  await expect(page.getByRole("alert")).toContainText('"weight" should be');

  await inside(page).getByRole("button", { name: "Ball", exact: true }).click();
  await enter(page, "clock", '{"shift":705600000}');
  await expect(sleeping(page)).toContainText("Ball · clock");
  await page.getByLabel("Shown").click();
  await expect(field(page, "show")).toHaveValue('{"picture":false,"shadow":false,"mirror":false}');
  await page.getByLabel("Shown").click();
  await expect(field(page, "show")).toHaveValue("");

  await expect(page.locator("[data-saved]")).toHaveText(/^Saved/);
  await page.reload();
  await page.getByText("Inside the project").click();
  await expect(sleeping(page).getByRole("listitem")).toHaveText([
    "Box · takes 0 layers 0 face",
    "Ball · clock",
  ]);
});

test("what lies in no other list is chosen from what does nothing yet", async ({ page }) => {
  await open(page, "every-field");
  await page.getByText("Inside the project").click();
  await expect(sleeping(page).getByRole("listitem")).toHaveCount(167);
  await sleeping(page)
    .getByRole("button", { name: /^bt_.*1 · beat$/ })
    .click();
  await enter(page, "text", '"She waits"');
  await expect(field(page, "text")).not.toHaveAttribute("data-unsent");
  await expect(field(page, "text")).toHaveValue('"She waits"');
  // Nothing in any other list changed, and it is asked for again all the same.
  await page.locator('[data-do="history.undo"]').first().click();
  await expect(field(page, "text")).toHaveValue(/She opens the door/);
});
