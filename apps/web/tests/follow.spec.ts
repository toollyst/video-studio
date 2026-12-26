import { expect, type Page, test } from "@playwright/test";
import { allPanels } from "./film.ts";
import { call } from "./kept.ts";

test.use({ viewport: { width: 1601, height: 1600 } });

let errors: string[] = [];
test.beforeEach(({ page }) => {
  errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
});
test.afterEach(() => expect(errors).toEqual([]));

const CAMERA = "pl_01kdvdna0ce00800000000000c";
const BOX = "pl_01kdvdna0ae00800000000000a";
const BALL = "pl_01kdvdna0be00800000000000b";
const SECOND = 705_600_000;

const follow = (page: Page) => page.getByRole("group", { name: "Follow", exact: true });
const field = (page: Page, name: string) => follow(page).getByLabel(name, { exact: true });
const list = (page: Page, name: string) =>
  follow(page).getByRole("combobox", { name, exact: true });
async function enter(page: Page, name: string, text: string) {
  await field(page, name).fill(text);
  await field(page, name).press("Enter");
}
async function at(page: Page, placement: string, t: number): Promise<number[]> {
  return JSON.parse(await call(page, "where", { placement, t })).p;
}
const far = (a: number[], b: number[]) => Math.hypot(...a.map((x, i) => x - (b[i] ?? 0)));

/** The film with two shots, at a frame, and one of its things chosen. */
async function open(page: Page, name: string, at: string) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder", { exact: true })).toBeEnabled();
  await page
    .getByLabel("Open a project folder", { exact: true })
    .setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-do="play.toggle"]')).toHaveText("Play");
  await allPanels(page);
  const scene = page.getByRole("list", { name: "In this scene" });
  await scene.getByRole("button", { name, exact: true }).click();
  const frame = page.getByLabel("Frame", { exact: true });
  await frame.fill(at);
  await frame.press("Enter");
  return frame;
}

test("a camera follows a box, and something else from a moment on", async ({ page }, info) => {
  const frame = await open(page, "Camera A (camera)", "24");
  const stood = await at(page, CAMERA, SECOND);
  await expect(list(page, "Follows")).toHaveValue("");

  // It follows from where it is.
  await list(page, "Follows").selectOption({ label: "Box" });
  await expect(list(page, "Follow side")).toHaveValue("");
  expect(far(await at(page, CAMERA, SECOND), stood)).toBeLessThan(1e-5);
  const box = () => at(page, BOX, SECOND);
  await expect(follow(page)).toContainText(`${far(stood, await box()).toFixed(2)} m away`);
  // The list of points is about a path, and there is none.
  await expect(page.getByText("moves the whole path")).toHaveCount(0);

  // Behind it: as far away and as high as it was.
  const up = (stood[1] ?? 0) - ((await box())[1] ?? 0);
  await list(page, "Follow side").selectOption({ label: "Behind" });
  await expect(field(page, "Follow distance m")).toBeVisible();
  await enter(page, "Follow distance m", "6");
  await enter(page, "Follow softness s", "1");
  const wanted = Math.hypot(6, up);
  await list(page, "Follow when").selectOption({ label: "Exactly" });
  await expect(follow(page)).toContainText(`${wanted.toFixed(2)} m away, 0.00 m late`);
  expect(far(await at(page, CAMERA, SECOND), await box())).toBeCloseTo(wanted, 6);
  await list(page, "Follow when").selectOption({ label: "Ahead" });
  await expect(follow(page)).toContainText(/0\.[1-9]\d m ahead/);
  await list(page, "Follow when").selectOption({ label: "A little late" });
  await expect(follow(page)).toContainText(/0\.[1-9]\d m late/);
  await expect(follow(page)).toContainText(`${(wanted / 10).toFixed(2)} m by itself`);
  await enter(page, "Follow limit m", "0.1");
  await expect(follow(page)).toContainText("0.10 m late");
  await page.screenshot({ path: info.outputPath("follow.png") });

  // From here on the ball, and then nothing at all. It does not jump.
  const was = await at(page, CAMERA, SECOND);
  await list(page, "From here on").selectOption({ label: "Ball" });
  await follow(page).getByRole("button", { name: "Change", exact: true }).click();
  await expect(follow(page).locator("li")).toHaveText([/^1\.0 s · follows Ball · 0\.0 s blend/]);
  await expect(list(page, "Follows")).toHaveValue(BALL);
  expect(far(await at(page, CAMERA, SECOND), was)).toBeLessThan(1e-4);
  expect(far(await at(page, CAMERA, 3 * SECOND), was)).toBeLessThan(1e-4);
  await frame.fill("36");
  await frame.press("Enter");
  // What it follows by now is not in the list any more, and what is seen there is what is done.
  await expect(list(page, "From here on")).toHaveValue("world");
  await follow(page).getByRole("button", { name: "Change", exact: true }).click();
  await expect(follow(page).locator("li")).toHaveText([
    /^1\.0 s · follows Ball/,
    /^1\.5 s · follows nothing/,
  ]);
  await expect(list(page, "Follows")).toHaveValue("world");
  expect(far(await at(page, CAMERA, 3 * SECOND), was)).toBeLessThan(1e-4);

  // A slider is one step, and all of it can be taken back.
  await frame.fill("12");
  await frame.press("Enter");
  await expect(list(page, "Follows")).toHaveValue(BOX);
  const slider = field(page, "Follow softness slider");
  await slider.focus();
  await slider.press("Home");
  await expect(field(page, "Follow softness s")).toHaveValue("0");
  await expect(follow(page)).toContainText("0.00 m late");
  await page.keyboard.press("Control+z");
  await expect(field(page, "Follow softness s")).toHaveValue("1");
  await follow(page).getByRole("button", { name: "Delete", exact: true }).nth(1).click();
  await expect(follow(page).locator("li")).toHaveCount(1);
  for (let n = 0; n < 20; n++) await page.keyboard.press("Control+z");
  await expect(list(page, "Follows")).toHaveValue("");
  expect(await at(page, CAMERA, SECOND)).toEqual(stood);
});

test("what follows is turned and dragged where it is", async ({ page }) => {
  await open(page, "Camera A (camera)", "0");
  const told = "Not seen while it follows something: drag it in the picture";
  await expect(page.getByText(told)).toHaveCount(0);
  await list(page, "Follows").selectOption({ label: "Box" });
  await expect(page.getByText(told)).toHaveCount(1);
  const stood = await at(page, CAMERA, 0);
  const turn = page.getByLabel("turn y", { exact: true });
  await turn.fill("-40");
  await turn.press("Enter");
  const where = JSON.parse(await call(page, "where", { placement: CAMERA, t: 0 }));
  expect(where.p).toEqual(stood);
  expect(where.facing[0]).toBeCloseTo(Math.sin((40 * Math.PI) / 180), 6);
  // Nothing is late when a scene begins, however it begins.
  await list(page, "Follow side").selectOption({ label: "Behind" });
  await expect(follow(page)).toContainText(/ m away, 0\.00 m late/);
  for (let n = 0; n < 3; n++) await page.keyboard.press("Control+z");
  await expect(list(page, "Follows")).toHaveValue("");

  // The hand puts the ball elsewhere in the picture, and it goes along with the box from there.
  const scene = page.getByRole("list", { name: "In this scene" });
  await scene.getByRole("button", { name: "Ball", exact: true }).click();
  await list(page, "Follows").selectOption({ label: "Box" });
  await expect(list(page, "Follows")).toHaveValue(BOX);
  const [from, later] = [await at(page, BALL, 0), await at(page, BALL, SECOND)];
  // A lens of 35 mm at 0, 2.2, 14 that looks along -z.
  const canvas = await page.locator("[data-panel=view] canvas").boundingBox();
  const { x, y, width, height } = canvas ?? { x: 0, y: 0, width: 0, height: 0 };
  const by = (width * 35) / 36 / (14 - (from[2] ?? 0));
  const [px, py] = [
    x + width / 2 + (from[0] ?? 0) * by,
    y + height / 2 - ((from[1] ?? 0) - 2.2) * by,
  ];
  await page.mouse.move(px, py);
  await page.mouse.down();
  await page.mouse.move(px - 60, py - 10, { steps: 5 });
  await page.mouse.up();
  await expect(page.getByRole("button", { name: "Undo", exact: true })).toBeEnabled();
  await expect.poll(async () => far(await at(page, BALL, 0), from)).toBeGreaterThan(0.5);
  const moved = (await at(page, BALL, 0)).map((x, i) => x - (from[i] ?? 0));
  const same = (await at(page, BALL, SECOND)).map((x, i) => x - (later[i] ?? 0));
  expect(far(moved, same)).toBeLessThan(0.1);
  await expect(list(page, "Follows")).toHaveValue(BOX);
});

test("from here on while it holds still is once it goes on", async ({ page }) => {
  const frame = await open(page, "Camera A (camera)", "24");
  await list(page, "Follows").selectOption({ label: "Box" });
  await expect(list(page, "Follows")).toHaveValue(BOX);
  await page.getByRole("button", { name: "Hold here", exact: true }).click();
  await expect(follow(page)).toContainText("While its own time holds still");
  await frame.fill("26");
  await frame.press("Enter");
  const row = async () => {
    const all: number[][] = [];
    for (const n of [23, 24, 26, 28, 32]) all.push(await at(page, CAMERA, (n * SECOND) / 24));
    return all;
  };
  const was = await row();
  await follow(page).getByRole("button", { name: "Change", exact: true }).click();
  await expect(follow(page).locator("li")).toHaveText([/^1\.0 s · follows nothing/]);
  const is = await row();
  expect(is.slice(0, 4)).toEqual(was.slice(0, 4));
  expect(far(is[4] ?? [], is[3] ?? [])).toBeLessThan(1e-4);
  expect(far(is[4] ?? [], was[4] ?? [])).toBeGreaterThan(0.1);
});
