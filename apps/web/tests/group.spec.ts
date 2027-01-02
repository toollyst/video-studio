import { expect, type Page, test } from "@playwright/test";
import { listen } from "./help/film.ts";
import { call } from "./help/kept.ts";
import { film } from "./help/still.ts";

test.use({ viewport: { width: 1601, height: 1200 } });
listen();

const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const rows = (page: Page) =>
  page.getByRole("tree", { name: "In this scene" }).locator("[aria-selected]");
const row = (page: Page, name: string) => rows(page).filter({ hasText: name });
const scenes = (page: Page) => page.getByRole("list", { name: "Scenes" }).getByRole("listitem");
const within = (page: Page) => page.getByRole("navigation", { name: "What this is in" });
const canvas = (page: Page) => page.locator("[data-panel=view] canvas");

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
}

async function group(page: Page) {
  await row(page, "Ball").click();
  await row(page, "Box").click({ modifiers: ["Control"] });
  await page.keyboard.press("Control+g");
  await expect(row(page, "Group 1")).toHaveAttribute("aria-selected", "true");
}

/** How many points of two pictures of the page differ by more than one step of 255. */
const differ = (page: Page, a: Buffer, b: Buffer) =>
  page.evaluate(
    async (all) => {
      const [a, b] = await Promise.all(
        all.map(async (one) => {
          const is = await createImageBitmap(await (await fetch(one)).blob());
          const to = new OffscreenCanvas(is.width, is.height).getContext("2d");
          to?.drawImage(is, 0, 0);
          return [...(to?.getImageData(0, 0, is.width, is.height).data ?? [])];
        }),
      );
      return a?.filter((x, i) => Math.abs(x - (b?.[i] ?? 0)) > 1).length;
    },
    [a, b].map((png) => `data:image/png;base64,${png.toString("base64")}`),
  );

/** The picture when nothing is chosen, so that no line lies around anything. */
const plain = async (page: Page) => {
  await page.keyboard.press("Escape");
  await expect(page.locator("[aria-selected=true]")).toHaveCount(0);
  return film(page);
};

test("several things become one, are changed in it, and are several again", async ({ page }) => {
  await open(page);
  const before = await plain(page);
  await group(page);
  await expect(rows(page)).toHaveCount(4);
  await expect(scenes(page)).toHaveCount(1);
  expect(await differ(page, before, await plain(page))).toBe(0);

  // Two presses on it in the picture go into it, and the way leads out again.
  await page.screenshot({ path: "/tmp/claude-0/s/629812156055/scratchpad/g1.png" });
  await row(page, "Group 1").click();
  await film(page);
  await page.screenshot({ path: "/tmp/claude-0/s/629812156055/scratchpad/g3.png" });
  await page.keyboard.press("Escape");
  const box = await canvas(page).first().boundingBox();
  if (!box) throw new Error("there is no picture");
  await page.mouse.dblclick(box.x + box.width * 0.662, box.y + box.height * 0.615);
  await expect(within(page)).toHaveText(/▸ Group 1$/);
  await expect(rows(page)).toHaveCount(2);
  await film(page);
  await page.screenshot({ path: "/tmp/claude-0/s/629812156055/scratchpad/g2.png" });
  await expect(scenes(page)).toHaveCount(1);
  await row(page, "Ball").click();
  await page.getByLabel("size", { exact: true }).fill("2");
  await page.getByLabel("size", { exact: true }).press("Enter");
  await expect(page.getByRole("button", { name: "Undo", exact: true })).toBeEnabled();
  await within(page).getByRole("button").click();
  await expect(within(page)).toHaveCount(0);
  await expect(row(page, "Group 1")).toHaveAttribute("aria-selected", "true");

  const larger = await plain(page);
  expect(await differ(page, before, larger)).toBeGreaterThan(1000);

  await row(page, "Group 1").click();
  await press(page, "Take apart");
  await expect(row(page, "Ball")).toHaveAttribute("aria-selected", "true");
  await expect(rows(page)).toHaveCount(5);
  expect(await differ(page, larger, await plain(page))).toBe(0);
});

test("it stands twice, and something in it is different only in one", async ({ page }) => {
  await open(page);
  await group(page);
  const line = page.getByRole("listitem").filter({ hasText: "Group 1 (prop)" });
  await line.getByRole("button", { name: "Put in the scene" }).click();
  await expect(row(page, "Group 1")).toHaveCount(2);
  await press(page, "Hide it only here");
  await expect(page.getByRole("button", { name: "Show it here", exact: true })).toBeVisible();
  const only = async () => {
    const { placements } = JSON.parse(await call(page, "project.outline"));
    return placements.flatMap(({ only }: { only: object[] | null }) => only ?? []);
  };
  expect(await only()).toEqual([
    { inside: [expect.any(String)], field: "show.picture", value: false },
  ]);
  await press(page, "As everywhere");
  await expect(page.getByRole("button", { name: "Hide it only here" })).toBeVisible();
  expect(await only()).toEqual([]);
  // A number of its place is typed, and taken back. What moves has no such field.
  const which = page.getByRole("combobox", { name: "Different only here", exact: true });
  await which.selectOption({ label: "Ball" });
  const high = page.getByLabel("y only here", { exact: true });
  await high.fill("2");
  await high.press("Enter");
  await expect(page.getByRole("button", { name: "Its place as everywhere" })).toBeVisible();
  expect(await only()).toEqual([
    {
      inside: [expect.any(String)],
      field: "at.p",
      value: [expect.any(Number), 2, expect.any(Number)],
    },
  ]);
  await press(page, "Its place as everywhere");
  await expect(high).not.toHaveValue("2");
  expect(await only()).toEqual([]);
  await expect(canvas(page)).toBeVisible();
});
