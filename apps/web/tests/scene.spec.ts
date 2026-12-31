import { cpSync, readFileSync, writeFileSync } from "node:fs";
import { expect, type Page, type TestInfo, test } from "@playwright/test";
import { howMany, listen } from "./help/film.ts";
import { call } from "./help/kept.ts";

test.use({ viewport: { width: 1601, height: 1200 } });
listen();

const list = (page: Page) => page.getByRole("tree", { name: "In this scene" });
const lines = (page: Page) => list(page).getByRole("treeitem");
const row = (page: Page, name: string) => list(page).getByTitle(name, { exact: true });
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const only = (page: Page) => page.getByRole("button", { name: "Only what this shot shows" });
const [SHOT, FAR] = ["sh_01kdvdna0pe00800000000000p", "-300"];

async function open(page: Page, folder = "tests/projects/two-shots") {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles(folder);
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
}

test("one is called by its own name, hidden and put somewhere else", async ({ page }) => {
  await open(page);
  const all = ["Cast 1", "Box", "Cameras 2", "Camera A (camera)", "Camera B (camera)"];
  await expect(lines(page)).toHaveText([...all, "Background and props 2", "Floor", "Ball"]);
  const steps = await howMany(history(page));

  await row(page, "Ball").dblclick();
  const name = page.getByLabel("Its name in this scene");
  await expect(name).toBeFocused();
  await expect(name).toHaveValue("Ball");
  await name.fill("Moon");
  await name.press("Enter");
  await expect(row(page, "Moon")).toBeVisible();
  await expect(list(page)).toBeFocused();
  await expect(history(page)).toHaveCount(steps + 1);
  // What it is made of is still called the same.
  await expect(page.getByRole("button", { name: "Ball (prop)" })).toBeVisible();
  await page.keyboard.press("F2");
  await name.fill("Sun");
  await name.press("Escape");
  await expect(row(page, "Moon")).toBeVisible();
  await expect(history(page)).toHaveCount(steps + 1);

  await row(page, "Moon").locator("[data-eye]").click();
  await expect(lines(page).filter({ hasText: "Moon" })).toHaveAccessibleName("Moon, hidden");
  const placement = await row(page, "Moon").getAttribute("data-row");
  const seen = async () => JSON.parse(await call(page, "shot.seen", { shot: SHOT })).placements;
  expect(await seen()).not.toContain(placement);
  await row(page, "Moon").locator("[data-eye]").click();
  await expect(lines(page).filter({ hasText: "Moon" })).toHaveAccessibleName("Moon");
  expect(await seen()).toContain(placement);

  // Between two lines, by hand and by keys.
  const high = 24;
  await row(page, "Moon").dragTo(row(page, "Floor"), { targetPosition: { x: 60, y: 2 } });
  await expect(lines(page)).toHaveText([...all, "Background and props 2", "Moon", "Floor"]);
  await row(page, "Moon").dragTo(row(page, "Floor"), { targetPosition: { x: 60, y: high - 2 } });
  await expect(lines(page)).toHaveText([...all, "Background and props 2", "Floor", "Moon"]);
  await row(page, "Moon").click();
  await page.keyboard.press("Alt+ArrowUp");
  await expect(lines(page)).toHaveText([...all, "Background and props 2", "Moon", "Floor"]);
  await expect(row(page, "Moon")).toHaveAttribute("aria-selected", "true");
  // Where it is already it does not go again.
  await expect(history(page)).toHaveCount(steps + 6);
  await page.keyboard.press("Alt+ArrowUp");
  await page.keyboard.press("Alt+ArrowDown");
  await expect(lines(page)).toHaveText([...all, "Background and props 2", "Floor", "Moon"]);
  await expect(history(page)).toHaveCount(steps + 7);
});

test("what gets a way of its own joins the cast, and leaves it without", async ({ page }) => {
  await open(page);
  await expect(lines(page).first()).toHaveText("Cast 1");
  await row(page, "Ball").click();
  await page.keyboard.press("p");
  const picture = await page.locator("[data-panel=view] canvas").first().boundingBox();
  if (!picture) throw new Error("there is no picture");
  for (const x of [0.3, 0.6]) {
    await page.mouse.click(picture.x + picture.width * x, picture.y + picture.height * 0.8);
  }
  await page.keyboard.press("Enter");
  await expect(lines(page).first()).toHaveText("Cast 2");
  await page.keyboard.press("Control+z");
  await expect(lines(page).first()).toHaveText("Cast 1");
  await expect(lines(page).last()).toHaveText("Ball");
});

/** The two shots, with so many more boxes far behind everything that is seen. */
function many(info: TestInfo, count: number): string {
  const folder = info.outputPath("project");
  cpSync("tests/projects/two-shots", folder, { recursive: true });
  const file = `${folder}/scenes/sc_01kdvdna02e008000000000002/placements.jsonl`;
  const rows = Array.from({ length: count }, (_, n) => {
    // Below the floor, where no camera sees them.
    const at = { p: [(n % 40) - 20, Number(FAR), -n / 40] };
    const [id, order] = [`pl_01kdvdna06e00800000001${`${n}`.padStart(4, "0")}`, `c${1e4 + n}`];
    const entity = "en_01kdvdna05e008000000000005";
    return JSON.stringify({ id, entity, order, label: `Far ${n}`, at });
  });
  writeFileSync(file, `${readFileSync(file, "utf8").trimEnd()}\n${rows.join("\n")}\n`);
  return folder;
}

test("of very many only those are listed that the shot shows", async ({ page }, info) => {
  test.setTimeout(120_000);
  await open(page, many(info, 3000));
  const rest = lines(page).filter({ hasText: /^Background/ });
  await expect(rest).toHaveText("Background and props 3,002");
  await expect(rest).toHaveAttribute("aria-expanded", "false");
  const looking = page.locator("[data-looking]");
  await only(page).click();
  const those = ["Cast 1", "Box", "Cameras 1", "Camera A (camera)"];
  await expect(lines(page)).toHaveText([...those, "Background and props 2", "Floor", "Ball"], {
    timeout: 60_000,
  });
  await expect(looking).toHaveCount(0, { timeout: 60_000 });
  await expect(page.locator("[data-in-shot]")).toHaveText("3 of 3,005");
  await page.screenshot({ path: info.outputPath("in-shot.png") });

  // What is changed is looked for again: the ball goes behind the camera.
  await row(page, "Ball").click();
  const z = page.getByLabel("z", { exact: true }).first();
  await z.fill("500");
  await z.press("Enter");
  await expect(lines(page)).toHaveText([...those, "Background and props 1", "Floor"], {
    timeout: 60_000,
  });
  // The other shot has its own camera.
  await page.getByLabel("Frame", { exact: true }).fill("70");
  await expect(lines(page).filter({ hasText: "(camera)" })).toHaveText(["Camera B (camera)"]);
  await only(page).click();
  await expect(rest).toHaveText("Background and props 3,002");
});
