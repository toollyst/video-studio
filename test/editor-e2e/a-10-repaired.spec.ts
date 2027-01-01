import { expect, known, onlyIn, picture, same, test } from "./a-app.ts";
import type { EditorA } from "./a-editor.ts";
import type { Seen } from "./app.ts";

/** Errors that were found and repaired. They have to stay so. */
onlyIn("new");

/** How many colors a look has beside each other. */
const WIDE = 160;
/** The average color of a part of the picture, in shares of its size. */
function colorAt({ rgb }: Seen, [x0, y0, x1, y1]: [number, number, number, number]) {
  const [sum, wide, height] = [[0, 0, 0], WIDE, rgb.length / 3 / WIDE];
  let many = 0;
  for (let y = Math.floor(y0 * height); y < y1 * height; y++)
    for (let x = Math.floor(x0 * wide); x < x1 * wide; x++, many++)
      for (const i of [0, 1, 2]) sum[i] = (sum[i] as number) + (rgb[(y * wide + x) * 3 + i] ?? 0);
  return sum.map((all) => all / many) as [number, number, number];
}
/** A box Red in the middle of the picture, chosen. */
const red = async (a: EditorA) => {
  await a.add("Box", "Red");
  await a.chooseNamed("Red");
};

test("#21 a camera that follows something can be moved by its numbers", async ({ a }) => {
  await red(a);
  await a.chooseNamed("Camera A");
  await a.pick("Follows", "Red");
  const [, was] = await a.where();
  await a.write("Follow y m", "4");
  await expect.poll(async () => (await a.where())[1]).toBeGreaterThan(was + 1);
});
test("#22 what is attached to something that follows does not jump", async ({ a }) => {
  await a.add("Box", "Lead");
  await a.chooseNamed("Lead");
  await a.press("Place x over time");
  await a.toSecond(4);
  await a.write("Place x", "4");
  await a.toStart();
  await a.add("Box", "Red");
  await a.chooseNamed("Red");
  await a.pick("Follows", "Lead");
  await a.toSecond(2);
  const was = await a.where();
  // What it follows is what it is attached to, as in the issue.
  await a.attach("Red", "Lead");
  await a.chooseNamed("Red");
  const is = await a.where();
  for (const i of [0, 1, 2] as const) expect(is[i]).toBeCloseTo(was[i], 2);
});
test("#23 a number typed after Enter in the same field begins anew", async ({ a, page }) => {
  await red(a);
  await a.write("x", "2");
  await page.keyboard.type("-1");
  await a.keyInField("Enter");
  await expect.poll(() => a.read("x")).toBe("-1");
});
test("#29 D, B and V work right after a choice in the list of the scene", async ({ a, page }) => {
  await red(a);
  await a.write("y", "2");
  const list = page.locator("[data-panel=scene]");
  const press = async (key: string) => {
    await list.getByRole("treeitem", { name: "Floor", exact: true }).click();
    await list.getByRole("treeitem", { name: "Red", exact: true }).click();
    await page.keyboard.press(key);
  };
  await press("d");
  await expect.poll(async () => (await a.where())[1]).toBeCloseTo(0.5, 3);
  const cut = page.getByRole("button", { name: "Cut tool", exact: true });
  const was = await cut.getAttribute("aria-pressed");
  await press("b");
  await expect(cut).not.toHaveAttribute("aria-pressed", String(was));
});
test("#31 Shift on a ring turns the path around the point that is held", async ({ a, page }) => {
  await red(a);
  for (const [second, x] of [
    [1, "1"],
    [2, "3"],
  ] as const) {
    if (second === 1) await a.press("Place x over time");
    await a.toSecond(second);
    await a.write("Place x", x);
  }
  const was = await a.where();
  const before = await a.project();
  await a.chooseNamed("Red");
  await page.keyboard.down("Shift");
  await a.grab("turn y", [50, 15]);
  await page.keyboard.up("Shift");
  expect(await a.project()).not.toBe(before);
  const is = await a.where();
  for (const i of [0, 1, 2] as const) expect(is[i]).toBeCloseTo(was[i], 2);
});
test("#32 Be here puts what floats on the floor", async ({ a }) => {
  await red(a);
  await a.write("y", "3");
  await a.write("z", "2");
  await a.press("Be here at 00:00:00:00");
  await a.choose([0.3, 0.85]);
  await expect.poll(async () => (await a.where())[1]).toBeCloseTo(0.5, 2);
});
test("#33 Aim at one moment leaves the other end of the shot alone", async ({ a }) => {
  await a.chooseNamed("Camera A");
  await a.press("Place x over time");
  await a.toSecond(4);
  await a.write("Place x", "2");
  await a.toSecond(2);
  await a.aim([100, 0]);
  await a.toSecond(4);
  await a.chooseNamed("Camera A");
  expect(Number(await a.read("turn y"))).toBeCloseTo(0, 1);
});
test("#36 Undo of another film says which one, or shows it", async ({ a, page }) => {
  await a.pick("Aspect", "2.39");
  await a.press("New film");
  await a.pick("Film", 1);
  await a.undo();
  await a.undo();
  await expect(page.locator("body")).toContainText(/Film/);
  expect(await a.choice("Film")).toBe("Film");
});
test("#42 a ball of 1e30 m does not stop the page", async ({ a }) => {
  await a.add("Ball", "Red");
  await a.chooseNamed("Red");
  await a.write("radius", "1e30");
  const began = Date.now();
  await a.write("x", "1");
  expect(Date.now() - began).toBeLessThan(8000);
  expect(await a.read("x")).toBe("1");
});
test("#43 a number typed for a lower layer counts, or it says why not", async ({ a }) => {
  await red(a);
  await a.press("Place y over time");
  await a.press("New layer");
  await a.write("y", "2");
  await expect.poll(async () => (await a.where())[1]).toBeCloseTo(2, 2);
});
test("#44 turn y of a camera whose head looks at something says so", async ({ a, page }) => {
  await red(a);
  await a.chooseNamed("Camera A");
  await a.pick("Look at", "Red");
  await a.write("turn y", "40");
  await expect(page.locator("[data-panel=values]")).toContainText(/looks at|Not seen while/);
});
test("#45 Color over time says that a photo is in its place", async ({ a, page }) => {
  await red(a);
  const png = Buffer.from(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
    "base64",
  );
  const asks = page.waitForEvent("filechooser");
  await a.press("Picture for base_color");
  await (await asks).setFiles({ name: "dot.png", mimeType: "image/png", buffer: png });
  await expect.poll(async () => (await a.project()).includes("dot.png")).toBe(true);
  await a.toggle("Color over time");
  await expect(page.locator("[data-panel=values]")).toContainText("the picture is in its place");
});
for (const [field, value] of [
  ["Roughness", "1.3"],
  ["Roughness", "-0.2"],
  ["Metal", "5"],
  ["Coat", "2"],
] as const)
  test(`#46 ${field} ${value} is refused with a reason`, async ({ a }) => {
    await red(a);
    const before = await a.project();
    await a.write(field, value);
    expect(await a.says()).not.toBe("");
    await same(a, before);
  });
for (const no of ["0", "180"])
  test(`#47 How much it sees ${no} is refused with a reason`, async ({ a }) => {
    await a.chooseNamed("Camera A");
    const before = await a.project();
    await a.write("How much it sees", no);
    expect(await a.says()).not.toBe("");
    await same(a, before);
  });
test("#50 two scenes may have the same number, and the lists tell them apart", async ({ a }) => {
  await a.find("Make a scene");
  await a.answer("Attic");
  await a.pick("Show", "002 Attic");
  await a.write("Scene number", "001");
  expect(await a.choices("Show")).toEqual(expect.arrayContaining(["001 Scene 1", "001 Attic"]));
});
test("#53 All in the plan shows what grows", async ({ a, look }) => {
  await red(a);
  await a.write("size", "30");
  await a.chooseNothing();
  await a.showAllInPlan();
  await look("all of it", "plan");
  await a.chooseNamed("Red");
  await a.press("Chosen");
  picture.hasContent(await look("chosen", "plan"));
});
test("#60 a camera stays level when what carries it is attached elsewhere", async ({ a, look }) => {
  await a.add("Box", "Red");
  await a.chooseNamed("Red");
  await a.write("width", "3");
  await a.write("turn x", "20");
  await a.add("Box", "Host");
  await a.chooseNamed("Host");
  await a.write("turn y", "30");
  await a.write("x", "3");
  await a.chooseNothing();
  const seen = await look("before");
  await a.attach("Camera A", "Red");
  await a.chooseNamed("Camera A");
  const was = await a.where();
  await a.attach("Red", "Host");
  await a.chooseNamed("Camera A");
  const is = await a.where();
  for (const i of [0, 1, 2] as const) expect(is[i]).toBeCloseTo(was[i], 2);
  await a.chooseNothing();
  picture.isAsBefore(await look("attached twice"), seen);
});
test("#67 what cannot be seen is not taken by a press", async ({ a }) => {
  await a.add("Ball", "Behind");
  await a.add("Box", "Front");
  await a.chooseNamed("Front");
  await a.write("z", "3");
  await a.write("y", "1");
  await a.chooseNamed("Behind");
  await a.write("y", "1.3");
  await a.chooseNamed("Front");
  await a.write("Opacity", "0");
  await a.chooseNothing();
  await a.choose([0.5, 0.58]);
  await expect.poll(() => a.chosen()).toEqual(["Behind"]);
});
test("#72 a name of characters that cannot be seen is refused", async ({ a }) => {
  await red(a);
  const before = await a.project();
  await a.write("Name", "\u200b\u200b");
  await same(a, before);
  expect(await a.says()).not.toBe("");
});
test("#74 a very small angle of a camera is not shown as 0", async ({ a }) => {
  await a.chooseNamed("Camera A");
  await a.write("How much it sees", "0.01");
  expect(Number(await a.read("How much it sees"))).toBeCloseTo(0.01, 4);
});
test("#77 the color behind everything does not change with the camera", async ({ a, look }) => {
  await a.pick("Behind everything", "One color");
  await a.paint("Color behind everything", "#4080c0");
  const was = colorAt(await look("before"), [0, 0, 1, 0.2]);
  await a.chooseNamed("Camera A");
  await a.write("Brighter by", "3");
  const is = colorAt(await look("3 stops brighter"), [0, 0, 1, 0.2]);
  for (const i of [0, 1, 2] as const) {
    expect(Math.abs(is[i] - was[i])).toBeLessThan(3);
    expect(Math.abs(was[i] - ([64, 128, 192][i] as number))).toBeLessThan(4);
  }
});

test.describe("The sky at an hour", () => {
  test.beforeEach(({ a }) => a.pick("Behind everything", "The sky at an hour"));

  test("#80 a wrong number of clouds is called so", async ({ a }) => {
    await a.write("Clouds", "3");
    expect(await a.says()).toMatch(/clouds/i);
  });
  test("#81 the limits of the hour are hours", async ({ a }) => {
    await a.write("Hour", "-1");
    expect(await a.says()).toMatch(/hours/);
  });
  test("#82 half past midnight is typed as 0.5", async ({ a }) => {
    await a.write("Hour", "12");
    await a.write("Minute", "30");
    await a.write("Hour", "0.5");
    expect([await a.read("Hour"), await a.read("Minute")]).toEqual(["0", "30"]);
  });
  test("#83 at 23 h it is night, or the page offers a way there", async ({ a, look, page }) => {
    const day = await look("the hour at first");
    await a.write("Hour", "23");
    const night = await look("23 h");
    const says = await page.locator("[data-panel=scene]").innerText();
    expect(night.mean < day.mean - 10 || /sun stands in the scene/i.test(says)).toBe(true);
  });
  test("#119 a refused strength of a sun goes back", async ({ a }) => {
    await a.press("Two suns");
    const before = await a.project();
    const old = await a.read("Lux without air");
    await a.write("Lux without air", "-5");
    expect(await a.says()).not.toBe("");
    expect(await a.read("Lux without air")).toBe(old);
    await same(a, before);
  });
  for (const name of ["EARTH", "Earth", "mars", "a/b"])
    test(`#116-118, #126, #127 a sky cannot be kept as "${name}"`, async ({ a }) => {
      await a.write("What to call this sky", name, null);
      const { length } = await a.choices("Behind everything");
      if (await a.can("Keep as one to take")) {
        await a.press("Keep as one to take");
        expect(await a.says()).not.toBe("");
      }
      expect(length).toBe(4);
      for (const given of ["Earth", "Mars", "No air"]) expect(await a.can(given)).toBe(true);
    });
});

test("#88 Night of a film twice makes one moon", async ({ a }) => {
  await a.press("Night of a film");
  await a.press("Night of a film");
  expect((await a.names()).filter((name) => /moon/i.test(name))).toHaveLength(1);
});

test.describe("Fog", () => {
  test.beforeEach(({ a }) => a.toggle("Fog"));
  test("#91 0 is refused with a reason", async ({ a }) => {
    const before = await a.project();
    await a.write("One sees", "0");
    expect(await a.says()).not.toBe("");
    await same(a, before);
  });
  test("#92 a number that is too small has its limit in meters", async ({ a }) => {
    await a.write("One sees", "0.01");
    expect(await a.says()).toMatch(/from 0\.39\d* meters up/);
  });
  for (const far of ["30000", "1000000", "1000000000000"])
    test(`#93 ${far} m stay as they were typed`, async ({ a, look }) => {
      await a.write("One sees", far);
      await a.keyInField("Tab");
      expect(await a.read("One sees")).toBe(far);
      picture.hasContent(await look("a thin fog"));
    });
  test("#94 a color of its own is that color", async ({ a, look }) => {
    await a.toggle("A color of its own");
    await a.paint("Color of the fog", "#4080c0");
    await a.write("One sees", "0.5");
    const is = colorAt(await look("only fog"), [0.1, 0.1, 0.9, 0.9]);
    for (const [i, one] of [64, 128, 192].entries())
      expect(Math.abs((is[i] as number) - one)).toBeLessThan(12);
  });
  test("#95 in a thick fog the sun throws no sharp shadow", async ({ a, look }) => {
    await red(a);
    await a.write("One sees", "3");
    await a.write("y", "2");
    const shadow = await look("with a shadow");
    await a.toggle("Throws a shadow");
    const none = await look("without");
    const far = shadow.rgb.reduce(
      (most, v, i) => Math.max(most, Math.abs(v - (none.rgb[i] ?? 0))),
      0,
    );
    expect(far).toBeLessThan(40);
  });
  test("#122 a lamp glows in a fog", async ({ a, look }) => {
    await a.press("Night of a film");
    await a.add("Lamp", "Lamp");
    await a.chooseNamed("Lamp");
    await a.write("y", "2");
    await a.write("Power", "50000");
    await a.write("One sees", "20");
    const near = colorAt(await look("a lamp in a fog"), [0.4, 0.4, 0.6, 0.6]);
    await a.write("Power", "1");
    const off = colorAt(await look("nearly off"), [0.4, 0.4, 0.6, 0.6]);
    // Not made yet, decided for later.
    known(122);
    expect(near[0]).toBeGreaterThan(off[0] + 3);
  });
});

test("#98 Fit to this picture gives the same with every quality", async ({ a, page }) => {
  await red(a);
  const got: string[] = [];
  for (const one of ["Fast", "Best"]) {
    await a.pick("Quality", one);
    await page.waitForTimeout(1500);
    await a.write("Exposure of the scene", "9");
    await a.press("Fit to this picture");
    await expect.poll(() => a.read("Exposure of the scene")).not.toBe("9");
    got.push(await a.read("Exposure of the scene"));
  }
  expect(Number(got[0])).toBeCloseTo(Number(got[1]), 1);
});
test("#125 a refused strength of the sun is called as its field", async ({ a }) => {
  await a.write("Its sun", "-3");
  expect(await a.says()).not.toMatch(/"power"/);
  expect(await a.says()).not.toBe("");
});
test("#142 sharp on what is behind the camera: the page says so", async ({ a, page }) => {
  await red(a);
  await a.write("z", "30");
  await a.chooseNamed("Camera A");
  await a.pick("On", "Red");
  await expect(page.locator("body")).toContainText("what it is sharp on is behind it");
});
test("#157 Go there on a wall leads along the floor", async ({ a }) => {
  await a.add("Box", "Wall");
  await a.chooseNamed("Wall");
  await a.write("width", "6");
  await a.write("height", "4");
  await a.write("y", "2");
  await a.write("z", "-3");
  await red(a);
  await a.press("Go there");
  await a.choose([0.7, 0.45]);
  await a.key("Enter");
  await a.toSecond(9);
  await a.chooseNamed("Red");
  await expect.poll(async () => (await a.where())[0]).toBeGreaterThan(0.2);
  expect((await a.where())[1]).toBeCloseTo(0.5, 1);
});
for (const [box, kind, field, typed, is] of [
  ["lamp", "Lamp", "Bulb radius", "50cm", "0.5"],
  ["lamp", "Lamp", "Temperature K", "3200K", "3200"],
  ["spotlight", "Spotlight", "Cone", "45\u00b0", "45\u00b0"],
] as const)
  test(`#167 ${field} of a ${box} takes ${typed}`, async ({ a }) => {
    await a.add(kind, "Bulb");
    await a.chooseNamed("Bulb");
    await a.write(field, typed);
    expect(await a.says()).toBe("");
    expect(await a.read(field)).toBe(is);
  });
test("#168 the sun cannot be wider than 90 degrees", async ({ a }) => {
  await a.chooseNamed("Sun");
  const before = await a.project();
  await a.write("Degrees wide", "91");
  expect(await a.says()).toMatch(/90/);
  await same(a, before);
});
test("#170 Escape ends Place a camera here while it is pulled", async ({ a, page }) => {
  await a.goTo("shoot");
  const before = await a.project();
  const button = page.getByRole("button", { name: "Place a camera here", exact: true });
  const from = await button.boundingBox();
  const plan = await a.shows("plan");
  if (!from) throw new Error("there is no such button");
  for (const escapes of [true, false]) {
    await page.mouse.move(from.x + 5, from.y + 5);
    await page.mouse.down();
    await page.mouse.move(plan.x + plan.width / 2, plan.y + plan.height / 2, { steps: 8 });
    if (escapes) await page.keyboard.press("Escape");
    await page.mouse.up();
    if (escapes) await same(a, before);
    else await expect.poll(() => a.project(), "without Escape it is there").not.toBe(before);
  }
});
test("#175 after Flip x the size can be typed", async ({ a }) => {
  await red(a);
  await a.press("Flip x");
  await a.write("size", "2");
  expect((await a.outline()).placements.at(-1).s.map(Math.abs)).toEqual([2, 2, 2]);
});
test("#180 numbers of My own can be typed", async ({ a }) => {
  await a.pick("Quality", "My own");
  await a.write("Points", "0.8");
  expect(await a.read("Points")).toBe("0.8");
});
test.describe("Found on the newest version", () => {
  test("#211 a row that is too long: the button is off and says the limit", async ({ a, page }) => {
    await red(a);
    const before = await a.project();
    for (const [many, why] of [
      ["10000000", "A row of 10000000 is too long: at most 10001"],
      ["2.5", "Say how many as a whole number"],
    ] as const) {
      await a.write("Row of", many);
      expect(await a.can("Make the row")).toBe(false);
      const button = page.getByRole("button", { name: "Make the row", exact: true }).first();
      expect(await button.evaluate((one) => one.outerHTML)).toContain(why);
    }
    await same(a, before);
  });
  test("#212 a size below 0 of a flipped thing is refused", async ({ a }) => {
    await red(a);
    await a.press("Flip x");
    const before = await a.project();
    await a.write("size", "-3");
    expect(await a.says()).toContain("it is flipped along some axes");
    await same(a, before);
  });
  test("#226 Escape takes back a number typed into Frame", async ({ a }) => {
    await a.write("Frame", "50", null);
    await a.keyInField("Escape");
    known(226);
    expect(await a.read("Frame")).toBe("0");
  });
  test("#224 the wheel does not go into a thing", async ({ a, look }) => {
    await red(a);
    await a.lookNearer(-40, [0.5, 0.7]);
    const near = await look("as near as it goes");
    known(224);
    picture.hasContent(near);
  });
  test("#217 the wheel has an end far away", async ({ a, look }) => {
    await red(a);
    const were = await look("before");
    await a.lookNearer(60);
    const is = await look("as far as it goes");
    picture.hasChanged(is, were);
    const orange = is.rgb.filter((v, i) => i % 3 === 0 && v - (is.rgb[i + 2] ?? 0) > 60).length;
    expect(orange, "the box is small, and still there").toBeGreaterThan(0);
  });
});

test("a step that was undone cannot be redone after another change", async ({ a, page }) => {
  await red(a);
  await a.write("x", "2");
  await a.undo();
  await a.write("y", "3");
  await expect(page.getByRole("button", { name: "Redo", exact: true }).first()).toBeDisabled();
});
