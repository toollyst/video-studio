import { cpSync, readFileSync, writeFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import { hash, listen } from "./help/film.ts";
import { call } from "./help/kept.ts";
import { film } from "./help/still.ts";

// The picture has room for exactly 960 × 540 then.
test.use({ viewport: { width: 1601, height: 1200 } });
listen();

/** In the box, with the ball behind that and then the floor, as shares of the picture. */
const THREE = [0.66, 0.66] as const;
type Spot = readonly [number, number];

const rows = (page: Page) =>
  page.getByRole("tree", { name: "In this scene" }).locator("[aria-selected]");
const chosen = (page: Page) => rows(page).and(page.locator("[aria-selected=true]"));
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");

/** Frame 48: the box stands in the middle, in front of a part of the ball. */
async function open(page: Page, project = "tests/projects/two-shots") {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles(project);
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await page.getByLabel("Frame", { exact: true }).fill("48");
  await page.getByLabel("Frame", { exact: true }).press("Enter");
  await expect(page.locator("[data-now-shot]")).toContainText("Camera A");
  await page.getByLabel("Frame", { exact: true }).blur();
}

async function on(page: Page, [x, y]: Spot, by: Spot = [0, 0]) {
  const box = await page.locator("[data-panel=view] canvas").boundingBox();
  if (!box) throw new Error("there is no picture");
  await page.mouse.move(box.x + box.width * x + by[0], box.y + box.height * y + by[1]);
}
async function press(page: Page, at: Spot, by?: Spot, button: "left" | "right" = "left") {
  await on(page, at, by);
  await page.mouse.down({ button });
  await page.mouse.up({ button });
}
async function drag(page: Page, from: Spot, to: Spot, button: "left" | "right" = "left") {
  await on(page, from);
  await page.mouse.down({ button });
  await on(page, [(from[0] + to[0]) / 2, (from[1] + to[1]) / 2]);
  await on(page, to);
  await page.mouse.up({ button });
}

/** What is on screen without the lines of the page, once nothing changes there any more. */
const picture = async (page: Page) => hash(await film(page));

test("another press at the same place takes what is behind", async ({ page }) => {
  await open(page);
  const [floor, box, ball] = [/Floor/, /Box/, /Ball/];
  // A hand that trembles is still at the same place.
  for (const [name, by] of [
    [box, [0, 0]],
    [ball, [1, 1]],
    [floor, [-2, 1]],
    [box, [0, -2]],
    [ball, [0, 0]],
  ] as const) {
    await press(page, THREE, by);
    await expect(chosen(page)).toHaveText([name]);
    // Any sooner it would be the second of two, which takes nothing else.
    await page.waitForTimeout(450);
  }
  // Nothing in between, so that a slow machine is soon enough too.
  await on(page, THREE);
  for (const _ of [1, 2]) {
    await page.mouse.down();
    await page.mouse.up();
  }
  await expect(chosen(page)).toHaveText([floor]);
  // Nothing was done to the film by all that.
  await expect(history(page)).toHaveCount(1);

  // What was taken there can be dragged at once, although something is in front of it.
  await page.waitForTimeout(450);
  await press(page, THREE);
  await expect(chosen(page)).toHaveText([box]);
  await page.waitForTimeout(450);
  await press(page, THREE);
  await expect(chosen(page)).toHaveText([ball]);
  await on(page, THREE);
  await page.mouse.down();
  await on(page, [0.7, 0.66]);
  await expect(page.locator("[data-hand]")).toBeVisible();
  await page.mouse.up();
  await expect(history(page)).toHaveCount(2);
  await expect(chosen(page)).toHaveText([ball]);

  // Next to all of it there is nothing.
  await press(page, [0.1, 0.1]);
  await expect(chosen(page)).toHaveCount(0);
});

test("what came in front since is the first one again", async ({ page }) => {
  await open(page);
  const { entities, placements } = JSON.parse(await call(page, "project.outline"));
  const { id: entity } = entities.find(({ name }: { name: string }) => name === "Box");
  const box = placements.find((one: { entity: string }) => one.entity === entity).id;
  await press(page, THREE);
  await expect(chosen(page)).toHaveText([/Box/]);
  await call(page, "placement.delete", { placement: box });
  await expect(chosen(page)).toHaveCount(0);
  await page.waitForTimeout(450);
  await press(page, THREE);
  await expect(chosen(page)).toHaveText([/Ball/]);
  // The box is back in front of it, and behind the ball there is only the floor.
  await call(page, "history.undo");
  await expect(rows(page).filter({ hasText: "Box" })).toHaveCount(1);
  await page.waitForTimeout(450);
  await press(page, THREE);
  await expect(chosen(page)).toHaveText([/Box/]);
});

test("a box chooses what is in it, and the button on the right looks around", async ({
  page,
}, info) => {
  await open(page);
  await page.addStyleTag({ content: "[data-panel=view] svg { visibility: hidden }" });
  const bare = await picture(page);
  const [inside, over]: [Spot, Spot][] = [
    [
      [0.4, 0.7],
      [0.5, 0.75],
    ],
    [
      [0.75, 0.4],
      [0.6, 0.55],
    ],
  ];
  await drag(page, ...(inside as [Spot, Spot]));
  await expect(chosen(page)).toHaveText([/Box/]);
  // It has a line around it, and whatever is chosen in the list has one too.
  const lined = await picture(page);
  expect(lined).not.toBe(bare);
  await rows(page).filter({ hasText: "Ball" }).click();
  expect([bare, lined]).not.toContain(await picture(page));
  await page.screenshot({ path: info.outputPath("ball.png") });
  await rows(page).filter({ hasText: "Box" }).click();
  await expect.poll(() => picture(page)).toBe(lined);

  // On something that is chosen already the hand would move that.
  await press(page, [0.1, 0.1]);
  await expect(chosen(page)).toHaveCount(0);
  await page.keyboard.down("Alt");
  await drag(page, ...(inside as [Spot, Spot]));
  await page.keyboard.up("Alt");
  await expect(chosen(page)).toHaveText([/Box/, /Floor/]);
  // From any corner, and with Ctrl it comes to what is chosen already, or goes away from that.
  await drag(page, ...(over as [Spot, Spot]));
  await expect(chosen(page)).toHaveText([/Ball/]);
  await page.keyboard.down("Control");
  await drag(page, ...(inside as [Spot, Spot]));
  await expect(chosen(page)).toHaveText([/Box/, /Ball/]);
  await drag(page, ...(over as [Spot, Spot]));
  await expect(chosen(page)).toHaveText([/Box/]);
  await press(page, [0.7, 0.6]);
  await expect(chosen(page)).toHaveText([/Box/, /Ball/]);
  await page.keyboard.up("Control");

  // Looking around leaves all that is chosen.
  await drag(page, [0.5, 0.2], [0.55, 0.22], "right");
  await expect(page.getByText("Free view")).toBeVisible();
  await expect(chosen(page)).toHaveText([/Box/, /Ball/]);
  await page.getByRole("button", { name: "Back", exact: true }).click();
  await drag(page, [0.05, 0.05], [0.1, 0.1]);
  await expect(chosen(page)).toHaveCount(0);
  await expect.poll(() => picture(page)).toBe(bare);
  await expect(page.getByText("Free view")).toHaveCount(0);
  await expect(history(page)).toHaveCount(1);
});

test("what is pinned is in nobody's way, and a point can be pressed", async ({ page }, info) => {
  const project = info.outputPath("pinned");
  cpSync("tests/projects/two-shots", project, { recursive: true });
  const file = `${project}/scenes/sc_01kdvdna02e008000000000002/placements.jsonl`;
  const pinned = '"entity":"en_01kdvdna04e008000000000004",';
  const text = readFileSync(file, "utf8");
  writeFileSync(file, text.replace(pinned, `${pinned}"pinned":true,`));
  await open(page, project);

  await press(page, [0.1, 0.9]);
  await expect(page.locator("[data-below]")).toContainText("Floor");
  await press(page, THREE);
  await expect(chosen(page)).toHaveText([/Box/]);
  await drag(page, [0.02, 0.95], [0.98, 0.3]);
  await expect(chosen(page)).toHaveText([/Box/, /Ball/]);
  await press(page, [0.1, 0.9]);
  await expect(chosen(page)).toHaveCount(0);
  await press(page, [0.1, 0.9], [0, 0], "right");
  await expect(chosen(page)).toHaveText([/Floor/]);
  await expect(chosen(page)).toBeVisible();

  // All of it can be done by its name too.
  expect(await call(page, "view.chooseAt", { point: [0.7, 0.6] })).toBe("Done");
  await expect(chosen(page)).toHaveText([/Ball/]);
  expect(await call(page, "view.chooseAt", { point: [0.1, 0.9], pinned: true, more: true })).toBe(
    "Done",
  );
  await expect(chosen(page)).toHaveText([/Ball/, /Floor/]);
  expect(await call(page, "view.chooseIn", { box: [0.4, 0.7, 0.5, 0.75], covered: true })).toBe(
    "Done",
  );
  await expect(chosen(page)).toHaveText([/Box/]);

  const goal = "en_01kdvdna99e008000000000099";
  const made = await call(page, "entity.create", { id: goal, name: "Goal", kind: "point" });
  const [id, scene] = ["pl_01kdvdna99e008000000000099", "sc_01kdvdna02e008000000000002"];
  const dropped = await call(page, "placement.drop", { id, scene, entity: goal, p: [0, 2.2, -4] });
  expect([made, dropped]).toEqual(["Done: 1 changed", "Done: 1 changed"]);
  const mark = page.locator("[data-panel=view] [data-mark]");
  await expect(mark).toBeVisible();
  await press(page, [0.02, 0.05]);
  await expect(chosen(page)).toHaveCount(0);
  await press(page, [0.5, 0.5]);
  await expect(chosen(page)).toHaveText([/Goal/]);
  await expect(mark.locator("[data-chosen]")).toBeVisible();
  await expect(page.locator("[data-below]")).toContainText(/Goal · 18\.0 m/);
});

test("Esc lets go of what is chosen, after what it calls off first, and so does a button", async ({
  page,
}) => {
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles("tests/projects/two-shots");
  await expect(page.getByRole("status").first()).toHaveText("Two shots");
  const none = page.getByText("Nothing is chosen").first();
  const less = page.getByRole("button", { name: "Choose nothing (Esc)" });
  const box = page.locator('[aria-label="Entities"] [aria-pressed]').nth(1);
  await expect(none).toBeVisible();
  await expect(less).toBeDisabled();

  await box.click();
  await expect(none).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(none).toBeVisible();
  await box.click();
  await less.click();
  await expect(none).toBeVisible();

  // What was typed is taken back first, and so is what the next press was to do.
  await box.click();
  const name = page.getByRole("textbox", { name: "Name", exact: true }).first();
  await name.fill("Crate");
  await name.press("Escape");
  await expect(none).toHaveCount(0);
  await expect(name).not.toHaveValue("Crate");
  // The next one is about what is chosen, although the field still has the keys.
  await expect(name).toBeFocused();
  await name.press("Escape");
  await expect(none).toBeVisible();
  await box.click();
  const cut = page.getByRole("button", { name: "Cut tool" });
  await cut.click();
  await expect(cut).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("Escape");
  await expect(cut).toHaveAttribute("aria-pressed", "false");
  await expect(none).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(none).toBeVisible();
});

test("the list of all commands says why something cannot be done", async ({ page }) => {
  await open(page);
  for (const name of ["path.back", "path.finish"]) {
    expect(await call(page, name)).toMatch(/draw/i);
  }
  const id = "da_01kdvdna1w8a2yesy7gb0jnbqa";
  const data = { id, name: "x", mime: "text/plain", item: 1, word: 1, parts: [] };
  // It has no row of its own in what the page knows, and is a change like any other.
  expect(await call(page, "data.create", data)).toBe("Done: 1 changed");
  const steps = await history(page).count();
  const wrong = { "history.undo": 5, "history.redo": null, "scene.setNumber": [] };
  for (const [name, args] of Object.entries(wrong)) {
    expect(await call(page, name, args as never), name).toMatch(/are not a group/);
  }
  await expect(history(page)).toHaveCount(steps);
});
