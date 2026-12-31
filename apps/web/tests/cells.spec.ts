import { execFileSync } from "node:child_process";
import { cpSync, readFileSync, writeFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import { howMany, listen } from "./help/film.ts";
import { call } from "./help/kept.ts";

// All of the values can be seen then.
test.use({ viewport: { width: 1600, height: 1400 } });
listen();

const [BOX, BALL] = ["pl_01kdvdna0ae00800000000000a", "pl_01kdvdna0be00800000000000b"];
const SECOND = 705_600_000;

const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const field = (page: Page, name: string) =>
  page.locator("[data-panel]").getByLabel(name, { exact: true }).first();
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const places = (page: Page) => page.locator("[data-placement]");
/** The line that a field stands in, with the mark behind it. */
const line = (page: Page, name: string) =>
  page
    .locator("p")
    .filter({ has: page.getByLabel(name, { exact: true }) })
    .first();

async function open(page: Page, project: string, thing: string) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles(project);
  await expect(page.locator('[data-now-shot^="sh_01kdvdna"]')).toBeVisible();
  await press(page, thing);
}
const openBall = (page: Page) => open(page, "tests/projects/two-shots", "Ball (prop)");

async function enter(page: Page, name: string, text: string) {
  await field(page, name).fill(text);
  await field(page, name).press("Enter");
}

/** Puts the mouse on the middle of a field and goes to the side, one pixel after another. */
async function pull(page: Page, name: string, by: number) {
  await field(page, name).scrollIntoViewIfNeeded();
  const box = await field(page, name).boundingBox();
  const [x, y] = [(box?.x ?? 0) + (box?.width ?? 0) / 2, (box?.y ?? 0) + (box?.height ?? 0) / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + by, y, { steps: by });
}

test("what is typed in a number is calculated, and what makes no sense is told", async ({
  page,
}, info) => {
  await openBall(page);
  const count = await howMany(history(page));
  for (const [text, x] of [
    ["3.2+50cm", "3.7"],
    ["+12", "15.7"],
    ["-5", "-5"],
    ["(1+2)*2", "6"],
  ] as const) {
    await enter(page, "x", text);
    await expect(field(page, "x")).toHaveValue(x);
  }
  await expect(history(page)).toHaveCount(count + 4);
  for (const wrong of ["3+", "5kg", "1/0"]) {
    await enter(page, "x", wrong);
    await expect(page.getByRole("alert")).toBeVisible();
    await expect(field(page, "x")).toHaveValue("6");
  }
  // The right one is no change, and then nothing is wrong any more.
  await enter(page, "x", "6");
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(history(page)).toHaveCount(count + 4);
  // Leaving it sends it as well, and Escape does not.
  await field(page, "y").fill("1+1");
  await page.getByRole("heading", { name: "Entities" }).click();
  await expect(history(page)).toHaveCount(count + 5);
  await expect(field(page, "y")).toHaveValue("2");
  await expect(page.getByRole("alert")).toHaveCount(0);
  await field(page, "z").fill("9");
  await field(page, "z").press("Escape");
  await expect(field(page, "z")).toHaveValue("-4");
  await expect(history(page)).toHaveCount(count + 5);

  // What is asked right after it already knows of it.
  const { at } = JSON.parse(await call(page, "history.list"));
  await hurry(page, "z", "9", 'button[data-do="all.do"]');
  const answer = page.getByLabel("Answer");
  await expect(answer).toContainText(`"at":${at + 1}`);
  // It is in what is downloaded, and never goes to the next project.
  const coming = page.waitForEvent("download");
  await hurry(page, "z", "12.5", '[data-do="project.download"]');
  const zip = info.outputPath("z.zip");
  await (await coming).saveAs(zip);
  const files = execFileSync("unzip", ["-p", zip, "scenes/*/placements.jsonl"]).toString();
  expect(files).toContain('"p":[6,2,12.5]');
  await hurry(page, "z", "3", '[data-do="project.new"]');
  await expect(page.getByRole("button", { name: "Ball (prop)" })).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("the next number takes the place of the last one after Enter", async ({ page }) => {
  await openBall(page);
  const x = field(page, "x");
  const type = async (text: string, is: string) => {
    await page.keyboard.type(text);
    await page.keyboard.press("Enter");
    await expect(x).toHaveValue(is);
  };
  await x.click();
  await type("2", "2");
  // Another press selects all of it again, as the first one did.
  await x.click();
  await type("-1", "-1");
  await x.click();
  await type("50cm", "0.5");
  // So does Enter alone, also when it brings nothing new.
  await type("3", "3");
  await type("3", "3");
  await type("+1", "4");
  // Both before the first one is there.
  await page.keyboard.type("7");
  await page.keyboard.press("Enter");
  await type("8", "8");
  // One more press puts the caret, so that a part can be typed anew.
  await x.click();
  await x.click();
  await page.keyboard.press("End");
  await type("5", "85");
  await page.keyboard.press("End");
  await type(".5", "85.5");
  // It is dragged again as well. What was there already is no step.
  await expect(history(page)).toHaveCount(1 + 9);
  await pull(page, "x", 24);
  await page.mouse.up();
  await expect(x).toHaveValue("85.7");
  await expect(history(page)).toHaveCount(1 + 10);

  const width = page.getByLabel("Width", { exact: true });
  await width.click();
  for (const text of ["720", "1080"]) {
    await page.keyboard.type(text);
    await page.keyboard.press("Enter");
    await expect(width).toHaveValue(text);
    await width.click();
  }
});

test("a number is dragged as one step, and a short press is a click", async ({ page }) => {
  await openBall(page);
  const count = await howMany(history(page));
  const x = field(page, "x");
  await pull(page, "x", 60);
  await expect(x).toHaveValue("3.56");
  await expect(history(page)).toHaveCount(count);
  await page.mouse.up();
  await expect(history(page)).toHaveCount(count + 1);
  await press(page, "Undo");
  await expect(x).toHaveValue("3");

  await pull(page, "x", 60);
  await expect(x).toHaveValue("3.56");
  await page.keyboard.press("Escape");
  await expect(x).toHaveValue("3");
  await page.mouse.up();
  await expect(x).toHaveValue("3");
  await expect(x).not.toBeFocused();

  await pull(page, "x", 4);
  await page.mouse.up();
  await expect(x).toBeFocused();
  await expect(x).toHaveValue("3");
  // One that was undone can still be done again, so nothing new was done.
  await expect(history(page)).toHaveCount(count + 1);
  await expect(page.locator('[data-do="history.redo"]').first()).toBeEnabled();
  await field(page, "y").focus();
  await pull(page, "x", 5);
  await page.mouse.up();
  await expect(x).toHaveValue("3.01");
  await expect(history(page)).toHaveCount(count + 1);
  await expect(page.locator('[data-do="history.redo"]').first()).toBeDisabled();
});

test("a value says whether it is fixed, changes with time or is calculated", async ({
  page,
}, info) => {
  await openBall(page);
  const mark = (name: string, says: string) =>
    expect(line(page, name).getByRole("img", { name: says, exact: true })).toBeVisible();
  await mark("size", "fixed");
  await mark("radius", "fixed");
  const about = { of: BALL, field: "at.s" };
  const ids = { take: "tk_01kdvdna99e008000000000001", layer: "ly_01kdvdna99e008000000000001" };
  for (const s of [1, 3])
    await call(page, "motion.setValueKey", { ...about, t: s * SECOND, v: [s, s, s], ...ids });
  await call(page, "motion.setKeyShape", { ...about, t: SECOND, shape: "line" });
  await enter(page, "Frame", "48");
  await expect(field(page, "size")).toHaveValue("2");
  await mark("size", "over time");
  await mark("radius", "fixed");
  await page.screenshot({ path: info.outputPath("over time.png") });

  await enter(page, "size", "4");
  await expect(field(page, "size")).toHaveValue("4");
  for (const [frame, is] of [
    ["24", "1"],
    ["72", "3"],
    ["48", "4"],
  ] as const) {
    await enter(page, "Frame", frame);
    await expect(field(page, "size")).toHaveValue(is);
  }

  await call(page, "value.set", { of: BOX, path: ["at", "s"], to: { f: "t" } });
  await press(page, "Box (prop)");
  await mark("size", "calculated");
  await expect(field(page, "size")).toBeDisabled();
  await expect(field(page, "x")).toBeEnabled();
});

/**
 * Types a number and at once does something else, faster than the engine can read it. With `from`
 * and `to` that is a field that gets this text just before and this one after it.
 */
const hurry = (page: Page, name: string, text: string, other: string, from = "", to = "") =>
  page.evaluate(
    ([name, text, other, from, to]) => {
      const { set } = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value") ?? {};
      const type = (field: Element | null, text: string) => {
        set?.call(field, text);
        field?.dispatchEvent(new Event("input", { bubbles: true }));
      };
      const field = document.querySelector<HTMLElement>(
        `[data-panel=values] [aria-label="${name}"]`,
      );
      const next = document.querySelector<HTMLElement>(other);
      if (from) type(next, from);
      field?.focus();
      type(field, text);
      next?.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
      if (to) type(next, to);
      else next?.click();
    },
    [name, text, other, from, to] as const,
  );
type Key = { t: number; v: number | number[] | { v: number[] } };
/** The keys that a value of something has: at which second, and the numbers there. */
async function keysOf(page: Page, of: string, field: string, into?: string) {
  const { all } = JSON.parse(await call(page, "value.overTime", { of, t: 0, into }));
  const { keys } = all.find((one: { field: string }) => one.field === field);
  const near = (x: number) => Number(x.toFixed(6));
  return keys.map(({ t, v }: Key) => [
    t / SECOND,
    ...(typeof v === "number" ? [v] : Array.isArray(v) ? v : v.v).map(near),
  ]);
}
const later = (n: number) => ({
  take: `tk_01kdvdna99e00800000000000${n}`,
  layer: `ly_01kdvdna99e00800000000000${n}`,
});

test("what was typed goes to the moment that it was typed at", async ({ page }) => {
  await openBall(page);
  const about = { of: BALL, ...later(1) };
  const color = "materials.main.base.base_color";
  for (const at of [1, 3]) {
    const key = (field: string, v: unknown) =>
      call(page, "motion.setValueKey", { ...about, field, t: at * SECOND, v });
    await key("at.s", [at, at, at]);
    await key("turn.y", at * 10);
    await key(color, { space: "linear", v: [at / 10, at / 10, at / 10] });
  }
  const sizes = [
    [1, 1, 1, 1],
    [2, 4, 4, 4],
    [3, 3, 3, 3],
  ];
  // The next moment can be typed right after Enter.
  await enter(page, "Frame", "48");
  await enter(page, "size", "4");
  await enter(page, "Frame", "24");
  await expect.poll(() => keysOf(page, BALL, "at.s")).toEqual(sizes);
  await press(page, "Undo");
  // A hand leaves the field by pressing the time, and never presses Enter.
  for (const name of ["size", "Size"]) {
    await enter(page, "Frame", "48");
    await expect(field(page, name)).toHaveValue("2");
    await field(page, name).fill("4");
    await page.getByLabel("Time", { exact: true }).click({ position: { x: 20, y: 8 } });
    await expect(field(page, "Frame")).not.toHaveValue("48");
    await expect.poll(() => keysOf(page, BALL, "at.s")).toEqual(sizes);
    await press(page, "Undo");
  }
  // Every field that has something to do with time, with the numbers beside it as they were.
  await page.getByText("Precisely", { exact: true }).click();
  const goes = async (name: string, text: string, what: string, keys: number[][]) => {
    await enter(page, "Frame", "24");
    await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
    // The numbers of 48 are not even there yet.
    await hurry(page, name, text, '[aria-label="Time"]', "48", "24");
    await expect(field(page, "Frame")).toHaveValue("24");
    await expect.poll(() => keysOf(page, BALL, what)).toEqual(keys);
  };
  await goes("size", "+2", "at.s", sizes);
  await goes("Precise turn y", "40", "turn.y", [
    [1, 10],
    [2, 40],
    [3, 30],
  ]);
  await goes("Color green", "0.9", color, [
    [1, 0.1, 0.1, 0.1],
    [2, 0.2, 0.9, 0.2],
    [3, 0.3, 0.3, 0.3],
  ]);

  // The handle is that of the key before, and after the next one it is another.
  const size = { of: BALL, field: "at.s", shape: "free" };
  for (const at of [1, 2, 3]) await call(page, "motion.setKeyShape", { ...size, t: at * SECOND });
  await enter(page, "Frame", "36");
  await expect(field(page, "Size out after")).toBeVisible();
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  await hurry(page, "Size out after", "0.25", '[aria-label="Time"]', "36", "60");
  await expect(field(page, "Frame")).toHaveValue("60");
  const outs = async () => {
    const { all } = JSON.parse(await call(page, "value.overTime", { of: BALL, t: 0 }));
    const { keys } = all.find((one: { field: string }) => one.field === "at.s");
    return keys.map(({ out }: { out: { t: number } | null }) => (out?.t ?? 0) / SECOND);
  };
  await expect.poll(async () => (await outs())[0]).toBe(0.25);
  expect((await outs())[1]).not.toBe(0.25);
});

test("what is typed stays when the value changes under it", async ({ page }) => {
  await openBall(page);
  const key = { of: BALL, ...later(1), field: "at.s" };
  for (const at of [1, 3])
    await call(page, "motion.setValueKey", { ...key, t: at * SECOND, v: [at, at, at] });
  const size = field(page, "size");
  await expect(size).toBeVisible();
  // The answer about another moment comes after the first letter and before Enter.
  const seen = await page.evaluate(async () => {
    const at = (name: string) => document.querySelector<HTMLInputElement>(`[aria-label="${name}"]`);
    const value = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value");
    const type = (name: string, text: string) => {
      const input = at(name);
      if (!input) throw new Error(`there is no ${name}`);
      value?.set?.call(input, text);
      input.dispatchEvent(new Event("input", { bubbles: true }));
      return () => {
        input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
        return input.value;
      };
    };
    type("Frame", "48")();
    const enter = type("size", "4");
    await new Promise((later) => setTimeout(later, 1500));
    return enter();
  });
  expect(seen).toBe("4");
  await expect
    .poll(() => keysOf(page, BALL, "at.s"))
    .toEqual([
      [1, 1, 1, 1],
      [2, 4, 4, 4],
      [3, 3, 3, 3],
    ]);
});

test("what was typed goes to the place, the layer and the part that it was typed for", async ({
  page,
}) => {
  await openBall(page);
  const [second, third] = ["pl_01kdvdna99e008000000000002", "pl_01kdvdna99e008000000000003"];
  const its = { scene: "sc_01kdvdna02e008000000000002", entity: "en_01kdvdna06e008000000000006" };
  const radius = { field: "body.params.radius", t: 0, v: 1 };
  await call(page, "motion.setValueKey", { of: BALL, ...radius, ...later(1) });
  for (const [n, id] of [second, third].entries()) {
    await call(page, "placement.drop", { id, ...its, p: [n, 1, 0] });
    await call(page, "motion.setValueKey", { of: id, ...radius, ...later(n + 2) });
  }
  const next = page.getByRole("button", { name: "Next", exact: true });
  await next.evaluate((button) => button.setAttribute("data-next", ""));
  await expect(line(page, "radius").getByRole("img", { name: "over time" })).toBeVisible();
  await hurry(page, "radius", "3", "[data-next]");
  await expect(page.getByText("Where it stands: 2 of 3")).toBeVisible();
  await expect.poll(() => keysOf(page, BALL, radius.field)).toEqual([[0, 3]]);
  expect(await keysOf(page, second, radius.field)).toEqual([[0, 1]]);
  await press(page, "Previous");

  const [one, two] = [later(4).layer, later(5).layer];
  for (const layer of [one, two]) {
    await call(page, "layer.add", { placement: BALL, layer, take: later(4).take, name: layer });
    const key = { of: BALL, field: "at.s", t: 0, v: [1, 1, 1], into: layer, ...later(6) };
    await call(page, "motion.setValueKey", key);
  }
  await page.locator(`[data-layer=${two}] button`).click();
  await expect(page.locator(`[data-into=${two}]`)).toBeVisible();
  await expect(field(page, "Size")).toBeVisible();
  await hurry(page, "Size", "5", `[data-layer=${one}] button`);
  await expect(page.locator(`[data-into=${one}]`)).toBeVisible();
  await expect.poll(() => keysOf(page, BALL, "at.s", two)).toEqual([[0, 5, 5, 5]]);
  expect(await keysOf(page, BALL, "at.s", one)).toEqual([[0, 1, 1, 1]]);

  const scene = page.getByRole("tree", { name: "In this scene" });
  await scene.getByRole("treeitem", { name: "Camera A (camera)" }).click();
  const placement = "pl_01kdvdna0ce00800000000000c";
  const parts = async () => {
    const said = JSON.parse(await call(page, "camera.explain", { placement, t: 0 }));
    const { spans } = said.levels.find(({ level }: { level: string }) => level === "arm");
    return spans.map((one: { range: number[] | null; values: { length: number } }) => [
      (one.range?.[0] ?? 0) / SECOND,
      one.values.length,
    ]);
  };
  for (const [at, length] of [
    [0, 1],
    [1, 2],
  ] as const) {
    const about = { placement, level: "arm", kind: "arm", t: at * SECOND, values: { length } };
    await call(page, "camera.addSpan", { ...about, ...later(7) });
  }
  const arm = "[data-level=arm] li";
  await page.locator(`${arm}:nth-child(2) button`).click();
  await expect(field(page, "Arm length m")).toHaveValue("2");
  await hurry(page, "Arm length m", "9", `${arm}:nth-child(1) button`);
  await expect(field(page, "Arm length m")).toHaveValue("1");
  await expect.poll(parts).toEqual([
    [0, 1],
    [1, 9],
  ]);

  // A button that reads the number beside it is about the moment at which it is pressed, too.
  await enter(page, "Frame", "48");
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  await page.evaluate(() => {
    const add = '[data-level=arm] button[data-do="camera.addSpan"]';
    document.querySelector<HTMLElement>(add)?.click();
    const time = document.querySelector('[aria-label="Time"]');
    const { set } = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value") ?? {};
    set?.call(time, "60");
    time?.dispatchEvent(new Event("input", { bubbles: true }));
  });
  await expect(field(page, "Frame")).toHaveValue("60");
  await expect.poll(async () => (await parts()).map(([at]: number[]) => at)).toEqual([0, 1, 2]);
});

test("one of 5,000 places where something stands is shown", async ({ page }, info) => {
  test.setTimeout(120_000);
  const folder = info.outputPath("many");
  cpSync("tests/projects/two-shots", folder, { recursive: true });
  const file = `${folder}/scenes/sc_01kdvdna02e008000000000002/placements.jsonl`;
  const rows = Array.from({ length: 4999 }, (_, n) => {
    const p = [(n % 100) - 50, 0.1, 50 + n / 100];
    const id = `pl_01kdvdna06e00800000001${`${n}`.padStart(4, "0")}`;
    const order = `c${`${n}`.padStart(4, "0")}5`;
    // Not seen, because it is not about drawing them.
    const its = { at: { p }, show: { picture: false } };
    return JSON.stringify({ id, entity: "en_01kdvdna06e008000000000006", order, ...its });
  });
  writeFileSync(file, `${readFileSync(file, "utf8").trimEnd()}\n${rows.join("\n")}\n`);
  await open(page, folder, "Floor (background)");

  /** The longest time in which the page did nothing else. */
  const longest = async (what: () => Promise<unknown>) => {
    await page.evaluate(() => {
      Object.assign(window, { long: 0 });
      const see = new PerformanceObserver((all) => {
        for (const { duration } of all.getEntries())
          Object.assign(window, { long: Math.max(Reflect.get(window, "long"), duration) });
      });
      see.observe({ type: "longtask" });
    });
    await what();
    await page.waitForTimeout(300);
    return page.evaluate(() => Reflect.get(window, "long") as number);
  };
  const choosing = await longest(async () => {
    await press(page, "Ball (prop)");
    await expect(page.getByText("Where it stands: 1 of 5,000")).toBeVisible();
  });
  await expect(places(page)).toHaveCount(1);
  await expect(field(page, "x")).toHaveValue("3");
  expect(await page.locator("[data-panel=values] option").count()).toBeLessThan(200);
  const going = await longest(async () => {
    await enter(page, "Frame", "12");
    await expect(page.getByText("own time 00:00:00:12")).toBeVisible();
    await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  });
  info.annotations.push({ type: "longest ms", description: `${choosing} choosing, ${going} time` });
  console.log(`5,000 places: ${choosing} ms to choose it, ${going} ms to go to another time`);

  await press(page, "Next");
  await expect(page.getByText("Where it stands: 2 of 5,000")).toBeVisible();
  await expect(field(page, "x")).toHaveValue("-50");
  await enter(page, "x", "+1");
  await expect(field(page, "x")).toHaveValue("-49");
  await press(page, "Previous");
  await expect(field(page, "x")).toHaveValue("3");
  await press(page, "Next");
  await press(page, "Next");
  await expect(field(page, "x")).toHaveValue("-49");
  await expect(page.getByText("Where it stands: 3 of 5,000")).toBeVisible();
  await expect(field(page, "z")).toHaveValue("50.01");
});

test("numbers are calculated in every place", async ({ page }, info) => {
  await open(page, "tests/projects/two-shots", "Box (prop)");
  const becomes = async (name: string, text = "1+1", is = "2") => {
    await enter(page, name, text);
    await expect(field(page, name), name).toHaveValue(is);
  };
  await becomes("height");
  await field(page, "Speed").scrollIntoViewIfNeeded();
  await page.screenshot({ path: info.outputPath("speed before.png") });
  await field(page, "Speed").fill("50km/h");
  await page.screenshot({ path: info.outputPath("speed typed.png") });
  await field(page, "Speed").press("Enter");
  await expect(field(page, "Speed")).toHaveValue("50.0");
  await page.screenshot({ path: info.outputPath("speed after.png") });
  const { legs } = JSON.parse(await call(page, "motion.legs", { placement: BOX }));
  // Times are whole flicks.
  expect(legs[0].speed).toBeCloseTo(13.888888889, 6);
  await becomes("Takes", "1s+1:00", "00:00:02:00");
  await becomes("Speed of time");
  const scene = page.getByRole("tree", { name: "In this scene" });
  await scene.getByRole("treeitem", { name: "Camera A (camera)" }).click();
  await becomes("Arm length m");
  await becomes("x");
  await page.locator('[data-room="color"]').click();
  await becomes("Brightness");
});
