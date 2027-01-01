import { expect, type Page, type TestInfo, test } from "@playwright/test";
import { colors, listen } from "./help/film.ts";
import { call } from "./help/kept.ts";
import { plainly } from "./help/looks.ts";
import { film } from "./help/still.ts";

test.beforeEach(({ context }) => plainly(context));
test.use({ viewport: { width: 1601, height: 1200 } });
listen();

const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });

/** How bright the big picture is as a whole, from 0 to 255. */
async function mean(page: Page, info: TestInfo, name: string): Promise<number> {
  const path = info.outputPath(`${name}.png`);
  await film(page);
  await page.locator("[data-panel=view] canvas").screenshot({ path });
  const all = colors(path);
  return all.reduce((sum, one) => sum + one, 0) / all.length;
}

/** Where the picture is, and what is in the middle of it. */
async function place(page: Page) {
  const box = await page.locator("[data-panel=view] canvas").boundingBox();
  if (!box) throw new Error("there is no picture");
  const at = (x: number, y: number) => [box.x + box.width * x, box.y + box.height * y] as const;
  const drag = async (button: "right" | "middle", by: [x: number, y: number], more?: "Alt") => {
    const [x, y] = at(0.5, 0.5);
    await page.mouse.move(x, y);
    // What the hand holds is asked for when it comes there.
    await page.waitForTimeout(300);
    if (more) await page.keyboard.down(more);
    await page.mouse.down({ button });
    await page.mouse.move(x + by[0], y + by[1], { steps: 12 });
    await page.mouse.up({ button });
    if (more) await page.keyboard.up(more);
  };
  return { ...box, at, drag };
}

/** Makes a camera of what is seen and says where that stands. The first one is seen after that. */
async function eye(page: Page): Promise<number[]> {
  const cameras = page.getByRole("list", { name: "Cameras" }).getByRole("button");
  const count = await cameras.count();
  await press(page, "Place a camera here");
  await expect(cameras).toHaveCount(count + 1);
  await expect(page.locator("[data-seeing]")).toBeVisible();
  const { placements } = JSON.parse(await call(page, "project.outline"));
  await cameras.first().click();
  await expect(cameras.first()).toHaveAttribute("aria-pressed", "true");
  // Whoever looks around begins with what is on screen.
  await film(page);
  return placements.at(-1).p;
}

test("whoever looks around sees it as bright as the shot", async ({ page }, info) => {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await press(page, "Shoot");
  await expect(page.locator("[data-now-shot]")).toBeVisible();
  const was = await mean(page, info, "shot");
  const camera = "pl_01kdvdna0ce00800000000000c";
  await call(page, "camera.setExposure", { camera, brighter: -3 });
  await expect.poll(() => mean(page, info, "dark")).toBeLessThan(was * 0.7);
  const dark = await mean(page, info, "dark");
  const { at } = await place(page);
  await page.mouse.move(...at(0.5, 0.5));
  await page.mouse.wheel(0, 40);
  await expect(page.getByText("Free view")).toBeVisible();
  const free = await mean(page, info, "free");
  expect(Math.abs(free / dark - 1)).toBeLessThan(0.1);
});

test("all of a scene is seen from above its ground, and as large as it can be", async ({
  page,
}) => {
  await page.goto("/");
  await press(page, "New: 3D");
  await expect(page.getByRole("tree", { name: "In this scene" })).toContainText("Floor");
  await press(page, "Shoot");
  const { scenes } = JSON.parse(await call(page, "project.outline"));
  const id = (kind: string) => `${kind}_${"7".padStart(26, "0")}`;
  const body = { shape: "box", params: { size: [1, 1, 1] } };
  await call(page, "entity.create", { id: id("en"), name: "Small", kind: "shape", body });
  const there = { id: id("pl"), scene: scenes[0].id, entity: id("en"), p: [0, 0.5, 0] };
  await call(page, "placement.drop", there);
  await film(page);
  const { at, drag, height } = await place(page);
  await page.mouse.move(...at(0.5, 0.5));
  await page.mouse.wheel(0, 40);
  await expect(page.getByText("Free view")).toBeVisible();
  await press(page, "See all");
  // A box of one metre is seen from some metres away, wherever the camera and the sun are.
  const [x = 0, y = 0, z = 0] = await eye(page);
  expect(Math.hypot(x, y - 0.5, z)).toBeLessThan(5);

  // Whoever is low and looks up would see it from below the ground.
  await drag("right", [0, -height * 0.45]);
  await expect(page.getByText("Free view")).toBeVisible();
  await page.keyboard.down("Shift");
  await drag("right", [0, -height * 0.2]);
  await page.keyboard.up("Shift");
  await press(page, "See all");
  const once = await eye(page);
  expect(once[1]).toBeGreaterThan(0.5);
  // That is from another side, and it is as far away as it has to be there: from that camera on
  // nothing changes.
  const last = page.getByRole("list", { name: "Cameras" }).getByRole("button").last();
  await last.click();
  await expect(last).toHaveAttribute("aria-pressed", "true");
  await film(page);
  await page.mouse.move(...at(0.5, 0.5));
  await page.mouse.wheel(0, 1);
  await expect(page.getByText("Free view")).toBeVisible();
  await press(page, "See all");
  const twice = await eye(page);
  expect(twice).toEqual(once.map((x) => expect.closeTo(x, 1)));
});

test("a hand stays above the ground, moves along, and finds the way back", async ({ page }) => {
  await page.goto("/");
  await press(page, "New: 3D");
  await expect(page.locator("[data-panel=view] canvas")).toBeVisible();
  await expect(page.getByRole("tree", { name: "In this scene" })).toContainText("Floor");
  await press(page, "Shoot");
  // This makes room for its answers, so the picture is elsewhere from then on.
  await call(page, "project.calc");
  const { at, drag, height } = await place(page);
  const isFree = page.getByText("Free view");
  await drag("right", [0, -height * 0.45]);
  await expect(isFree).toBeVisible();
  // Nobody comes through the floor by accident.
  const low = await eye(page);
  expect(low[1]).toBeGreaterThan(0.1);
  expect(low[1]).toBeLessThan(0.3);
  await drag("right", [0, -height * 0.45], "Alt");
  await expect(isFree).toBeVisible();
  expect((await eye(page))[1]).toBeLessThan(0);

  // To the side it goes along, and stands as high as before.
  await page.mouse.move(...at(0.5, 0.5));
  await page.mouse.wheel(0, 1);
  await expect(isFree).toBeVisible();
  const before = await eye(page);
  await drag("middle", [200, 0]);
  await expect(isFree).toBeVisible();
  const beside = await eye(page);
  expect(beside[0]).toBeLessThan((before[0] ?? 0) - 0.5);
  expect(beside[1]).toBeCloseTo(before[1] ?? 0, 1);

  // However long somebody turns the wheel, it is still to be seen. That comes last, because this
  // camera is a part of everything too.
  const away = async () => {
    await page.mouse.move(...at(0.5, 0.5));
    for (let n = 0; n < 60; n++) await page.mouse.wheel(0, 400);
    await expect(isFree).toBeVisible();
  };
  await away();
  await press(page, "See all");
  const all = Math.hypot(...(await eye(page)));
  await away();
  const far = Math.hypot(...(await eye(page)));
  expect(far).toBeGreaterThan(all * 2);
  // How far that is depends on where the cameras from before stand, and so on how large the
  // picture was in which the hand moved.
  expect(far).toBeLessThan(all * 30);
});

// In one go, so that the picture of that moment cannot be there yet.
for (const how of ["shot", "time"] as const) {
  for (const by of ["wheel", "hand"] as const) {
    test(`who goes to a moment by the ${how} and looks around by the ${by} at once stays there`, async ({
      page,
    }) => {
      await page.goto("/");
      await expect(page.getByLabel("Open a project folder")).toBeEnabled();
      await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
      const time = field(page, "Timecode");
      const shots = page.getByRole("group", { name: "Shots" }).locator("[data-shot]");
      await expect(time).toHaveValue("00:00:00:00");
      await film(page);
      await expect(shots).toHaveCount(2);
      const second = await shots.nth(1).elementHandle();
      await page.evaluate(
        ([how, by, second]) => {
          const time = document.querySelector<HTMLInputElement>("[aria-label=Timecode]");
          const canvas = document.querySelector("[data-panel=view] canvas");
          if (!time || !canvas || !second) throw new Error("not there");
          if (how === "shot") (second as HTMLElement).click();
          else {
            time.focus();
            const { set } =
              Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value") ?? {};
            set?.call(time, "00:00:02:12");
            time.dispatchEvent(new InputEvent("input", { bubbles: true }));
            const enter = { key: "Enter", bubbles: true, cancelable: true };
            time.dispatchEvent(new KeyboardEvent("keydown", enter));
          }
          const { x, y, width, height } = canvas.getBoundingClientRect();
          const at = (by: number) => ({
            ...{ clientX: x + width / 2 + by, clientY: y + height / 2, bubbles: true },
            ...{ button: 2, buttons: 2, pointerId: 1, isPrimary: true, pointerType: "mouse" },
          });
          if (by === "wheel")
            canvas.dispatchEvent(new WheelEvent("wheel", { ...at(0), deltaY: 40 }));
          else {
            canvas.dispatchEvent(new PointerEvent("pointerdown", at(0)));
            canvas.dispatchEvent(new PointerEvent("pointermove", at(30)));
            canvas.dispatchEvent(new PointerEvent("pointermove", at(60)));
            canvas.dispatchEvent(new PointerEvent("pointerup", at(60)));
          }
        },
        [how, by, second] as const,
      );
      await expect(page.getByText("Free view")).toBeVisible();
      // The moment of the scene that the second shot begins with.
      const its = JSON.parse(await call(page, "project.outline")).shots[1];
      expect(its.length).toBeGreaterThan(0);
      await press(page, "Back");
      await expect(page.getByText("Free view")).toHaveCount(0);
      await expect(time).toHaveValue("00:00:02:12");
    });
  }
}

test("whoever comes nearer stays in front of what is there, also when the mouse did not move", async ({
  page,
}) => {
  await page.goto("/");
  await press(page, "New: 3D");
  await expect(page.locator("[data-panel=view] canvas")).toBeVisible();
  await film(page);
  await press(page, "Shoot");
  const { scenes } = JSON.parse(await call(page, "project.outline"));
  const [box, there] = ["en_01kdvdna0be00800000000000b", "pl_01kdvdna0be00800000000000b"];
  const body = { shape: "box", params: { size: [1, 1, 1] } };
  await call(page, "entity.create", { id: box, name: "Box", kind: "shape", body });
  await call(page, "placement.drop", {
    id: there,
    scene: scenes[0].id,
    entity: box,
    p: [0, 1.6, 3],
  });
  await page.locator('[data-do="all.show"]').click();
  await film(page);
  const canvas = page.locator("[data-panel=view] canvas");
  const { at: now } = await place(page);
  // As after something was dropped there: the mouse is in the picture, and it did not say so.
  await page.mouse.move(0, 0);
  const [clientX, clientY] = now(0.5, 0.5);
  const step = { deltaY: -120, clientX, clientY };
  for (let n = 0; n < 40; n++) {
    await canvas.dispatchEvent("wheel", step);
    if (n < 10) await page.waitForTimeout(100);
  }
  // So long nothing in the picture changes any more.
  await film(page);
  await page.waitForTimeout(500);
  const [, , z = 0] = await eye(page);
  expect(z).toBeGreaterThan(3.6);
  expect(z).toBeLessThan(3.7);
});
