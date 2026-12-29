import { cpSync, readFileSync, writeFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";

// The picture has room for exactly 960 × 540 then.
test.use({ viewport: { width: 1601, height: 1200 } });

let errors: string[] = [];
test.beforeEach(({ page }) => {
  errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
});
test.afterEach(() => expect(errors).toEqual([]));

const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const layers = (page: Page) => page.locator("[data-layer]");
const goesInto = (page: Page) => page.locator("[data-into]");
/** The box follows what the project says. */
async function turn(page: Page, name: string, on: boolean) {
  await field(page, name).click();
  await expect(field(page, name)).toBeChecked({ checked: on });
}
const undo = (page: Page) => page.keyboard.press("Control+z");

/** Where the box is at the time that is on screen. */
async function place(page: Page): Promise<number[]> {
  const text = await page.locator("[data-now]").first().textContent();
  const all = text?.match(/-?\d+\.\d\d/g) ?? [];
  return all.slice(0, 3).map(Number);
}
/** The numbers on the page have two digits. */
async function isAt(page: Page, p: number[]) {
  await expect(async () => {
    const is = await place(page);
    expect(is).toHaveLength(3);
    for (const [i, x] of is.entries()) expect(Math.abs(x - (p[i] ?? 9e9))).toBeLessThan(0.016);
  }).toPass({ timeout: 10_000 });
}

/** Puts the hand on the box and drags it to the side. */
async function drag(page: Page, [x = 0, y = 0, z = 0]: number[], by: number) {
  const seen = await page.locator("[data-panel=view] canvas").boundingBox();
  if (!seen) throw new Error("there is no picture");
  // The camera stands at (0, 2.2, 14) and looks straight ahead, with a lens of 35 mm.
  const much = 35 / 36 / (14 - z);
  const at = [seen.x + seen.width * (0.5 + x * much), seen.y + seen.height / 2] as const;
  const down = (2.2 - y) * much * seen.width;
  await page.mouse.move(at[0], at[1] + down);
  await page.mouse.down();
  await page.mouse.move(at[0] + by, at[1] + down, { steps: 4 });
  await expect(page.locator("[data-hand]")).toBeVisible();
  await page.mouse.up();
  await expect(page.locator("[data-hand]")).toHaveCount(0);
  // The last step is on screen when it is saved, and the numbers stay the same.
  let last = "";
  await expect(async () => {
    const is = JSON.stringify(await place(page));
    const same = is === last;
    last = is;
    expect(same).toBe(true);
    await expect(page.locator("[data-saved]")).toHaveText("Saved", { timeout: 100 });
  }).toPass({ intervals: [200], timeout: 10_000 });
}

const choose = (page: Page, name: string) => press(page, `${name} (prop)`);
async function enter(page: Page, name: string, text: string) {
  await field(page, name).fill(text);
  await field(page, name).press("Enter");
}
async function open(page: Page) {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-do="play.toggle"]')).toHaveText("Play");
}

test("a layer on a path is switched, weighed, moved, locked and let go", async ({ page }, info) => {
  await open(page);
  await choose(page, "Box");
  await enter(page, "Frame", "24");
  await expect(goesInto(page)).toHaveText("Changes go into: Layer 1");
  await expect.poll(async () => (await place(page))[0]).toBeGreaterThan(-9);
  const below = await place(page);

  // As long as nothing is in it, nothing is different.
  await press(page, "New layer");
  await expect(goesInto(page)).toHaveText("Changes go into: Layer 2");
  await isAt(page, below);
  await drag(page, below, 120);
  await expect.poll(async () => (await place(page))[0]).toBeGreaterThan((below[0] ?? 0) + 0.5);
  const above = await place(page);
  const part = (much: number) => below.map((x, i) => x + ((above[i] ?? 0) - x) * much);
  await page.screenshot({ path: info.outputPath("layers.png") });

  await turn(page, "Layer 2: On", false);
  await isAt(page, below);
  await expect(layers(page).first()).toContainText("it is off");
  await turn(page, "Layer 2: On", true);
  await isAt(page, above);
  await field(page, "Layer 2 %").fill("50");
  await field(page, "Layer 2 %").press("Enter");
  await isAt(page, part(0.5));
  // A hand on the slider is one step, and shows it at once.
  await field(page, "Layer 2 slider").focus();
  await page.keyboard.press("End");
  await isAt(page, above);
  await undo(page);
  await isAt(page, part(0.5));

  // Whatever covers all is on top now.
  await expect(layers(page).first()).toContainText("Layer 2");
  const [upper, lower] = [layers(page).first(), layers(page).last()];
  // A drag goes where the row was when it began, so all of it has to be seen before.
  await lower.scrollIntoViewIfNeeded();
  await upper.getByRole("button", { name: "Layer 2" }).dragTo(lower);
  await expect(layers(page).first()).toContainText("Layer 1");
  await isAt(page, below);
  await undo(page);
  await expect(layers(page).first()).toContainText("Layer 2");
  await isAt(page, part(0.5));

  await turn(page, "Layer 2: Locked", true);
  await expect(goesInto(page)).toHaveText("Changes go into: Layer 2 (locked)");
  await drag(page, part(0.5), 60);
  await expect(page.getByRole("alert").first()).toContainText('"Layer 2"');
  await expect(page.getByRole("alert").first()).toContainText("is locked");
  await isAt(page, part(0.5));
  await turn(page, "Layer 2: Locked", false);
  await expect(goesInto(page)).toHaveText("Changes go into: Layer 2");

  // Half a second before it is as it was, and from here on it does nothing.
  await field(page, "Frame").fill("12");
  await field(page, "Frame").press("Enter");
  await expect.poll(async () => (await place(page))[0]).toBeLessThan((below[0] ?? 0) - 0.5);
  const before = await place(page);
  await field(page, "Frame").fill("24");
  await field(page, "Frame").press("Enter");
  await isAt(page, part(0.5));
  await press(page, "No effect from here");
  await isAt(page, below);
  await expect(field(page, "Layer 2: Over time")).toBeChecked();
  await field(page, "Frame").fill("12");
  await field(page, "Frame").press("Enter");
  await isAt(page, before);
  await field(page, "Frame").fill("24");
  await field(page, "Frame").press("Enter");
  await isAt(page, below);
  await undo(page);
  await isAt(page, part(0.5));

  // What is seen alone is only so here, and the export says that.
  await turn(page, "Layer 1: Only this", true);
  await isAt(page, below);
  await page.locator('[data-do="export.open"]').click();
  await expect(page.getByRole("group", { name: "Export" })).toContainText(
    '"Only this" is on for Layer 1. The film has all layers.',
  );
  await page.screenshot({ path: info.outputPath("alone.png") });
  await undo(page);
  await expect(page.getByRole("group", { name: "Export" })).not.toContainText("Only this");
  await press(page, "Delete layer");
  await isAt(page, below);
  await expect(layers(page)).toHaveCount(1);
});

test("a hand goes into the layer that is named, also when nobody chose it", async ({ page }) => {
  await open(page);
  await choose(page, "Ball");
  await enter(page, "Frame", "24");
  const stands = [3, 1, -4];
  await isAt(page, stands);
  const x = async () => (await place(page))[0] ?? 0;

  // One that only says how large it is has no path, and does not get one from a hand on it.
  await turn(page, "Size over time", true);
  await expect(goesInto(page)).toHaveText(
    "Changes go into: Layer 1. A hand on it moves where it stands",
  );
  await drag(page, stands, 60);
  await expect(field(page, "x")).not.toHaveValue("3");
  await undo(page);
  await expect(field(page, "x")).toHaveValue("3");
  // Whoever chooses it means it.
  await press(page, "Layer 1");
  await expect(goesInto(page)).toHaveText("Changes go into: Layer 1");
  await drag(page, stands, 60);
  await expect.poll(x).toBeGreaterThan(3.2);
  await expect(field(page, "x")).toHaveValue("3");
  await undo(page);
  await undo(page);
  await expect(layers(page)).toHaveCount(0);
  await expect(goesInto(page)).toHaveText("Changes go into: where it stands");

  // Another one is chosen by then.
  await press(page, "New layer");
  await expect(layers(page)).toHaveCount(1);
  await choose(page, "Box");
  await expect(goesInto(page)).toHaveText("Changes go into: Layer 1");
  await press(page, "New layer");
  await expect(goesInto(page)).toHaveText("Changes go into: Layer 2");
  await choose(page, "Ball");
  await expect(goesInto(page)).toHaveText("Changes go into: Layer 1");
  await drag(page, stands, 60);
  await expect.poll(x).toBeGreaterThan(3.2);
  const above = await place(page);
  await expect(field(page, "x")).toHaveValue("3");
  await turn(page, "Layer 1: On", false);
  await expect(goesInto(page)).toHaveText("Changes go into: Layer 1 (off)");
  await isAt(page, stands);
  await turn(page, "Layer 1: On", true);
  await isAt(page, above);

  // Nor does anybody know it when the page is new.
  await expect(page.locator("[data-saved]")).toHaveText("Saved");
  await page.reload();
  await choose(page, "Ball");
  await enter(page, "Frame", "24");
  await isAt(page, above);
  await expect(goesInto(page)).toHaveText("Changes go into: Layer 1");
  await drag(page, above, 60);
  await expect.poll(x).toBeGreaterThan((above[0] ?? 0) + 0.2);
  const further = await place(page);
  await expect(field(page, "x")).toHaveValue("3");

  // Numbers are about where it stands, and the page says so.
  await expect(page.getByText("Numbers for x, y, z, turns and size")).toContainText("below all");
  await enter(page, "x", "2");
  await isAt(
    page,
    further.map((is, i) => (i === 0 ? is - 1 : is)),
  );
  await turn(page, "Layer 1: On", false);
  await isAt(page, [2, 1, -4]);
});

test("what has keys in one layer is not written below another one", async ({ page }) => {
  await open(page);
  await choose(page, "Box");
  const below = page.getByText("changes with time, see below");
  const names = ["Size", "Seen", "Color", "size"];
  // Numbers show what they are now, and what is typed is a key.
  for (const [n, name] of names.entries()) {
    await turn(page, `${name} over time`, true);
    await expect(below).toHaveCount([0, 1, 2, 2][n] ?? 0);
  }
  for (const name of ["size", "width"]) await expect(field(page, name)).toHaveCount(1);
  await expect(page.getByLabel(/^Visible/)).toBeDisabled();

  await press(page, "New layer");
  await expect(goesInto(page)).toHaveText("Changes go into: Layer 2");
  // The keys are those of the layer that was chosen, and what is below still says what it is.
  for (const name of names) await expect(field(page, `${name} over time`)).not.toBeChecked();
  await expect(below).toHaveCount(names.length);
  await expect(page.getByLabel(/^Visible/)).toBeDisabled();
  for (const name of ["size", "width"]) await expect(field(page, name)).toHaveCount(0);

  // Nothing is below a layer that is off.
  await turn(page, "Layer 1: On", false);
  await expect(below).toHaveCount(0);
  await enter(page, "size", "2");
  await expect(page.locator('[data-field="at.s"]')).toContainText("Size 2, 2, 2");
});

test("whoever takes the last key away goes on seeing what was seen", async ({ page }) => {
  await open(page);
  await choose(page, "Ball");
  const size = page.locator('[data-field="at.s"]');
  await turn(page, "Size over time", true);
  await enter(page, "Size", "2");
  await enter(page, "Layer 1 %", "50");
  await expect(size).toContainText("off: 1.5, 1.5, 1.5");
  await press(page, "Size: take this key away");
  await expect(size).toContainText("Size 1.5, 1.5, 1.5");
  await undo(page);
  await expect(size).toContainText("off: 1.5, 1.5, 1.5");

  await turn(page, "Layer 1: On", false);
  await expect(size).toContainText("off: 1, 1, 1");
  await press(page, "Size: take this key away");
  await expect(size).toContainText("Size 1, 1, 1");
});

/** How far it is turned around x a second in, as the engine says it. */
async function isTurned(page: Page, degrees: number) {
  const id = await page.locator("[data-now]").first().getAttribute("data-now");
  const args = JSON.stringify({ placements: [id], t: 705_600_000 });
  await expect(async () => {
    await page.getByLabel("Arguments").fill(args);
    await press(page, "Do");
    // It is empty until the answer is there.
    await expect(page.getByLabel("Answer")).not.toBeEmpty();
    const { all } = JSON.parse(await page.getByLabel("Answer").innerText());
    const [, y, z] = all[0].facing;
    const far = Math.atan2(-y, z) * (180 / Math.PI) - degrees;
    expect(Math.abs(far - Math.round(far / 360) * 360)).toBeLessThan(1e-6);
  }).toPass({ timeout: 10_000 });
}

test("a turn is added as one or by axis, and goes away with its layer", async ({ page }, info) => {
  await open(page);
  await page.locator('[data-do="all.show"]').click();
  await field(page, "Command").selectOption("where");
  await choose(page, "Box");
  // It looks where its path goes otherwise, and that would hide where it stands.
  await page
    .getByRole("combobox", { name: "Looks", exact: true })
    .selectOption({ label: "As placed" });
  await enter(page, "turn x", "10");
  await expect(field(page, "turn x")).toHaveValue("10");
  await press(page, "New layer");
  await expect(layers(page)).toHaveCount(2);
  const added = layers(page).first();
  await expect(added.getByRole("combobox").first()).toHaveValue("add");
  const adds = added.getByRole("combobox", { name: "Turns add" });
  await expect(adds).toHaveValue("layer");

  // It begins with nothing, however the box stands, and can go around more than once.
  await page.getByText("Precisely", { exact: true }).click();
  await press(page, "Turn x over time");
  await expect(field(page, "Precise turn x")).toHaveValue("0");
  await enter(page, "Frame", "24");
  await enter(page, "Precise turn x", "420");
  await expect(field(page, "Precise turn x")).toHaveValue("420");
  await isTurned(page, 70);
  await enter(page, "Layer 2 %", "50");
  await isTurned(page, 220);
  await page.screenshot({ path: info.outputPath("adds.png") });
  await adds.selectOption("by axis");
  await expect(adds).toHaveValue("axes");
  await isTurned(page, 220);
  await turn(page, "Layer 2: On", false);
  await isTurned(page, 10);
  await undo(page);
  await expect(field(page, "Layer 2: On")).toBeChecked();
  await isTurned(page, 220);
});

test("two layers become one, and nothing looks different", async ({ page }, info) => {
  await open(page);
  await choose(page, "Box");
  await enter(page, "Frame", "24");
  await expect(goesInto(page)).toHaveText("Changes go into: Layer 1");
  const merge = page.locator('[data-do="layer.mergeDown"]');
  await expect(merge).toBeDisabled();
  await expect(merge).toHaveAttribute("title", /There is no layer below it/);
  await expect.poll(async () => (await place(page))[0]).toBeGreaterThan(-9);
  const below = await place(page);
  await press(page, "New layer");
  await expect(goesInto(page)).toHaveText("Changes go into: Layer 2");
  await drag(page, below, 120);
  await expect.poll(async () => (await place(page))[0]).toBeGreaterThan((below[0] ?? 0) + 0.5);

  const frames = ["0", "12", "24", "47"];
  const all: number[][] = [];
  for (const frame of frames) {
    const last = await place(page);
    await enter(page, "Frame", frame);
    await expect.poll(() => place(page)).not.toEqual(last);
    all.push(await place(page));
  }
  const isSame = async () => {
    for (const [n, frame] of frames.entries()) {
      await enter(page, "Frame", frame);
      await isAt(page, all[n] ?? []);
    }
  };
  const mode = layers(page).first().getByRole("combobox").first();
  await mode.selectOption("over");
  await expect(mode).toHaveValue("over");
  await isSame();
  await undo(page);
  await expect(mode).toHaveValue("add");

  await merge.click();
  await expect(layers(page)).toHaveCount(1);
  await expect(goesInto(page)).toHaveText("Changes go into: Layer 1");
  const group = page.getByRole("group", { name: "Layers" });
  await expect(group.getByRole("status")).toContainText(/\d+ keys/);
  await page.screenshot({ path: info.outputPath("merged.png") });
  await isSame();
  await expect(merge).toBeDisabled();
  await undo(page);
  await expect(layers(page)).toHaveCount(2);
  await isSame();

  // Why it cannot be is said, and nothing is different.
  await turn(page, "Layer 1: Locked", true);
  await press(page, "Layer 2");
  await merge.click();
  await expect(page.getByRole("alert").first()).toContainText("is locked");
  await expect(layers(page)).toHaveCount(2);
});

test("what is different in one shot alone is seen and told there", async ({ page }, info) => {
  const folder = info.outputPath("one-shot");
  cpSync("tests/projects/two-shots", folder, { recursive: true });
  const file = `${folder}/films/fi_01kdvdna01e008000000000001/shots.jsonl`;
  const lines = readFileSync(file, "utf8").trimEnd().split("\n");
  const one = (n: number, placement: string, more: object) => ({
    id: `ch_0000000000000000000000000${n}`,
    ...{ on: { placement }, how: "layer" },
    value: { id: `ly_0000000000000000000000000${n}`, mode: "add", ...more },
  });
  const up = { position: { axes: { y: { keys: [{ t: 0, v: 1.5 }] } } } };
  const changes = [
    one(1, "pl_01kdvdna0be00800000000000b", up),
    one(2, "pl_01kdvdna0ae00800000000000a", { ...up, rig: {}, from: "hand" }),
  ];
  lines[2] = JSON.stringify({ ...JSON.parse(lines[2] ?? ""), changes });
  writeFileSync(file, `${lines.join("\n")}\n`);

  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles(folder);
  await choose(page, "Ball");
  await isAt(page, [3, 1, -4]);
  // The second one begins there.
  for (const [frame, y] of [
    ["59", 1],
    ["60", 2.5],
    ["80", 2.5],
    ["0", 1],
  ] as const) {
    await field(page, "Frame").fill(frame);
    await field(page, "Frame").press("Enter");
    await isAt(page, [3, y, -4]);
    const why = page.getByText(/what is different in this shot is left out: it comes from "hand"/);
    await expect(why.first()).toBeVisible({ visible: y > 1 });
  }
});
