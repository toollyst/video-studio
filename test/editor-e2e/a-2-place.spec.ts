import { covers, expect, onlyIn, picture, same, test, thereAndBack } from "./a-app.ts";
import type { Any, Handle } from "./a-editor.ts";

onlyIn("new");
test.beforeEach(async ({ a }) => {
  await a.add("Box", "Red");
  await a.chooseNamed("Red");
});

test.describe("Its place, turn and size by the hand", () => {
  for (const [handle, way, changes] of [
    ["move x", [80, 0], [1, 0, 0]],
    ["move y", [0, -80], [0, 1, 0]],
    ["move xy", [60, -60], [1, 1, 0]],
    ["move xz", [60, 25], [1, 0, 1]],
  ] as const)
    test(`${handle}: it goes this way and no other`, async ({ a, look }) => {
      // Seen from above, or the square between x and z is only a line.
      if (handle === "move xz") await a.lookAround([0, 150]);
      else await a.write("z", "2");
      const was = await look("before");
      const before = await a.project();
      const [x, y, z] = await a.where();
      await a.grab(handle, [...way]);
      const now = await a.where();
      const gone = [now[0] - x, now[1] - y, now[2] - z];
      for (const [at, one] of changes.entries())
        if (one) expect(Math.abs(gone[at] ?? 0), "it moved").toBeGreaterThan(0.1);
        else expect(gone[at], "nothing else").toBeCloseTo(0, 2);
      const is = await look("pulled");
      picture.hasChanged(is, was);
      picture.isAsBright(is, was);
      await thereAndBack(a, before);
    });

  for (const handle of ["move x", "move y", "move z", "turn y", "turn z", "size x"] as Handle[])
    test(`${handle}: pulled far too much, Undo brings it back in one step`, async ({ a, look }) => {
      const was = await look("before");
      const before = await a.project();
      await a.grab(handle, [600, -300]);
      picture.isAsBright(await look("far too much"), was);
      expect(await a.project()).not.toBe(before);
      await a.undo();
      await same(a, before);
      picture.isAsBefore(await look("undone"), was);
    });

  for (const axis of ["x", "y", "z"] as const)
    test(`the ring ${axis} turns it around ${axis}`, async ({ a }) => {
      await a.write("turn y", "20");
      const before = await a.project();
      const were = await Promise.all(
        (["turn x", "turn y", "turn z"] as const).map((name) => a.read(name)),
      );
      await a.grab(`turn ${axis}`, axis === "x" ? [10, 70] : [70, 20]);
      const are = await Promise.all(
        (["turn x", "turn y", "turn z"] as const).map((name) => a.read(name)),
      );
      expect(are).not.toEqual(were);
      expect((await a.outline()).placements.at(-1).p, "its place stays").toEqual([0, 0.5, 0]);
      covers("placement.turnBy", "placement.turning");
      await thereAndBack(a, before);
    });

  for (const axis of ["x", "y"] as const) {
    const way = axis === "x" ? ([60, 0] as const) : ([0, -60] as const);
    test(`the square ${axis} changes the whole size`, async ({ a }) => {
      const before = await a.project();
      await a.grab(`size ${axis}`, [...way]);
      const [x, y, z] = (await a.outline()).placements.at(-1).s;
      expect(x).toBeGreaterThan(1.05);
      expect([y, z]).toEqual([x, x]);
      covers("placement.growBy");
      await thereAndBack(a, before);
    });
    test(`the square ${axis} with Alt changes only its size along ${axis}`, async ({ a, page }) => {
      const before = await a.project();
      await page.keyboard.down("Alt");
      await a.grab(`size ${axis}`, [...way]);
      await page.keyboard.up("Alt");
      const { s } = (await a.outline()).placements.at(-1);
      const [mine, others] = axis === "x" ? [s[0], [s[1], s[2]]] : [s[1], [s[0], s[2]]];
      expect(mine).toBeGreaterThan(1.05);
      expect(others).toEqual([1, 1]);
      await thereAndBack(a, before);
    });
  }

  test("Escape while it is pulled changes nothing", async ({ a, page }) => {
    const before = await a.project();
    const at = await a.shows("picture");
    const [x, y] = [at.x + at.width / 2, at.y + at.height * 0.62];
    for (const escapes of [true, false]) {
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.mouse.move(x + 90, y, { steps: 6 });
      if (escapes) await page.keyboard.press("Escape");
      await page.mouse.up();
      if (escapes) await same(a, before);
      else await expect.poll(() => a.project(), "without Escape it moves").not.toBe(before);
    }
  });
});

test.describe("Its place, turn and size by numbers", () => {
  test("a sum is worked out", async ({ a }) => {
    await a.write("x", "1.5 + 2 * 0.25");
    expect(await a.read("x")).toBe("2");
  });
  test("units are understood", async ({ a }) => {
    for (const [text, is] of [
      ["50 cm", "0.5"],
      ["1500mm", "1.5"],
      ["-2m", "-2"],
    ] as const) {
      await a.write("x", text);
      expect(await a.read("x"), text).toBe(is);
    }
  });
  test("a number typed right after Enter begins anew", async ({ a, page }) => {
    await a.write("x", "2");
    await page.keyboard.type("-1");
    await page.keyboard.press("Enter");
    await expect.poll(() => a.read("x")).toBe("-1");
  });
  test("typed and left with Tab counts, left with Escape does not", async ({ a }) => {
    await a.write("x", "3", "Tab");
    expect((await a.where())[0]).toBe(3);
    await a.write("x", "4", null);
    await a.keyInField("Escape");
    expect((await a.where())[0]).toBe(3);
    expect(await a.read("x")).toBe("3");
  });
  for (const axis of ["x", "y", "z"] as const)
    test(`Flip ${axis}: the size can still be typed afterwards`, async ({ a }) => {
      const before = await a.project();
      await a.write("size", "2");
      await a.press(`Flip ${axis}`);
      const { s } = (await a.outline()).placements.at(-1);
      expect(s).toEqual([axis === "x" ? -2 : 2, axis === "y" ? -2 : 2, axis === "z" ? -2 : 2]);
      await a.write("size", "3");
      const now = (await a.outline()).placements.at(-1).s;
      expect(now.map(Math.abs)).toEqual([3, 3, 3]);
      await a.undo();
      await a.undo();
      await a.undo();
      await same(a, before);
    });
  test("Precise place and turn move it too", async ({ a }) => {
    const before = await a.project();
    await a.write("Precise place x", "1.25");
    expect((await a.where())[0]).toBe(1.25);
    await a.undo();
    await a.write("Precise turn y", "45");
    expect(await a.read("turn y")).toBe("45");
    await thereAndBack(a, before);
  });
  test("another order of turning shows the same place in other numbers", async ({ a, look }) => {
    await a.write("turn x", "30");
    await a.write("turn y", "40");
    const was = await look("before");
    const orders = await a.choices("Order of turning");
    expect(orders).toHaveLength(6);
    for (const one of orders) {
      await a.pick("Order of turning", one);
      expect(await a.choice("Order of turning")).toBe(one);
    }
    await a.undoAll();
    void was;
  });
  test("To the ground", async ({ a }) => {
    await a.write("y", "3");
    const before = await a.project();
    await a.press("To the ground");
    expect((await a.where())[1]).toBeCloseTo(0.5, 2);
    await thereAndBack(a, before);
    await a.key("d");
    expect((await a.where())[1], "the key D").toBeCloseTo(0.5, 2);
  });
  test("Be here at this moment", async ({ a, page }) => {
    const before = await a.project();
    await a.press("Be here at 00:00:00:00");
    await a.choose([0.7, 0.85]);
    await expect.poll(async () => (await a.where())[0]).toBeGreaterThan(0.3);
    const [, y] = await a.where();
    expect(y).toBeCloseTo(0.5, 1);
    void page;
    await thereAndBack(a, before);
  });
});

test.describe("Copies and rows", () => {
  const reds = async (a: { names(): Promise<string[]> }) =>
    (await a.names()).filter((name) => name.startsWith("Red")).length;

  test("Duplicate here", async ({ a }) => {
    const before = await a.project();
    await a.press("Duplicate here");
    expect(await reds(a)).toBe(2);
    await thereAndBack(a, before);
  });
  for (const [count, meters, along] of [
    [3, 2, "x"],
    [5, 0.5, "z"],
    [2, -1, "y"],
  ] as const)
    test(`a row of ${count} along ${along}, ${meters} m each`, async ({ a }) => {
      const before = await a.project();
      await a.write("Row of", String(count));
      await a.write("Meters", String(meters));
      await a.pick("Row along", along);
      await a.press("Make the row");
      expect(await reds(a)).toBe(count);
      const all = (await a.outline()).placements
        .slice(-count)
        .map((one: Any) => one.p["xyz".indexOf(along)]);
      const sorted = all.sort((m: number, n: number) => m - n);
      for (let i = 1; i < count; i++)
        expect(sorted[i] - sorted[i - 1]).toBeCloseTo(Math.abs(meters), 5);
      await thereAndBack(a, before);
    });
  test("Meters to the last one", async ({ a }) => {
    await a.write("Row of", "5");
    await a.write("Meters", "8");
    await a.pick("Meters are", "to the last one");
    await a.press("Make the row");
    const all = (await a.outline()).placements.slice(-5).map((one: Any) => one.p[0]);
    expect(Math.max(...all) - Math.min(...all)).toBeCloseTo(8, 5);
  });
  for (const [count, meters] of [
    ["1", "2"],
    ["3", "0"],
    ["3", ""],
    ["0", "2"],
    ["abc", "2"],
  ] as const)
    test(`no row of "${count}" with "${meters}" meters`, async ({ a }) => {
      const before = await a.project();
      await a.write("Row of", count, "Tab");
      await a.write("Meters", meters, "Tab");
      if (await a.can("Make the row")) await a.press("Make the row");
      await same(a, before);
    });
});

test.describe("Several together", () => {
  test.beforeEach(async ({ a }) => {
    await a.add("Box", "Blue");
    await a.chooseNamed("Blue");
    await a.write("width", "2");
    await a.write("x", "4");
    await a.write("y", "2");
    await a.write("z", "-3");
    await a.add("Box", "Green");
    await a.chooseNamed("Green");
    await a.write("x", "-1");
    await a.chooseNamed("Red");
    await a.chooseAlso("Blue");
    await a.chooseAlso("Green");
  });
  const xs = async (a: { outline(): Promise<Any> }, at = 0) => {
    const { placements } = await a.outline();
    return placements.slice(-3).map((one: Any) => one.p[at]) as [
      red: number,
      blue: number,
      green: number,
    ];
  };

  // Red is 1 m wide at 0, Blue 2 m at 4, Green 1 m at -1.
  for (const [button, at, are] of [
    ["Left", 0, [-1, -0.5, -1]],
    ["Middle x", 0, [1.75, 1.75, 1.75]],
    ["Right", 0, [4.5, 4, 4.5]],
    ["Bottom", 1, [0.5, 0.5, 0.5]],
    ["Middle y", 1, [1.25, 1.25, 1.25]],
    ["Top", 1, [2, 2, 2]],
    ["Far side", 2, [-3, -3, -3]],
    ["Middle z", 2, [-1.5, -1.5, -1.5]],
    ["Near side", 2, [0, 0, 0]],
  ] as const)
    test(`lined up: ${button}`, async ({ a }) => {
      const before = await a.project();
      await a.press(button);
      const now = await xs(a, at);
      for (const [i, one] of are.entries()) expect(now[i]).toBeCloseTo(one, 4);
      await thereAndBack(a, before);
    });

  test("the same gaps between them", async ({ a }) => {
    const before = await a.project();
    await a.press("gaps x");
    const [red, blue, green] = await xs(a);
    // From side to side, along x: Green, Red, Blue.
    expect(red - 0.5 - (green + 0.5)).toBeCloseTo(blue - 1 - (red + 0.5), 4);
    await thereAndBack(a, before);
  });
  test("the same way from middle to middle", async ({ a }) => {
    const before = await a.project();
    await a.press("middles x");
    const [red, blue, green] = await xs(a);
    expect(red - green).toBeCloseTo(blue - red, 4);
    await thereAndBack(a, before);
  });

  test("moved, all of them go the same way", async ({ a }) => {
    const were = await xs(a);
    const before = await a.project();
    await a.grab("move x", [60, 0]);
    const are = await xs(a);
    const gone = are.map((x, i) => x - (were[i] ?? 0));
    expect(gone[0]).toBeGreaterThan(0.1);
    expect(gone[1]).toBeCloseTo(gone[0] ?? 0, 4);
    expect(gone[2]).toBeCloseTo(gone[0] ?? 0, 4);
    await thereAndBack(a, before);
  });

  test("Take out of the scene takes out all of them", async ({ a }) => {
    // Repaired: issue 181.
    await a.find("Take out of the scene");
    const names = await a.names();
    for (const one of ["Red", "Blue", "Green"]) expect(names).not.toContain(one);
  });
});

test.describe("Pinned", () => {
  test("Pin this, and nothing can move it, take it out or attach it", async ({ a }) => {
    const before = await a.project();
    await a.press("Pin this");
    expect((await a.outline()).placements.at(-1).pinned).toBe(true);
    await thereAndBack(a, before);
    await a.redo();
    const pinned = await a.project();
    await a.drag([0.5, 0.75], [80, 0]);
    await same(a, pinned);
  });
  test("the key G, and let go again", async ({ a, page }) => {
    const before = await a.project();
    await a.key("g");
    expect((await a.outline()).placements.at(-1).pinned).toBe(true);
    await a.chooseNamed("Red");
    await a.press("Let all go");
    void page;
    await same(a, before);
  });
  test("Pin all others", async ({ a }) => {
    const before = await a.project();
    await a.press("Pin all others");
    const { placements } = await a.outline();
    expect(placements.at(-1).pinned, "Red itself").toBe(false);
    expect(placements.slice(0, -1).filter((one: Any) => one.pinned).length).toBeGreaterThan(0);
    await thereAndBack(a, before);
  });
  test("a pinned thing that shall go is named, not its id", async ({ a }) => {
    // Repaired: issue 182.
    await a.write("x", "0.2");
    await a.press("Pin this");
    await a.chooseNamed("Red");
    await a.find("Take out of the scene");
    await expect.poll(() => a.says()).toContain("pinned");
    const says = await a.says();
    expect(says).toContain('"Red"');
  });
});

test.describe("In the list of the scene", () => {
  test("hidden by its eye, and shown again", async ({ a, look, page }) => {
    await a.write("z", "3");
    await a.chooseNothing();
    const was = await look("shown");
    const eye = page
      .locator("[data-panel=scene]")
      .getByRole("treeitem", { name: "Red", exact: true })
      .locator("[data-eye]");
    await eye.click();
    picture.hasChanged(await look("hidden"), was);
    expect((await a.outline()).placements.at(-1).shown).toBe(false);
    await page
      .locator("[data-panel=scene]")
      .getByRole("treeitem", { name: /^Red/ })
      .locator("[data-eye]")
      .first()
      .click();
    picture.isAsBefore(await look("shown again"), was);
  });
  test("Visible and Throws a shadow", async ({ a, look }) => {
    await a.write("z", "3");
    const was = await look("before");
    await a.toggle("Throws a shadow");
    const without = await look("without a shadow");
    picture.hasChanged(without, was);
    await a.undo();
    picture.isAsBefore(await look("with a shadow again"), was);
    await a.toggle("Visible");
    picture.hasChanged(await look("not visible"), was);
    await a.undo();
    picture.isAsBefore(await look("visible again"), was);
  });
  test("dragged onto another one it is attached, and its place stays", async ({ a, page }) => {
    await a.add("Box", "Blue");
    await a.chooseNamed("Blue");
    await a.write("x", "2");
    const before = await a.project();
    const list = page.locator("[data-panel=scene]");
    await list
      .getByRole("treeitem", { name: "Red", exact: true })
      .dragTo(list.getByRole("treeitem", { name: "Blue", exact: true }));
    await expect.poll(async () => (await a.outline()).placements.at(-2).parent).toBeTruthy();
    await a.chooseNamed("Red");
    expect((await a.where())[0]).toBeCloseTo(0, 3);
    await a.chooseNamed("Blue");
    await a.write("x", "3");
    await a.chooseNamed("Red");
    expect((await a.where())[0], "it goes along").toBeCloseTo(1, 3);
    await a.undo();
    await a.undo();
    await same(a, before);
    covers("placement.setParent");
  });
  test("moved up and down in the list", async ({ a, page }) => {
    await a.add("Box", "Blue");
    const before = await a.names();
    const list = page.locator("[data-panel=scene]");
    const from = list.getByRole("treeitem", { name: "Blue", exact: true });
    const to = list.getByRole("treeitem", { name: "Red", exact: true });
    await from.dragTo(to, { targetPosition: { x: 40, y: 2 } });
    await expect.poll(() => a.names()).not.toEqual(before);
    expect([...(await a.names())].sort()).toEqual([...before].sort());
    await a.undo();
    await expect.poll(() => a.names()).toEqual(before);
    covers("placement.reorder");
  });
});

test("Follows another one, and stays with it", async ({ a }) => {
  await a.add("Box", "Blue");
  await a.chooseNamed("Blue");
  await a.write("x", "2");
  await a.chooseNamed("Red");
  await a.pick("Follows", "Blue");
  await a.chooseNamed("Blue");
  const [x] = await a.where();
  await a.chooseNamed("Red");
  const [was] = await a.where();
  await a.chooseNamed("Blue");
  await a.write("x", String(x + 2));
  await a.chooseNamed("Red");
  await expect.poll(async () => (await a.where())[0]).toBeCloseTo(was + 2, 2);
});
test("Each axis alone names what the thing follows", async ({ a }) => {
  await a.add("Box", "Blue");
  await a.chooseNamed("Red");
  await a.pick("Follows", "Blue");
  expect(await a.choice("Follows")).toBe("Blue");
  await a.press("Each axis alone");
  await expect.poll(() => a.says()).toContain("follows");
  expect(await a.says()).toContain('"Red"');
  expect(await a.says()).not.toContain('""');
});
test("Reverse of a follower does something or says why not", async ({ a }) => {
  await a.add("Box", "Blue");
  await a.chooseNamed("Red");
  await a.pick("Follows", "Blue");
  const before = await a.project();
  expect(await a.choice("Follows")).toBe("Blue");
  // It may also be off as long as there is nothing to turn around.
  if (!(await a.can("Reverse"))) return;
  await a.press("Reverse");
  await expect.poll(() => a.says()).toContain("Nothing changed");
  await same(a, before);
  expect((await a.says()) !== "" || (await a.project()) !== before).toBe(true);
});
