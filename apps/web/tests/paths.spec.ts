import { cpSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { howMany, listen } from "./film.ts";

// The picture has room for exactly 960 × 540 then.
test.use({ viewport: { width: 1601, height: 1200 } });

const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const points = (page: Page) => page.getByRole("list", { name: "Points" }).getByRole("listitem");
const hand = (page: Page) => page.locator("[data-hand]");
const shape = (page: Page) => page.getByRole("combobox", { name: "Shape" });
const marks = (page: Page) => page.locator("[data-panel=view] [data-point]");
type Spot = [number, number];

/** Goes some way with the hand, and says what is written beside it then. Or it is called off. */
async function pull(page: Page, [x, y]: Spot, by: Spot, off = false) {
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + by[0], y + by[1], { steps: 4 });
  const says = await hand(page).textContent();
  // Held down it comes more than once.
  if (off) for (const _ of [1, 2]) await page.keyboard.down("Escape");
  await page.keyboard.up("Escape");
  await page.mouse.up();
  await expect(hand(page)).toHaveCount(0);
  return says;
}

/** The middle of something that is drawn over the picture. */
async function middle(page: Page, css: string): Promise<Spot> {
  const box = await page.locator(`[data-panel=view] ${css}`).first().boundingBox();
  if (!box) throw new Error(`${css} is not there`);
  return [box.x + box.width / 2, box.y + box.height / 2];
}

/** Where the line is, as a part of its length in the picture. */
const onLine = (page: Page, part: number) =>
  page.locator("[data-panel=view] [data-path]").evaluate((path, part) => {
    const line = path as SVGPathElement;
    const to = line.getScreenCTM();
    const { x, y } = line.getPointAtLength(line.getTotalLength() * part).matrixTransform(to ?? {});
    return [x, y] as [number, number];
  }, part);

/** The picture alone, without what is drawn over it. */
const picture = (page: Page) =>
  page.locator("[data-panel=view] canvas").screenshot({
    style: "[data-panel=view] svg { visibility: hidden }",
  });

/** How many of all pixels are not the same, from 0 to 1. */
const different = (page: Page, a: Buffer, b: Buffer) =>
  page.evaluate(
    async (pictures) => {
      const read = async (text: string) => {
        const from = await fetch(`data:image/png;base64,${text}`);
        const image = await createImageBitmap(await from.blob());
        const to = new OffscreenCanvas(image.width, image.height).getContext("2d");
        to?.drawImage(image, 0, 0);
        return new Uint32Array(to?.getImageData(0, 0, image.width, image.height).data.buffer ?? []);
      };
      const [one = [], two = []] = await Promise.all(pictures.map(read));
      return one.length === 0 ? 1 : one.filter((x, i) => x !== two[i]).length / one.length;
    },
    [a, b].map((picture) => picture.toString("base64")),
  );

const TWO_SHOTS = "tests/projects/two-shots";
listen();

/** Opens a project and chooses the box, which moves. */
async function openWithBox(page: Page, project: string) {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles(project);
  await expect(page.locator('[data-now-shot^="sh_01kdvdna"]')).toBeVisible();
  await press(page, "Box (prop)");
  await expect(marks(page)).toHaveCount(3);
}

test("points in a scene that is not seen are chosen in their list", async ({ page }, info) => {
  const project = info.outputPath("two-scenes");
  cpSync(TWO_SHOTS, project, { recursive: true });
  // The same scene once more, with ids of its own.
  const other = (text: string) => text.replace(/(sc|pl|pt|tk|ly)_01kdvdna/g, "$1_01kdvdnb");
  for (const file of readdirSync(`${TWO_SHOTS}/scenes`, { recursive: true, encoding: "utf8" })) {
    if (!file.includes(".json")) continue;
    const to = `${project}/scenes/${other(file)}`;
    mkdirSync(dirname(to), { recursive: true });
    writeFileSync(to, other(readFileSync(`${TWO_SHOTS}/scenes/${file}`, "utf8")));
  }
  await openWithBox(page, project);
  // The one that is on screen comes first.
  await expect(page.getByRole("list", { name: "Points" })).toHaveCount(1);
  let steps = await howMany(history(page));
  for (const seen of [1, 0]) {
    if (!seen) await press(page, "Next");
    const its = page.locator(`[data-placement^=pl_01kdvdn${seen ? "a" : "b"}]`);
    await its.getByRole("button", { name: "Choose point 2" }).click();
    const points = its.getByRole("list", { name: "Points" });
    await expect(points.getByRole("button", { pressed: true })).toHaveText("2");
    await its.getByRole("combobox", { name: "Shape" }).selectOption("free");
    steps += 2;
    await expect(history(page)).toHaveCount(steps - 1);
    // The picture shows only the one that is there.
    await expect(page.locator("[data-chosen=true]")).toHaveCount(seen);
    await expect(page.locator("[data-handle]")).toHaveCount(seen * 2);
    await page.keyboard.press("Delete");
    await expect(points.getByRole("listitem")).toHaveCount(2);
  }
});

test("a path gets its shape by hand and keeps its times", async ({ page }, info) => {
  await openWithBox(page, TWO_SHOTS);
  const first = await picture(page);
  const arrives = () =>
    field(page, "Arrives").evaluateAll((all) => all.map((one) => (one as HTMLInputElement).value));
  await howMany(field(page, "Arrives"));
  const times = await arrives();
  let steps = await howMany(history(page));
  const one = async (what: string) => {
    steps += 1;
    await expect(history(page), what).toHaveCount(steps);
  };
  await page.screenshot({ path: info.outputPath("before.png") });

  // A point with a time goes somewhere else, and nothing else about it changes.
  expect(await pull(page, await middle(page, "[data-point] rect >> nth=1"), [0, 60])).toBe(
    "Point 2 · keeps its time",
  );
  await one("a point");
  expect(await arrives()).toEqual(times);

  // The line bends where it is pulled. That point has no time, and is the chosen one.
  expect(await pull(page, await onLine(page, 0.75), [0, -50])).toBe("Bends here");
  await one("the line");
  await expect(points(page)).toHaveCount(4);
  await expect(points(page).nth(2)).toContainText("bends only");
  await expect(marks(page).locator("> circle")).toHaveCount(1);
  await expect(page.locator("[data-chosen=true]")).toHaveCount(1);

  // Pressing twice puts a point there, and the picture stays as it is.
  await page.keyboard.press("Escape");
  await expect(page.locator("[data-chosen=true]")).toHaveCount(0);
  const before = await picture(page);
  await page.mouse.dblclick(...(await onLine(page, 0.25)));
  await one("twice");
  await expect(points(page)).toHaveCount(5);
  await expect(points(page).nth(1).getByRole("button", { pressed: true })).toHaveCount(1);
  expect(await different(page, before, await picture(page))).toBeLessThan(0.001);

  await shape(page).selectOption("corner");
  await one("a corner");
  await page.screenshot({ path: info.outputPath("corner.png") });
  await shape(page).selectOption("free");
  await one("by hand");
  await expect(page.locator("[data-handle]")).toHaveCount(2);
  const line = page.locator("[data-panel=view] [data-path]");
  const was = await line.getAttribute("d");
  // Escape takes back what the hand did, and nothing else.
  for (const css of ["[data-handle=out] circle", "[data-chosen=true] > circle"]) {
    expect(await pull(page, await middle(page, css), [40, 20], true)).not.toBe("");
    await expect(line).toHaveAttribute("d", was ?? "");
    await expect(page.locator("[data-handle]")).toHaveCount(2);
    await expect(page.locator("[data-chosen=true]")).toHaveCount(1);
  }
  expect(await pull(page, await middle(page, "[data-handle=out] circle"), [30, -70])).toBe(
    "Handle of point 2",
  );
  await one("a handle");
  await expect(line).not.toHaveAttribute("d", was ?? "");
  await page.screenshot({ path: info.outputPath("bent.png") });

  await page.keyboard.press("Delete");
  await one("taken away");
  await expect(points(page)).toHaveCount(4);
  await expect(page.locator("[data-chosen=true]")).toHaveCount(0);

  for (let n = 0; n < 7; n++) await press(page, "Undo");
  await expect(page.locator('[data-do="history.undo"]').first()).toBeDisabled();
  expect(await arrives()).toEqual(times);
  await expect.poll(async () => first.equals(await picture(page))).toBe(true);
});
