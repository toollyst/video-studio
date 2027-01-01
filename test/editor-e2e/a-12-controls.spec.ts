import { expect, known, onlyIn, picture, same, test, thereAndBack } from "./a-app.ts";
import type { EditorA } from "./a-editor.ts";

/** Controls that no other test here presses. Each one alone: what it says, back and forward. */
onlyIn("new");
const CAMERA = "Camera A";

const things: Record<string, (a: EditorA) => Promise<unknown>> = {
  camera: (a) => a.chooseNamed(CAMERA),
  Red: async (a) => {
    await a.add("Box", "Red");
    await a.chooseNamed("Red");
  },
  Spot: async (a) => {
    await a.add("Spotlight", "Spot");
    await a.chooseNamed("Spot");
  },
  Mark: async (a) => {
    await a.add("Point", "Mark");
    await a.chooseNamed("Mark");
  },
  "camera and Red": async (a) => {
    await a.add("Box", "Red");
    await a.chooseNamed(CAMERA);
  },
};

test.describe("Lists", () => {
  const LISTS: [thing: keyof typeof things, list: string, choice: string][] = [
    ["camera", "Where it goes", "Stays in one place"],
    ["camera and Red", "Look at", "Red"],
    ["camera", "A usual one", "50 mm"],
    ["Red", "Order of turning", "Z outside, Y, X inside (ZYX)"],
    ["Red", "Moves every", "3 frames"],
    ["Red", "Stands on", "its floor"],
    ["Red", "Made with AI?", "Partly"],
    ["Spot", "Shines as", "Lamp"],
    ["Mark", "Form", "Ball"],
  ];
  for (const [thing, list, choice] of LISTS)
    test(`${list}: "${choice}" is kept, back and forward`, async ({ a }) => {
      await things[thing]?.(a);
      // It is only asked for where each turn has its own numbers.
      if (list === "Order of turning") await a.press("Turn y over time");
      const before = await a.project();
      const was = await a.choice(list);
      expect(was).not.toBe(choice);
      await a.pick(list, choice);
      expect(await a.project(), "the project changed").not.toBe(before);
      // This one only gives the length, and is ready for the next one.
      if (list === "A usual one") expect(await a.read("Length of the lens")).toBe("50");
      else expect(await a.choice(list)).toBe(choice);
      await thereAndBack(a, before);
      expect(await a.choice(list)).toBe(was);
    });
  test("Looks: At something, and that is Camera A", async ({ a, look }) => {
    await things.Red?.(a);
    await a.write("x", "3");
    const before = await a.project();
    const was = await look("as placed", "plan");
    await a.pick("Looks", "At something");
    await same(a, before, "nothing yet, it is asked for first");
    await a.pick("At", CAMERA);
    expect(await a.project()).not.toBe(before);
    expect(await a.choice("At")).toBe(CAMERA);
    picture.hasChanged(await look("turned to the camera", "plan"), was);
    await thereAndBack(a, before);
  });
  test("How much it sees: from top to bottom is less than from left to right", async ({ a }) => {
    await a.chooseNamed(CAMERA);
    const wide = Number.parseFloat(await a.read("How much it sees"));
    await a.pick("from", "top to bottom");
    const high = Number.parseFloat(await a.read("How much it sees"));
    expect(high).toBeLessThan(wide);
    await a.pick("from", "corner to corner");
    expect(Number.parseFloat(await a.read("How much it sees"))).toBeGreaterThan(wide);
    // The same picture, only said in another way.
    expect(await a.read("Length of the lens")).toBe("35");
  });
  for (const [axis, at] of [
    ["y", 1],
    ["z", 2],
  ] as const)
    test(`a row goes along ${axis}`, async ({ a }) => {
      await things.Red?.(a);
      await a.write("Row of", "3", "Tab");
      await a.write("Meters", "2", "Tab");
      await a.pick("Row along", axis);
      const before = await a.project();
      await a.press("Make the row");
      const { placements } = await a.outline();
      const row = placements.slice(-3).map(({ p }: { p: number[] }) => p);
      for (const i of [1, 2]) {
        expect(row[i][at] - row[i - 1][at]).toBeCloseTo(2, 4);
        for (const other of [0, 1, 2].filter((n) => n !== at))
          expect(row[i][other]).toBeCloseTo(row[0][other], 4);
      }
      await thereAndBack(a, before);
    });
});

test.describe("In which space a color is written", () => {
  for (const name of ["base_color", "specular_color", "emission_color", "fuzz_color"])
    test(`${name}: P3 is kept, back and forward`, async ({ a }) => {
      await things.Red?.(a);
      const list = `${name} space`;
      const before = await a.project();
      expect(await a.choice(list)).toBe("sRGB");
      await a.pick(list, "P3");
      expect(await a.project()).not.toBe(before);
      expect(await a.choice(list)).toBe("P3");
      await thereAndBack(a, before);
    });
});

test.describe("The head of a camera", () => {
  for (const [field, value] of [
    ["Head pan \u00b0", "15"],
    ["Head tilt \u00b0", "-8"],
    ["Head roll \u00b0", "10"],
  ] as const)
    test(`${field} ${value} is seen, and taken back`, async ({ a, look }) => {
      await things["camera and Red"]?.(a);
      const before = await a.project();
      const was = await look("before");
      await a.write(field, value);
      expect(await a.read(field)).toBe(value);
      picture.hasChanged(await look(`${field} ${value}`), was);
      await thereAndBack(a, before);
      picture.isAsBefore(await look("undone"), was);
    });
  test("Look at Red: turned to it from wherever the camera is", async ({ a, look }) => {
    await things["camera and Red"]?.(a);
    await a.pick("Look at", "Red");
    await a.write("x", "4");
    const from = await look("from 4 m to the right");
    await a.pick("Look at", "Nothing, it turns");
    picture.hasChanged(await look("looks straight ahead"), from);
  });
});

test.describe("Camera values that change over time", () => {
  for (const [box, field, to] of [
    ["Lens over time", "Length of the lens", "70"],
    ["Aperture over time", "Aperture f/", "16"],
    ["Film speed over time", "ISO", "3200"],
    ["Shutter over time", "Shutter angle", "90"],
    ["Brighter in stops over time", "Brighter by", "2"],
  ] as const)
    test(`${box}: between two keys it is between`, async ({ a }) => {
      await a.chooseNamed(CAMERA);
      const before = await a.project();
      const first = Number.parseFloat(await a.read(field));
      await a.toggle(box);
      expect(await a.isOn(box)).toBe(true);
      await a.toSecond(4);
      await a.write(field, to);
      await a.toSecond(2);
      const middle = Number.parseFloat(await a.read(field));
      const last = Number(to);
      expect(middle).toBeGreaterThan(Math.min(first, last));
      expect(middle).toBeLessThan(Math.max(first, last));
      await a.toSecond(9);
      expect(Number.parseFloat(await a.read(field))).toBe(last);
      await a.toSecond(0);
      expect(Number.parseFloat(await a.read(field))).toBe(first);
      await a.undo();
      await a.undo();
      await same(a, before);
    });
});

for (const keep of [false, true])
  test(`Filter over time, "Keep the brightness" was ${keep ? "on" : "off"}: the first moment stays as it was`, async ({
    a,
    look,
  }) => {
    await a.chooseNamed(CAMERA);
    if (!keep) await a.toggle("Keep the brightness of the scene");
    const first = await a.read("Filter");
    expect(Number(first)).toBeGreaterThan(5);
    const was = await look("before");
    await a.toggle("Filter in stops over time");
    await a.toSecond(4);
    await a.write("Filter", "7");
    expect(await a.read("Filter")).toBe("7");
    await a.toStart();
    const is = await look("the first moment after it");
    if (keep) known(243);
    expect(await a.read("Filter")).toBe(first);
    picture.isAsBefore(is, was);
  });

test.describe("What carries a camera, from a later moment on", () => {
  test("a new one comes in as long as it was told to", async ({ a, page }) => {
    await a.chooseNamed(CAMERA);
    await a.toSecond(2);
    await a.write("Fix: how long the new one comes in", "2s", "Tab");
    const its = page.getByLabel("Fix: how long the new one comes in").locator("xpath=../..");
    await its.getByRole("button", { name: "Add span" }).click();
    const before = await a.project();
    await a.write("Fix x m", "2");
    expect(await a.project()).not.toBe(before);
    await a.toSecond(3);
    const [half = 0] = await a.where();
    await a.toSecond(5);
    const [whole = 0] = await a.where();
    await a.toSecond(1);
    const [none = 9] = await a.where();
    expect(none).toBeCloseTo(0, 2);
    expect(whole).toBeCloseTo(2, 2);
    expect(half, "on its way").toBeGreaterThan(0.1);
    expect(half).toBeLessThan(1.9);
  });
});

test.describe("What something follows from here on", () => {
  test.beforeEach(async ({ a }) => {
    await a.add("Box", "Blue");
    await a.chooseNamed("Blue");
    await a.write("x", "2");
    await a.add("Box", "Red");
    await a.chooseNamed("Red");
  });
  test("Change: from 4 s on it goes where Blue goes, and not before", async ({ a }) => {
    await a.toSecond(4);
    const before = await a.project();
    await a.pick("From here on", "Blue");
    await a.press("Change");
    expect(await a.project()).not.toBe(before);
    await a.chooseNamed("Blue");
    const at = async (second: number) => {
      await a.toSecond(second);
      return (await a.where())[0];
    };
    await a.chooseNamed("Red");
    const [early, late] = [await at(1), await at(8)];
    await a.chooseNamed("Blue");
    await a.write("x", "5");
    await a.chooseNamed("Red");
    expect(await at(1)).toBeCloseTo(early, 2);
    expect(await at(8)).toBeCloseTo(late + 3, 1);
  });
  test("and it is taken out of the list again", async ({ a, page }) => {
    await a.toSecond(4);
    const before = await a.project();
    await a.pick("From here on", "Blue");
    await a.press("Change");
    const its = page.locator("[data-panel=values]").getByRole("group", { name: "Follow" });
    await expect(its.getByText(/follows Blue/)).toBeVisible();
    await its.getByRole("button", { name: "Delete" }).last().click();
    await expect(its.getByText(/follows Blue/)).toHaveCount(0);
    await a.undo();
    await a.undo();
    await same(a, before);
  });
});

test.describe("The world of a sky", () => {
  test.beforeEach(async ({ a }) => {
    await a.pick("Behind everything", "The sky at an hour");
    await a.chooseNamed("Sun");
    await a.find("Take out of the scene");
    await expect.poll(() => a.names()).not.toContain("Sun");
    await a.write("Hour", "17");
  });
  for (const [field, value, seen] of [
    ["Red, green and blue light it scatters", "0.03", true],
    ["Light the dust scatters", "0.05", true],
    ["Light it takes", "0.05", true],
    ["It goes on ahead", "0.2", false],
    ["How large the world is", "3000", false],
    ["It ends", "50", false],
    ["Dust gets thinner every", "4", true],
    ["Through full clouds", "0.9", false],
    ["Exposure looks at the sky", "0.9", false],
    ["Turned at first", "90", false],
    ["It turns", "180", false],
  ] as const)
    test(`${field}: ${value} is kept${seen ? " and seen" : ""}`, async ({ a, look }) => {
      const before = await a.project();
      const was = await look("before");
      const old = await a.read(field);
      await a.write(field, value);
      expect(await a.project(), "the project changed").not.toBe(before);
      expect(await a.read(field)).toBe(value);
      if (seen) picture.hasChanged(await look(`${field} ${value}`), was);
      await thereAndBack(a, before);
      expect(await a.read(field)).toBe(old);
    });
  for (const field of ["Light at night", "Stars"])
    test(`${field}: more of it is seen at night`, async ({ a, look }) => {
      await a.write("Hour", "1");
      const was = await look("at night");
      await a.write(field, field === "Stars" ? "50" : "2");
      picture.hasChanged(await look("more"), was);
    });
  test("There is air: without it the sky is black by day", async ({ a, look }) => {
    const sky = (is: Awaited<ReturnType<typeof look>>) =>
      is.rgb.slice(0, 300).reduce((x, y) => x + y) / 300;
    const before = await a.project();
    const was = sky(await look("with air"));
    expect(await a.isOn("There is air")).toBe(true);
    await a.toggle("There is air");
    expect(sky(await look("without"))).toBeLessThan(was / 4);
    await thereAndBack(a, before);
  });
  test("the sun of the sky throws no shadows any more", async ({ a, look }) => {
    await a.add("Box", "Red");
    await a.chooseNothing();
    const before = await a.project();
    const was = await look("with shadows");
    const box = (await a.isOn("Shadows")) ? 0 : 1;
    await a.toggle("Shadows", box);
    expect(await a.project()).not.toBe(before);
    picture.hasChanged(await look("without"), was);
    await thereAndBack(a, before);
  });
  test("a sun stays where it is: High and Around are what is typed", async ({ a, look }) => {
    await a.pick("It", "stays where it is");
    await a.write("High", "10");
    await a.write("Around from the north", "120");
    expect(await a.read("High")).toBe("10");
    expect(await a.read("Around from the north")).toBe("120");
    const at17 = await look("at 17 h");
    await a.write("Hour", "3");
    picture.isAsBefore(await look("at 3 h it still stands there"), at17);
  });
  test("a sun goes around once in 10 hours: 10 hours later it is the same", async ({ a }) => {
    const says = async () => {
      const is = await a.ask("scene.world", { scene: (await a.outline()).scenes[0].id, t: 0 });
      return is.suns[0].at as number[];
    };
    await a.pick("It", "goes around");
    await a.write("Once around in", "10");
    await a.write("Hour", "3");
    const at3 = await says();
    await a.write("Hour", "8");
    expect((await says())[1]).not.toBeCloseTo(at3[1] as number, 0);
    await a.write("Hour", "13");
    expect((await says())[1]).toBeCloseTo(at3[1] as number, 1);
  });
  test("Each time as strong: 1, 0.35 is kept, a word goes back", async ({ a }) => {
    await a.write("Each time as strong", "1, 0.35");
    const kept = await a.read("Each time as strong");
    expect(kept.replace(/\s/g, "")).toBe("1,0.35");
    const before = await a.project();
    await a.write("Each time as strong", "1, much");
    expect(await a.read("Each time as strong")).toBe(kept);
    await same(a, before);
  });
  test("a sun changes over time, and one moment is taken out", async ({ a, page }) => {
    // The fog, the corners and the hour have such a box, too, each with its own words.
    await a.toggle("It changes over time");
    await a.toSecond(4);
    await a.write("Kelvins", "2500");
    await a.toSecond(2);
    const middle = Number(await a.read("Kelvins"));
    expect(middle).toBeGreaterThan(2500);
    expect(middle).toBeLessThan(5772);
    const moments = page.getByRole("list", { name: /^Moments of/ }).getByRole("listitem");
    await expect(moments).toHaveCount(2);
    const before = await a.project();
    await moments.last().getByRole("button", { name: "Take out" }).click();
    await expect(moments).toHaveCount(1);
    await thereAndBack(a, before);
  });
  test("the date is typed with the keys", async ({ a, page }) => {
    const before = await a.project();
    const date = page.locator("[data-panel=scene]").getByLabel("Date", { exact: true });
    const { height, width } = (await date.boundingBox()) ?? { height: 0, width: 0 };
    await date.click({ position: { x: width * 0.12, y: height / 2 } });
    await page.keyboard.type("12242026");
    await page.keyboard.press("Tab");
    await expect.poll(() => a.read("Date")).toBe("2026-12-24");
    await expect.poll(() => a.project()).not.toBe(before);
    await a.write("Hour", "12");
  });
});

test.describe("A plain day", () => {
  for (const [field, value] of [
    ["The sky, red", "0.9"],
    ["Color of the sun, red", "0.1"],
    ["Color of that, red", "0.9"],
  ] as const)
    test(`${field}: ${value} is kept, and seen`, async ({ a, look }) => {
      const before = await a.project();
      const was = await look("before");
      await a.write(field, value);
      expect(await a.project()).not.toBe(before);
      expect(await a.read(field)).toBe(value);
      // What is above the edge of the ground is not in the picture unless there is something.
      const is = await look(`${field} ${value}`);
      if (field === "The sky, red") picture.hasChanged(is, was);
      await thereAndBack(a, before);
    });
});

test.describe("Folded parts open and close with the mouse", () => {
  const PARTS: [thing: keyof typeof things, panel: string, words: string | RegExp][] = [
    ["Red", "values", "All values"],
    ["Red", "values", "All that can change"],
    ["Red", "values", "Precisely"],
    ["Red", "values", /^Where it is in/],
    ["camera", "values", /^Where it is in/],
    ["Red", "view", "What is drawn"],
    ["Red", "scene", "What this day is like"],
  ];
  for (const [thing, panel, words] of PARTS)
    test(`${words} of ${thing}`, async ({ a, page }) => {
      await things[thing]?.(a);
      const head = page.locator(`[data-panel=${panel}] summary`).filter({ hasText: words }).first();
      const part = head.locator("xpath=..");
      const isOpen = () => part.evaluate((one) => (one as HTMLDetailsElement).open);
      const first = await isOpen();
      await head.click();
      await expect.poll(isOpen).toBe(!first);
      await head.click();
      await expect.poll(isOpen).toBe(first);
      if (!first) await head.click();
      await expect(part.locator("xpath=./*[not(self::summary)]").first()).toBeVisible();
      await expect(part).not.toHaveText(await head.innerText());
    });
  test("what is in the list of the project is chosen, opened and closed there", async ({
    a,
    page,
  }) => {
    await things.Red?.(a);
    await a.chooseNothing();
    const scene = page.locator("[data-panel=scene]");
    const row = scene
      .getByRole("list", { name: "Entities inside" })
      .getByRole("button", { name: "Red", exact: true });
    // Open is what was opened before: the outer one first, then the one in it.
    for (const name of ["Inside the project", "Entities"]) {
      const head = scene
        .locator("summary")
        .filter({ hasText: new RegExp(`^${name}$`) })
        .first();
      const isOpen = () => head.evaluate((one) => (one.parentElement as HTMLDetailsElement).open);
      if (await isOpen()) {
        await head.click();
        await expect(row).toBeHidden();
      }
      await head.click();
      await expect.poll(isOpen).toBe(true);
    }
    await row.click();
    await expect(page.locator("[data-panel=values]")).toContainText("All fields of Red");
  });
});

test.describe("Words that are missing in a language", () => {
  const says = (page: import("@playwright/test").Page) =>
    page.locator("[data-panel=scene] output").filter({ hasText: /missing|language/i });
  test("en: a count of all, and 0 or more are missing", async ({ a, page }) => {
    const before = await a.project();
    await a.write("Language", "en", null);
    await a.press("Count missing words");
    await expect(says(page)).toHaveText(/^\d+ of \d+ missing, \d+ in one language only$/);
    await same(a, before);
  });
});

test("Shot asked for: only this one, or leave it", async ({ a, page }) => {
  await a.toSecond(4);
  await a.press("Cut here");
  await a.chooseNamed(CAMERA);
  const asks = page.locator("[data-which-shots]");
  const before = await a.project();
  await a.write("turn y", "20");
  await expect(asks).toContainText(CAMERA);
  await a.press("Leave it");
  await expect(asks).toHaveCount(0);
  await same(a, before, "left as it was");
  await a.write("turn y", "20");
  await a.press("Only this shot");
  await expect(asks).toHaveCount(0);
  const { shots, placements } = await a.outline();
  expect(shots[0].camera).not.toBe(shots[1].camera);
  const turned = (id: string) =>
    placements
      .find((one: { id: string }) => one.id === id)
      .turn.e.some((angle: number) => Math.abs(angle) > 0.1);
  const its = shots.map(({ camera }: { camera: string }) => turned(camera));
  expect(its.sort()).toEqual([false, true]);
  await thereAndBack(a, before);
});
test("Shots asked for: Change all of them keeps one camera", async ({ a, page }) => {
  await a.toSecond(4);
  await a.press("Cut here");
  await a.chooseNamed(CAMERA);
  const before = await a.project();
  await a.write("turn y", "20");
  await a.press("Change all of them");
  await expect(page.locator("[data-which-shots]")).toHaveCount(0);
  expect(await a.project()).not.toBe(before);
  const { shots } = await a.outline();
  expect(shots[0].camera).toBe(shots[1].camera);
  expect(await a.read("turn y")).toBe("20");
  await thereAndBack(a, before);
});

test("the pictures are swapped by the button beside the plan, and by the one beside the small one", async ({
  a,
  look,
  page,
}) => {
  await a.add("Box", "Red");
  for (const [room, panel] of [
    ["place", "plan"],
    ["shoot", "small"],
  ] as const) {
    await a.goTo(room);
    const was = await look(`${room} before`);
    const swap = page.locator(`[data-panel=${panel}] button[data-do="view.swap"]`).first();
    await swap.click();
    picture.hasChanged(await look(`${room} swapped`), was);
    await swap.click();
    picture.isAsBefore(await look(`${room} back`), was);
  }
});
