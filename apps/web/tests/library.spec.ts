import { cpSync, readFileSync, writeFileSync } from "node:fs";
import { expect, type Page, type TestInfo, test } from "@playwright/test";
import { listen } from "./help/film.ts";
import { call } from "./help/kept.ts";

listen();

const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const list = (page: Page) => page.getByRole("list", { name: "Entities", exact: true });
const line = (page: Page, name: string) => list(page).getByRole("button", { name, exact: true });
const heads = (page: Page) => list(page).getByRole("heading");
const rows = (page: Page) =>
  page.getByRole("tree", { name: "In this scene" }).locator("[aria-selected]");

async function open(page: Page, folder = "tests/projects/two-shots") {
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles(folder);
  await expect(field(page, "Frame")).toBeVisible();
}

test("somebody is made, named, put elsewhere, copied and deleted", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  const from = Date.now();
  await press(page, "+ Make");
  await press(page, "Person");
  await page.keyboard.type("Mina");
  await page.keyboard.press("Enter");
  await expect(line(page, "Mina (person)")).toBeVisible();
  expect(Date.now() - from).toBeLessThan(2000);

  // What is typed stays when something else stands for it.
  await press(page, "+ Make");
  await press(page, "Vehicle");
  await expect(page.getByRole("button", { name: "Box", exact: true })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await page.keyboard.type("Bus");
  await press(page, "Capsule");
  await expect(field(page, "Name of the new one")).toHaveValue("Bus");
  await press(page, "Box");
  await page.keyboard.press("Enter");
  await press(page, "+ Make");
  await press(page, "Ball");
  await page.keyboard.press("Enter");
  await expect(line(page, "Ball 1 (prop)")).toBeVisible();
  await expect(heads(page)).toHaveText(["People 1", "Vehicles 1", "Props 1"]);

  await line(page, "Bus (vehicle)").click();
  for (const [name, is] of [
    ["width", "1.8"],
    ["height", "1.5"],
    ["depth", "4.2"],
  ] as const)
    await expect(field(page, name)).toHaveValue(is);
  await page
    .getByRole("combobox", { name: "Category", exact: true })
    .selectOption({ label: "Prop" });
  await expect(heads(page)).toHaveText(["People 1", "Props 2"]);
  await press(page, "Undo");
  await expect(heads(page)).toHaveText(["People 1", "Vehicles 1", "Props 1"]);

  // Where it is written in the list it can be written anew.
  const name = field(page, "New name of Mina");
  await line(page, "Mina (person)").dblclick();
  await name.fill("Nobody");
  await page.keyboard.press("Escape");
  await expect(line(page, "Mina (person)")).toBeVisible();
  await line(page, "Mina (person)").dblclick();
  await name.fill("");
  await page.keyboard.press("Enter");
  await line(page, "Mina (person)").dblclick();
  await name.fill("Ada");
  await line(page, "Bus (vehicle)").click();
  await expect(line(page, "Ada (person)")).toBeVisible();

  // Those that are called the same have a number beside it.
  await line(page, "Bus (vehicle)").dblclick();
  await field(page, "New name of Bus").fill("Ada");
  await page.keyboard.press("Enter");
  await expect(line(page, "Ada (1) (person)")).toBeVisible();
  await expect(line(page, "Ada (2) (vehicle)")).toBeVisible();

  // Nobody stands anywhere yet, so there is nothing to ask.
  await press(page, "Duplicate");
  await expect(line(page, "Ada 2 (vehicle)")).toBeVisible();
  await press(page, "Delete");
  await expect(line(page, "Ada (person)")).toBeVisible();
  await expect(line(page, "Ada 2 (vehicle)")).toBeVisible();
  await expect(heads(page)).toHaveText(["People 1", "Vehicles 1", "Props 1"]);
});

test("what stands somewhere is only deleted when somebody means it", async ({ page }) => {
  await open(page);
  await expect(heads(page)).toHaveText(["Background 1", "Props 2", "Cameras 2"]);
  await line(page, "Camera A (camera)").click();
  await press(page, "Delete");
  const asks = page.getByRole("alertdialog");
  await expect(asks).toContainText(
    "Camera A stands in 1 place. It goes from there too. 1 shot loses its camera.",
  );
  await press(page, "Keep it");
  await expect(asks).toHaveCount(0);
  await expect(rows(page)).toHaveCount(5);
  await press(page, "Delete");
  await press(page, "Delete it");
  await expect(line(page, "Camera A (camera)")).toHaveCount(0);
  await expect(rows(page)).toHaveCount(4);
  await press(page, "Undo");
  await expect(rows(page)).toHaveCount(5);
  await expect(heads(page)).toHaveText(["Background 1", "Props 2", "Cameras 2"]);
});

test("a name is put together in the same way wherever it is written", async ({ page }) => {
  await open(page);
  const apart = "\u1106\u116e\u11ab e\u0301";
  const args = { entity: "en_01kdvdna05e008000000000005", name: ` ${apart}\n2 ` };
  await call(page, "entity.rename", args);
  await expect(line(page, "문 é 2 (prop)")).toBeVisible();
  // As exactly these letters, and not only as what looks the same.
  const text = await list(page).innerText();
  expect(text).toContain("문 é 2");
  const long = await call(page, "entity.rename", { ...args, name: "문".repeat(201) });
  expect(long).toContain("has 201 letters");
  // While a syllable is being put together, Enter belongs to the keyboard.
  await press(page, "+ Make");
  await press(page, "Person");
  const name = field(page, "Name of the new one");
  await name.fill("문");
  await name.dispatchEvent("keydown", { key: "Enter", isComposing: true, bubbles: true });
  await expect(name).toHaveValue("문");
  await expect(heads(page)).toHaveText(["Background 1", "Props 2", "Cameras 2"]);
  await press(page, "Find");
  await page.getByRole("dialog").getByRole("combobox").fill("삭제");
  const found = page.getByRole("dialog").getByRole("option");
  await expect(found.filter({ hasText: "엔티티 지우기" })).toBeVisible();
  await expect(found.filter({ hasText: "씬에서 빼기" })).toBeVisible();
});

const look = (page: Page, name: string) => line(page, name).locator("canvas");
const colorsOf = (canvas: HTMLCanvasElement) => {
  const points = canvas.getContext("2d")?.getImageData(0, 0, canvas.width, canvas.height).data;
  return new Set(new Uint32Array(points?.buffer ?? new ArrayBuffer())).size;
};

/** The two shots, with a thousand more boxes that nobody put anywhere. */
function thousand(info: TestInfo): string {
  const folder = info.outputPath("project");
  cpSync("tests/projects/two-shots", folder, { recursive: true });
  const box = readFileSync(`${folder}/entities/en_01kdvdna05e008000000000005.json`, "utf8");
  for (let n = 0; n < 1000; n++) {
    const end = `${n}`.padStart(4, "0");
    const id = `en_01kdvdna06e00800000001${end}`;
    const is = { ...JSON.parse(box), id, name: `Star ${n}`, order: `c${end}` };
    writeFileSync(`${folder}/entities/${id}.json`, JSON.stringify(is));
  }
  // It has to play for as long as a slow machine needs to look at it.
  const film = `${folder}/films/fi_01kdvdna01e008000000000001/shots.jsonl`;
  const shots = readFileSync(film, "utf8");
  writeFileSync(film, shots.replace('"length":1764000000', '"length":42336000000'));
  return folder;
}

test("everything with a shape shows it, and only what changed is drawn again", async ({ page }) => {
  // So that all of them are seen.
  await page.setViewportSize({ width: 1400, height: 1800 });
  await open(page);
  const drawn = async (box: string) => {
    await expect(look(page, "Box (prop)")).toHaveAttribute("data-drawn", box);
    for (const name of ["Floor (background)", "Ball (prop)"]) {
      await expect(look(page, name)).toHaveAttribute("data-drawn", "1");
    }
  };
  await drawn("1");
  for (const name of ["Box (prop)", "Ball (prop)"]) {
    expect(await look(page, name).evaluate(colorsOf)).toBeGreaterThan(5);
  }
  await expect(list(page).locator("canvas")).toHaveCount(3);
  const blue = { base_color: { space: "srgb", v: [0, 0, 1] } };
  const args = { entity: "en_01kdvdna05e008000000000005", values: blue };
  await call(page, "entity.setMaterial", args);
  await drawn("2");
});

test("of a thousand only those are drawn that are seen, and none while the film plays", async ({
  page,
}, info) => {
  await open(page, thousand(info));
  const all = list(page).locator("canvas");
  const wait = async () => {
    await expect(all.first()).toBeVisible();
    await expect(list(page).locator('canvas[data-drawn="0"]')).toHaveCount(0);
  };
  await wait();
  expect(await all.count()).toBeLessThan(40);
  await press(page, "Play");
  await expect(page.getByRole("button", { name: "Stop", exact: true })).toBeVisible();
  await line(page, "Star 900 (prop)").scrollIntoViewIfNeeded();
  await expect(look(page, "Star 900 (prop)")).toHaveAttribute("data-drawn", "0");
  await page.waitForTimeout(500);
  await expect(look(page, "Star 900 (prop)")).toHaveAttribute("data-drawn", "0");
  await press(page, "Stop");
  await wait();
  expect(await all.count()).toBeLessThan(40);
});
