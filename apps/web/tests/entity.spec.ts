import { cpSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, type Page, test } from "@playwright/test";

const SCENE = "scenes/sc_01kdvdna02e008000000000002/placements.jsonl";

async function open(page: Page, project: string) {
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles(project);
  await expect(page.getByLabel("Frame", { exact: true })).toBeVisible();
}

const list = (page: Page, name: string) => page.getByRole("list", { name, exact: true });
const values = (page: Page) => page.getByRole("group", { name: "Where it came from" });

test("what an entity says is found inside it, and where it came from is kept", async ({ page }) => {
  await open(page, "tests/projects/every-field");
  // Also the text of its programs was read.
  await expect(page.getByText("is missing")).toHaveCount(0);
  await list(page, "Entities").getByRole("button", { name: "Truck" }).click();
  await expect(values(page).getByLabel("License")).toHaveValue("CC-BY-4.0");
  await expect(values(page).getByLabel("Made with AI?")).toHaveValue("mixed");

  await page.getByText("Inside the project").click();
  // The list of all entities has the same heading, and is there before this one is.
  const inside = page.locator("details", { has: page.getByText("Inside the project") });
  await inside.getByText("Entities", { exact: true }).click();
  await page.getByText("Inside Truck").click();
  for (const [name, count] of [
    ["Parts", 3],
    ["Edits", 2],
    ["Releases", 1],
    ["Materials", 1],
    ["Code", 2],
  ]) {
    await page.getByText(`${name} (${count})`).click();
  }
  await expect(list(page, "Parts").getByRole("button")).toHaveText([
    "All of it",
    "Body_01",
    "Door_L",
  ]);
  await expect(list(page, "Edits").getByRole("button")).toHaveText(["Round", "hair "]);
  await expect(list(page, "Releases").getByRole("button")).toHaveText(["1 First"]);
  await expect(list(page, "Materials").getByRole("button")).toHaveText([
    "main",
    "Layer Old",
    "Layer Rust",
  ]);
  const all = page.getByRole("group", { name: "All fields" });
  await list(page, "Code").getByRole("button", { name: "Text" }).first().click();
  await expect(all.getByLabel("text", { exact: true })).toHaveValue(/fn paint/);
  await list(page, "Parts").getByRole("button", { name: "Door_L" }).click();
  await expect(all.getByLabel("size", { exact: true })).toHaveValue("[0.1,1,1.1]");

  const by = values(page).getByLabel("Made by");
  await by.fill("Somebody else");
  await by.press("Enter");
  await values(page).getByLabel("License").fill("MIT");
  await values(page).getByLabel("License").press("Enter");
  await values(page).getByLabel("Made with AI?").selectOption("Yes");
  await values(page).getByLabel("Address").fill("");
  await values(page).getByLabel("Address").press("Enter");
  await expect(values(page).getByLabel("Address")).not.toHaveAttribute("data-unsent");
  await expect(page.locator("[data-saved]")).toHaveText(/^Saved/);
  await page.reload();
  await list(page, "Entities").getByRole("button", { name: "Truck" }).click();
  const is = ["Made by", "License", "Address", "Received", "Made with AI?"];
  const says = async (wanted: string[]) => {
    for (const [at, name] of is.entries())
      await expect(values(page).getByLabel(name)).toHaveValue(wanted[at] ?? "");
  };
  await says(["Somebody else", "MIT", "", "2026-12-23", "ai"]);
  for (let n = 0; n < 4; n++) await page.locator('[data-do="history.undo"]').first().click();
  await says(["Someone", "CC-BY-4.0", "https://example.com/truck", "2026-12-23", "mixed"]);
});

test("what nobody knows is a grey box with its name, and can be chosen", async ({ page }, info) => {
  const folder = info.outputPath("unknown");
  cpSync("tests/projects/two-shots", folder, { recursive: true });
  const names = ["Cloud", "Smoke", "Storm"];
  const lines = names.map((name, n) => {
    const id = `${n}`.padStart(26, "0");
    const entity = { format: "entity/10", id: `en_${id}`, name, order: `a${n + 6}` };
    const rest = { category: "prop", parts: { main: { kind: "새것", body: { newer: 1 } } } };
    writeFileSync(join(folder, `entities/en_${id}.json`), JSON.stringify({ ...entity, ...rest }));
    const at = { p: [n * 4 - 4, 3.5, 2] };
    return JSON.stringify({ id: `pl_${id}`, entity: `en_${id}`, order: `a${n + 6}`, at });
  });
  writeFileSync(join(folder, SCENE), `${lines.join("\n")}\n`, { flag: "a" });
  await open(page, folder);
  const boxes = page.locator("[data-panel=view] [data-box]");
  await expect(boxes).toHaveText(names);
  await expect(page.getByText("Not as it should be yet")).toHaveCount(0);
  await expect(page.getByText('Smoke: "새것" is not known here')).toBeVisible();
  const { x = 0, y = 0, width = 0, height = 0 } = (await boxes.nth(1).boundingBox()) ?? {};
  await page.mouse.click(x + width / 2, y + height / 2);
  const smoke = page.getByRole("treeitem", { name: "Smoke" });
  await expect(smoke).toHaveAttribute("aria-selected", "true");
});
