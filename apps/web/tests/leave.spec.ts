import { expect, type Locator, type Page, test } from "@playwright/test";
import { howMany } from "./film.ts";

const errors: string[] = [];
// All of the values can be seen then.
test.use({ viewport: { width: 1600, height: 1200 } });
test.beforeEach(async ({ page }) => {
  errors.length = 0;
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles("tests/projects/two-shots");
  await expect(page.locator("[data-shot]")).toHaveCount(2);
});
test.afterEach(() => expect(errors).toEqual([]));

const field = (page: Page, name: string) =>
  page.locator("[data-panel]").getByLabel(name, { exact: true }).first();
const entity = (page: Page, name: string) => page.getByRole("button", { name: `${name} (prop)` });
const shot = (page: Page, at: number) => page.locator("[data-shot]").nth(at);
const elsewhere = (page: Page) => page.getByRole("heading", { name: "Entities" }).click();
const sent = (field: Locator) => expect(field).not.toHaveAttribute("data-unsent");

/** What the engine says, and not what stands in the fields. */
async function ask(page: Page, name: string, args = {}) {
  const list = page.getByLabel("Command", { exact: true });
  if ((await list.count()) === 0) await page.locator('[data-do="all.show"]').click();
  await list.selectOption(name);
  await page.getByLabel("Arguments").fill(JSON.stringify(args));
  await page.getByRole("button", { name: "Do", exact: true }).click();
  await expect(page.getByLabel("Answer")).toHaveText(/^\{/);
  return JSON.parse(await page.getByLabel("Answer").innerText());
}
/** Types in fields of what is chosen, faster than any hand, and then may pull at something. */
const typeAtOnce = (page: Page, texts: Record<string, string>, then?: string) =>
  page.evaluate(
    ([texts, then]) => {
      const { set } = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value") ?? {};
      for (const [name, text] of Object.entries(texts)) {
        const field = document.querySelector<HTMLElement>(
          `[data-panel=values] [aria-label="${name}"]`,
        );
        field?.focus();
        set?.call(field, text);
        field?.dispatchEvent(new Event("input", { bubbles: true }));
      }
      const all = [...document.querySelectorAll<HTMLElement>('button, [data-do="drag.begin"]')];
      const what = then && all.find(({ textContent: says }) => says.startsWith(then));
      if (!what) return;
      for (const [type, clientX] of [
        ["down", 0],
        ["move", 54],
        ["up", 54],
      ] as const) {
        const how = { bubbles: true, pointerId: 1, clientX };
        what.dispatchEvent(new PointerEvent(`pointer${type}`, how));
      }
      what.click();
    },
    [texts, then] as const,
  );
const steps = async (page: Page) => (await ask(page, "history.list")).at;
/** The names of the shots and of the thing, where that is, and how big the film is. */
async function facts(page: Page) {
  const { shots, entities, placements, films } = await ask(page, "project.outline");
  const box = entities.find(({ label }: { label: string }) => label === "box") ?? entities[1];
  const { p } = placements.find((one: { entity: string }) => one.entity === box.id);
  return {
    shots: shots.map((one: { name: string }) => one.name),
    box: box.name,
    p,
    film: films[0],
  };
}

async function ball(page: Page) {
  const { entities, placements } = await ask(page, "project.outline");
  const { id } = entities.find(({ name }: { name: string }) => name === "Ball");
  return { id, p: placements.find((one: { entity: string }) => one.entity === id).p };
}

test("what was typed is taken once when a field is left, and Escape drops it", async ({ page }) => {
  const before = await facts(page);
  let count = await steps(page);
  const leaves = [(field: Locator) => field.press("Tab"), () => elsewhere(page)];
  for (const [round, leave] of leaves.entries()) {
    const type = async (name: string, text: string) => {
      await field(page, name).fill(text);
      await leave(field(page, name));
      await sent(field(page, name));
    };
    await shot(page, 0).click();
    await type("Name", `Opening ${round}`);
    await entity(page, round === 0 ? "Box" : "Crate 0").click();
    await type("Name", `Crate ${round}`);
    await type("x", `${round + 5}`);
    await type("Width", `${1280 + round * 2}`);
    await type("Height", `${700 + round * 2}`);
    const now = await facts(page);
    expect(now).toMatchObject({ box: `Crate ${round}`, p: [round + 5, before.p[1], before.p[2]] });
    expect(now.shots).toEqual([`Opening ${round}`, before.shots[1]]);
    expect(now.film.size).toEqual([1280 + round * 2, 700 + round * 2]);
    count += 5;
    expect(await steps(page)).toBe(count);
  }

  // Nothing is typed, Enter comes before, and Escape does.
  await field(page, "x").click();
  await field(page, "x").press("Tab");
  expect(await steps(page)).toBe(count);
  await field(page, "x").fill("7");
  await field(page, "x").press("Enter");
  await field(page, "x").press("Tab");
  expect(await steps(page)).toBe(count + 1);
  await field(page, "x").fill("8");
  await field(page, "x").press("Escape");
  await expect(field(page, "x")).toHaveValue("7");
  await field(page, "x").press("Tab");

  // One right after the other, and at once something else: the engine answers later.
  await typeAtOnce(page, { x: "3", y: "4" }, "Ball (");
  await expect(field(page, "Name")).toHaveValue("Ball");
  await expect.poll(() => steps(page)).toBe(count + 3);
  expect((await facts(page)).p).toEqual([3, 4, before.p[2]]);

  await field(page, "Width").fill("abc");
  await field(page, "Width").press("Tab");
  await expect(field(page, "Width")).toHaveValue("1282");
  await expect(page.getByRole("alert").first()).toBeVisible();
  await shot(page, 0).click();
  await field(page, "Note").fill("Later");
  await field(page, "Note").press("Escape");
  await expect(field(page, "Note")).toHaveValue("");
  await elsewhere(page);
  expect(await steps(page)).toBe(count + 3);
});

test("letters can be marked past the edge of a field while something is typed", async ({
  page,
}) => {
  await entity(page, "Box").click();
  // Its scene opens, which moves everything a line down.
  await expect(page.getByRole("region", { name: "Cut to" })).toBeVisible();
  // To ask the engine would leave the field.
  const steps = page.getByRole("list", { name: "History" }).getByRole("listitem");
  let count = await howMany(steps);
  await page.evaluate(() => {
    const click = ({ target }: Event) => Object.assign(window, { on: (target as Element).tagName });
    window.addEventListener("click", click, true);
  });
  for (const [name, half, whole] of [
    ["x", "12x", "12"],
    ["y", "35", "3.5"],
    ["Name", "half typed words", "half"],
  ] as const) {
    const at = field(page, name);
    const box = await at.boundingBox();
    if (!box) throw new Error(name);
    const y = box.y + box.height / 2;
    for (const [from, to] of [
      [box.x + 20, box.x - 20],
      [box.x + 6, box.x + box.width + 20],
    ] as const) {
      // This also marks nothing any more: what is marked already would be dragged away.
      await at.fill(to > from ? "1" : half);
      await page.mouse.move(from, y);
      await page.mouse.down();
      // A press can also end what an input method was still writing.
      if (to > from) await at.fill(half);
      await page.mouse.move(to, y, { steps: 5 });
      await page.mouse.up();
      // It ends with a click on something else.
      expect(await page.evaluate(() => Reflect.get(window, "on"))).not.toBe("INPUT");
      await expect(at).toHaveValue(half);
      await expect(at).toHaveAttribute("data-unsent");
      await expect(page.getByRole("alert")).toHaveCount(0);
      await expect(steps).toHaveCount(count);
    }
    await at.fill(whole);
    await at.press("Enter");
    await sent(at);
    await expect(at).toHaveValue(whole);
    await expect(steps).toHaveCount(++count);
  }
});

test("what was typed for one thing never goes to the next one", async ({ page }) => {
  const [, second] = (await facts(page)).shots;
  await shot(page, 0).click();
  await field(page, "Name").fill("First");
  await shot(page, 1).click();
  await expect(field(page, "Name")).toHaveValue(second);
  expect((await facts(page)).shots).toEqual(["First", second]);
});

test("a turn is made of the angles that are there, and not of what was typed once", async ({
  page,
}) => {
  await entity(page, "Box").click();
  const angles = (...is: string[]) =>
    Promise.all(is.map((is, at) => expect(field(page, `turn ${"xyz"[at]}`)).toHaveValue(is)));
  const enter = async (name: string, text: string) => {
    await field(page, name).fill(text);
    await field(page, name).press("Enter");
  };
  const undo = page.getByRole("button", { name: "Undo", exact: true });
  await angles("0", "0", "0");
  await enter("turn x", "180");
  await angles("180", "0", "0");
  await enter("turn y", "30");
  await angles("180", "30", "0");
  await undo.click();
  await angles("180", "0", "0");
  await undo.click();
  await angles("0", "0", "0");
  await enter("turn y", "45");
  await angles("0", "45", "0");
  await undo.click();
  await angles("0", "0", "0");
  // The second one goes on from the first one.
  await typeAtOnce(page, { "turn x": "180", "turn y": "45" });
  await expect(field(page, "turn x")).toHaveValue("180");
  await expect(field(page, "turn y")).toHaveValue("45");
  await field(page, "turn y").press("Tab");
  await sent(field(page, "turn y"));
  await angles("180", "45", "0");
});

test("a name that is dragged leaves what was typed beside it", async ({ page }) => {
  await entity(page, "Ball").click();
  const count = await steps(page);
  const seen = async (step: number, p: number[]) => {
    await expect.poll(() => steps(page)).toBe(count + step);
    expect((await ball(page)).p).toEqual(p);
  };
  const drag = async (name: string) => {
    const handle = page
      .locator('[data-placement] [data-do="drag.begin"]')
      .getByText(name, { exact: true });
    await handle.scrollIntoViewIfNeeded();
    const box = await handle.boundingBox();
    if (!box) throw new Error("there is no name");
    await page.mouse.move(box.x + 2, box.y + 5);
    await page.mouse.down();
    await page.mouse.move(box.x + 56, box.y + 5, { steps: 3 });
    await page.mouse.up();
  };
  await field(page, "x").fill("5");
  await drag("y");
  await seen(2, [5, 1.5, -4]);
  await field(page, "y").fill("4");
  await drag("y");
  await seen(4, [5, 4.5, -4]);
  // A second one can still wait for the first.
  await typeAtOnce(page, { x: "6", y: "7" }, "z");
  await seen(7, [6, 7, -3.5]);
  // Or it was typed in another place.
  await page.getByText("Inside the project").click();
  const inside = page.getByRole("list", { name: "Inside the project" });
  await inside.getByRole("button", { name: "Ball", exact: true }).click();
  const all = page.getByRole("group", { name: "All fields" });
  await all.getByLabel("at", { exact: true }).fill('{"p":[1,2,3]}');
  await drag("z");
  await seen(9, [1, 2, 3.5]);
});

test("what is typed about a surface stays when more comes at once", async ({ page }) => {
  await entity(page, "Ball").click();
  await page.getByRole("combobox", { name: "color space" }).selectOption("p3");
  await expect(field(page, "color red")).toBeVisible();
  const color = { "color red": "0.5", "color green": "0.25", "color blue": "0.125" };
  await typeAtOnce(page, { ...color, Roughness: "0.2" }, "Roughness");
  await expect(field(page, "Roughness")).toHaveValue("0.7");
  const { all } = await ask(page, "material.values", { entity: (await ball(page)).id });
  const value = (is: string) => all.find(({ name }: { name: string }) => name === is).value;
  expect(value("base_color")).toEqual({ space: "p3", v: [0.5, 0.25, 0.125] });
  expect(value("specular_roughness")).toBe(0.7);

  // The numbers of a picture belong together as well.
  const choosing = page.waitForEvent("filechooser");
  await page.getByLabel("Picture for base_color").first().click();
  await (await choosing).setFiles("tests/pictures/bricks-color.png");
  await page.getByText("Placing").click();
  const size = { "color picture width": "0.5", "color picture height": "0.25" };
  await typeAtOnce(page, { ...size, "color turn": "30" });
  await field(page, "color turn").press("Tab");
  await sent(field(page, "color turn"));
  const now = await ask(page, "material.values", { entity: (await ball(page)).id });
  const { map } = now.all.find(({ name }: { name: string }) => name === "base_color");
  expect(map.is).toMatchObject({ size: [0.5, 0.25], turn: 30 });
});

test("what a hand does right after comes after it", async ({ page }) => {
  const press = (name: string) => page.getByRole("button", { name, exact: true }).click();
  await press("New: 3D");
  // Until it is open the other one is still there, with a box of its own.
  await expect(page.locator("[data-shot]")).toHaveCount(1);
  await press("+ Make");
  await press("Box");
  await field(page, "Name of the new one").press("Enter");
  const made = page.getByRole("listitem").filter({ hasText: "Box 1" });
  await made.getByText("Put in the scene").click();
  await expect(field(page, "x")).toHaveValue("0");
  const place = async () => (await ask(page, "project.outline")).placements.at(-1).p;
  const count = await steps(page);
  await field(page, "x").fill("0.2");
  const box = await page.locator("[data-panel=view] canvas").boundingBox();
  if (!box) throw new Error("there is no picture");
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.75);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.6, box.y + box.height * 0.75, { steps: 4 });
  await page.mouse.up();
  await expect.poll(() => steps(page)).toBe(count + 2);
  expect((await place())[0]).toBeGreaterThan(0.3);
  await press("Undo");
  expect((await place())[0]).toBe(0.2);
});

test("a page that is left asks when something typed is not sent", async ({ page }) => {
  let asked = 0;
  page.on("dialog", (dialog) => {
    asked++;
    return dialog.dismiss();
  });
  await shot(page, 0).click();
  await expect(page.locator("[data-saved]")).toHaveText("Saved");
  for (const name of ["Note", "Name"]) {
    const before = asked;
    await field(page, name).fill("Not sent");
    await page.evaluate(() => location.reload());
    await expect.poll(() => asked).toBe(before + 1);
    await field(page, name).press("Escape");
  }
  // Nor when nothing would be lost but what begins something new.
  await page.locator('[data-do="all.show"]').click();
  await page.getByLabel("Arguments").fill("{ }");
  await page.getByRole("button", { name: "+ Make" }).click();
  await page.getByRole("button", { name: "Box", exact: true }).first().click();
  await field(page, "Name of the new one").fill("Mine");
  await expect(page.locator("[data-saved]")).toHaveText("Saved");
  await page.reload();
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  expect(asked).toBe(2);
});

/** From when something was sent until it is known to be saved the page asks before it is left. */
test("nobody leaves without a question while something is on its way", async ({ page }) => {
  const asks = () =>
    page.evaluate(() => {
      const leaving = new Event("beforeunload", { cancelable: true });
      window.dispatchEvent(leaving);
      return leaving.defaultPrevented;
    });
  await entity(page, "Box").click();
  await expect(field(page, "x")).toBeVisible();
  await expect(page.locator("[data-saved]")).toContainText("Saved");
  await expect.poll(asks).toBe(false);
  for (const x of ["1.5", "2.5", "3.5"]) {
    // What is typed goes away with the field, and the engine takes its time to answer.
    const were = await page.evaluate(async (x) => {
      const all: boolean[] = [];
      const ask = () => {
        const leaving = new Event("beforeunload", { cancelable: true });
        window.dispatchEvent(leaving);
        all.push(leaving.defaultPrevented);
      };
      const { set } = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value") ?? {};
      const field = document.querySelector<HTMLElement>('[data-panel=values] [aria-label="x"]');
      field?.focus();
      set?.call(field, x);
      field?.dispatchEvent(new Event("input", { bubbles: true }));
      ask();
      // Something else is chosen, and its field is gone.
      const buttons = [...document.querySelectorAll<HTMLElement>("button")];
      buttons.find(({ textContent }) => textContent?.startsWith("Ball"))?.click();
      const saved = () => document.querySelector("[data-saved]")?.textContent ?? "";
      const until = performance.now() + 20_000;
      let was = false;
      while (performance.now() < until) {
        ask();
        if (!/Saved/.test(saved())) was = true;
        else if (was) break;
        await new Promise((next) => setTimeout(next));
      }
      return { all: all.slice(0, -1), was };
    }, x);
    expect(were.was).toBe(true);
    expect(were.all.every(Boolean), JSON.stringify(were.all)).toBe(true);
    await expect.poll(asks).toBe(false);
    await entity(page, "Box").click();
    await expect(field(page, "x")).toHaveValue(x);
  }
});

/** A fault in one part is said there. All the others go on, and also what takes something back. */
test("a part that fails fails alone", async ({ page }) => {
  await entity(page, "Box").click();
  await expect(page.locator("[data-layer]").first()).toBeVisible();
  await page.evaluate(() => {
    const { toReversed } = Array.prototype;
    const isLayer = (one: unknown) => typeof one === "object" && one !== null && "addBy" in one;
    const broken = (all: unknown[]) => all.some(isLayer) && !("mended" in window);
    Array.prototype.toReversed = function (this: unknown[]) {
      if (broken(this)) throw new Error("broken on purpose");
      return toReversed.call(this);
    };
  });
  const x = field(page, "x");
  const was = await x.inputValue();
  await x.fill("1.5");
  await x.press("Enter");
  const alone = page.getByText("The values cannot be shown: broken on purpose.");
  await expect(alone).toBeVisible();
  await expect(x).toHaveCount(0);
  // The rest is there: the picture, the scene, the shots, and what was done can be taken back.
  for (const is of ["view", "scene", "timeline", "top"]) {
    await expect(page.locator(`[data-panel=${is}]`)).toBeVisible();
  }
  const undo = page.locator('[data-do="history.undo"]').first();
  await expect(undo).toBeEnabled();
  await page.evaluate(() => Object.assign(window, { mended: true }));
  await undo.click();
  await expect(alone).toHaveCount(0);
  await expect(x).toHaveValue(was);
});
