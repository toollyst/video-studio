import { covers, expect, known, onlyIn, picture, same, test, thereAndBack } from "./a-app.ts";
import type { Any } from "./a-editor.ts";

onlyIn("new");

const KINDS = [
  ["Person", "person"],
  ["Vehicle", "vehicle"],
  ["Background", "background"],
  ["Prop", "prop"],
  ["Lamp", "light"],
  ["Spotlight", "light"],
  ["Sun", "light"],
  ["Camera", "camera"],
  ["Box", "prop"],
  ["Ball", "prop"],
  ["Cylinder", "prop"],
  ["Cone", "prop"],
  ["Plane", "prop"],
  ["Capsule", "prop"],
  ["Stairs", "prop"],
  ["Ramp", "prop"],
  ["Empty", "prop"],
  ["Point", "point"],
] as const;

test.describe("Making things", () => {
  for (const [kind, group] of KINDS)
    test(`${kind}: made with a name, put in the scene, undone and done again`, async ({
      a,
      look,
    }) => {
      const was = await look("before");
      const before = await a.project();
      await a.make(kind, "First");
      expect(await a.made()).toContain(`First (${group})`);
      expect(await a.names(), "it is only made, and not in the scene").not.toContain("First");
      const made = await a.project();
      await a.add(kind, "Second");
      expect(await a.names()).toContain(kind === "Camera" ? "Second (camera)" : "Second");
      picture.isAsBright(await look("in the scene"), was);
      await a.undo();
      await a.undo();
      await same(a, made);
      await a.undo();
      await same(a, before);
      await a.redo();
      await same(a, made);
    });

  for (const [what, name] of [
    ["another alphabet", "\u00c9t\u00e9 \u65e5\u672c \u0416"],
    ["signs", "a/b <i> & 'x'"],
    ["a long text", "long ".repeat(30).trim()],
  ] as const)
    test(`a name with ${what} stays as it was typed`, async ({ a }) => {
      await a.make("Box", name);
      expect((await a.made()).some((one) => one.startsWith(name))).toBe(true);
    });

  test("without a name it gets one, and the next one another", async ({ a }) => {
    const were = (await a.made()).length;
    await a.make("Box", "");
    await a.make("Box", "");
    const are = await a.made();
    expect(are).toHaveLength(were + 2);
    expect(new Set(are).size, "no name twice").toBe(are.length);
  });

  test("a refused name is still there to be corrected", async ({ a }) => {
    const letters = "x".repeat(201);
    await a.press("+ Make");
    await a.press("Box");
    await a.write("Name of the new one", letters, null);
    expect(await a.read("Name of the new one")).toBe(letters);
    await a.keyInField("Enter");
    await expect.poll(() => a.says()).toContain("201 letters");
    // Closed until the whole page is worked over, not repaired.
    known(194);
    expect(await a.read("Name of the new one")).toBe(letters);
  });

  test('what is made right after "New: 3D" is not lost', async ({ a, page }) => {
    const old = page.getByText("Traveller", { exact: true }).first();
    await a.press("Open the example");
    await expect(old).toBeVisible();
    // As fast as a hand that knows the way.
    await page.getByRole("button", { name: "New: 3D", exact: true }).click();
    await page.getByRole("button", { name: "+ Make", exact: true }).click();
    const library = page.locator("[data-panel=library]");
    await library.getByRole("button", { name: "Box", exact: true }).click();
    await page.keyboard.type("Red");
    const wasOld = await old.isVisible();
    await page.keyboard.press("Enter");
    await expect(old).toBeHidden({ timeout: 30_000 });
    await expect.poll(async () => (await a.made()).join()).toContain("Floor");
    test.skip(!wasOld, "the new project was there before the name was typed");
    known(220);
    await expect.poll(async () => (await a.made()).join()).toContain("Red (prop)");
  });
});

test.describe("The library", () => {
  test.beforeEach(async ({ a }) => a.add("Box", "Red"));

  test("one entity stands in the scene twice, and a change goes to both", async ({ a }) => {
    await a.putIn("Red");
    await expect
      .poll(async () => (await a.names()).filter((name) => name === "Red"))
      .toHaveLength(2);
    await a.chooseNamed("Red");
    await a.write("width", "2");
    const { entities, placements } = await a.outline();
    const red = entities.filter(({ name }: { name: string }) => name === "Red");
    expect(red).toHaveLength(1);
    expect(placements.filter((one: Any) => one.entity === red[0].id)).toHaveLength(2);
    expect(red[0].parts[0].body.size[0]).toBe(2);
  });

  test("Duplicate makes one of its own", async ({ a }) => {
    const was = await a.project();
    await a.chooseMade("Red");
    await a.press("Duplicate");
    expect(await a.made()).toContain("Red 2 (prop)");
    await thereAndBack(a, was);
  });

  test("Delete asks first, and Keep it keeps it", async ({ a }) => {
    const was = await a.project();
    await a.chooseMade("Red");
    await a.press("Delete");
    expect(await a.can("Delete it")).toBe(true);
    await a.press("Keep it");
    await same(a, was);
  });

  test("Delete takes it out of the scene too", async ({ a }) => {
    const was = await a.project();
    await a.chooseMade("Red");
    await a.press("Delete");
    await a.press("Delete it");
    expect(await a.names()).not.toContain("Red");
    expect((await a.made()).join()).not.toContain("Red");
    await thereAndBack(a, was);
  });

  test("the question about a pinned thing says that it is pinned", async ({ a, page }) => {
    // Repaired: issue 200.
    await a.chooseNamed("Red");
    await a.press("Pin this");
    await a.chooseMade("Red");
    await a.press("Delete");
    expect(await page.locator("[data-panel=library]").innerText()).toMatch(/pinned/i);
  });

  test("Take in hand: the next press in the picture puts it there", async ({ a }) => {
    const before = (await a.names()).length;
    await a.chooseMade("Red");
    await a.press("Take in hand");
    await a.choose([0.7, 0.8]);
    await expect.poll(async () => (await a.names()).length).toBe(before + 1);
    const [x, y] = await a.where();
    expect(x, "right of the middle").toBeGreaterThan(0.5);
    expect(y, "it stands on the floor").toBeCloseTo(0.5, 1);
  });

  test("Take in hand: Escape lets it go", async ({ a }) => {
    const was = await a.project();
    await a.chooseMade("Red");
    await a.press("Take in hand");
    await a.key("Escape");
    await a.choose([0.3, 0.8]);
    await same(a, was);
    // The same press without Escape does put it there.
    await a.chooseMade("Red");
    await a.press("Take in hand");
    await a.choose([0.3, 0.8]);
    await expect.poll(() => a.project()).not.toBe(was);
  });

  test("dragged out of the library into the picture", async ({ a, page }) => {
    const count = (await a.names()).length;
    const from = page.locator("[data-panel=library]").getByRole("button", { name: "Red (prop)" });
    const to = await a.shows("picture");
    await from.dragTo(page.locator("[data-panel=view] canvas").first(), {
      targetPosition: { x: to.width * 0.3, y: to.height * 0.85 },
    });
    await expect.poll(async () => (await a.names()).length).toBe(count + 1);
    covers("view.landing");
  });

  test("Each one differs: put in again, it has another turn and size", async ({ a }) => {
    await a.write("turn \u00b1 \u00b0", "90");
    await a.write("size \u00b1 %", "50");
    // Only what a hand puts there differs, not what the button does.
    for (const x of [0.3, 0.5, 0.7]) {
      await a.chooseMade("Red");
      await a.press("Take in hand");
      await a.choose([x, 0.8]);
    }
    const { placements } = await a.outline();
    const sizes = placements.slice(-3).map((one: Any) => one.s[0]);
    const turns = placements.slice(-3).map((one: Any) => one.turn.e[1]);
    expect(new Set(sizes).size, `sizes ${sizes}`).toBe(3);
    expect(new Set(turns).size, `turns ${turns}`).toBe(3);
    for (const size of sizes) expect(Math.abs(size - 1)).toBeLessThanOrEqual(0.5);
  });

  test("size ± takes 50%", async ({ a }) => {
    await a.write("size \u00b1 %", "20");
    expect(await a.read("size \u00b1 %")).toBe("20");
    await a.write("size \u00b1 %", "50%");
    await a.keyInField("Tab");
    expect(await a.read("size \u00b1 %")).toBe("50");
  });
});

test.describe("What a thing is", () => {
  test.beforeEach(async ({ a }) => {
    await a.add("Box", "Red");
    await a.chooseNamed("Red");
  });

  test("another name", async ({ a }) => {
    const was = await a.project();
    await a.write("Name", "Blue");
    expect(await a.names()).toContain("Blue");
    await thereAndBack(a, was);
  });
  for (const [what, name] of [
    ["empty", ""],
    ["only spaces", "   "],
    ["unseen characters", "\u200b\u200b"],
  ] as const)
    test(`a name that is ${what} is refused`, async ({ a }) => {
      const was = await a.project();
      await a.write("Name", name);
      expect(await a.says()).not.toBe("");
      await same(a, was);
      expect(await a.names()).toContain("Red");
    });

  test("every category can be chosen, and the list shows its group", async ({ a, page }) => {
    const was = await a.project();
    for (const name of await a.choices("Category")) {
      await a.pick("Category", name);
      expect(await a.choice("Category")).toBe(name);
      const about = (await a.outline()).entities.at(-1);
      expect(about.category.toLowerCase()).toBe(name.toLowerCase());
    }
    void page;
    while ((await a.project()) !== was && (await a.canUndo())) await a.undo();
    await same(a, was);
  });

  test("where it came from is kept", async ({ a }) => {
    for (const [field, text] of [
      ["Made by", "Somebody"],
      ["License", "CC0"],
      ["Address", "https://example.org/a"],
    ] as const) {
      await a.write(field, text);
      await expect.poll(() => a.read(field)).toBe(text);
    }
    await a.pick("Made with AI?", "Partly");
    await a.reload();
    await a.chooseNamed("Red");
    expect(await a.read("Made by")).toBe("Somebody");
    expect(await a.read("License")).toBe("CC0");
    expect(await a.read("Address")).toBe("https://example.org/a");
    expect(await a.choice("Made with AI?")).toBe("Partly");
  });
});
