import type { Page } from "@playwright/test";
import { covers, expect, known, onlyIn, picture, same, test, thereAndBack } from "./a-app.ts";
import type { EditorA } from "./a-editor.ts";

onlyIn("new");

test.describe("All commands", () => {
  test("shown and hidden, one is chosen, written and done, and undone", async ({ a, page }) => {
    const before = await a.project();
    await a.press("All commands");
    const all = page.locator("[data-panel=all]");
    await all.locator("select").first().selectOption("project.rename");
    await all.locator("textarea").first().fill('{"name":"Another"}');
    await all.locator('[data-do="all.do"]').click();
    await expect(page.locator("[data-panel=top]").getByRole("status").first()).toHaveText(
      "Another",
    );
    await thereAndBack(a, before);
    await a.press("All commands");
    await expect(all.locator("textarea")).toHaveCount(0);
  });
  for (const args of ["5", "true", "null", "[1]", '"a"', "{", ""])
    test(`arguments that are ${args || "nothing"} change nothing and are refused`, async ({
      a,
      page,
    }) => {
      await a.make("Box", "Red");
      const before = await a.project();
      await a.press("All commands");
      const all = page.locator("[data-panel=all]");
      await all.locator("select").first().selectOption("history.undo");
      await all.locator("textarea").first().fill(args);
      await all.locator('[data-do="all.do"]').click();
      await page.waitForTimeout(500);
      if (args !== "") await same(a, before);
    });
});

test.describe("What a program asks", () => {
  test("amounts as somebody types them", async ({ a }) => {
    for (const [text, as, is] of [
      ["3.2+0.5", "length", 3.7],
      ["50cm", "length", 0.5],
      ["(1+2)/4", "number", 0.75],
      ["50km/h", "speed", 13.8889],
      ["90\u00b0", "angle", 90],
    ] as const) {
      const answer = JSON.stringify(await a.ask("amount.read", { text, as }));
      const numbers = [...answer.matchAll(/-?\d+(\.\d+)?/g)].map(([x]) => Number(x));
      expect(
        numbers.some((x) => Math.abs(x - is) < 0.001),
        `${text}: ${answer}`,
      ).toBe(true);
    }
    covers("amount.read");
  });
  test("a color in another space and back is the same color", async ({ a }) => {
    const red = { space: "srgb", v: [0.8, 0.2, 0.1] };
    const there = await a.ask("color.convert", { color: red, to: "acescg" });
    const color = there.color ?? there;
    const back = await a.ask("color.convert", { color, to: "srgb" });
    for (const [i, x] of (back.color ?? back).v.entries())
      expect(x).toBeCloseTo(red.v[i] as number, 3);
    covers("color.convert");
  });
  test("what a film shows: its frames, its shots, when a moment is seen", async ({ a }) => {
    const { films, shots, scenes } = await a.outline();
    const film = films[0].id;
    const S = 705600000;
    expect(JSON.stringify(await a.ask("film.frames", { film }))).toMatch(/240/);
    expect(JSON.stringify(await a.ask("film.at", { film, T: S }))).toContain(shots[0].id);
    expect(
      JSON.stringify(await a.ask("film.where", { film, scene: scenes[0].id, moments: [S] })),
    ).toMatch(/705600000|24/);
    expect(JSON.stringify(await a.ask("film.framesAt", { film, at: 0, moments: [S] }))).toMatch(
      /24/,
    );
    expect(await a.ask("film.sounds", { film })).toBeTruthy();
    expect(JSON.stringify(await a.ask("scene.end", { scene: scenes[0].id }))).toMatch(/\d+/);
    covers("film.frames", "film.at", "film.where", "film.framesAt", "film.sounds", "scene.end");
  });
  test("where something would land, stand or snap", async ({ a }) => {
    await a.add("Box", "Red");
    const { films, entities, placements } = await a.outline();
    const film = films[0].id;
    const at = { film, n: 0, point: [0.5, 0.9], aspect: 16 / 9 };
    const red = placements.at(-1).id;
    expect(
      JSON.stringify(await a.ask("view.landing", { ...at, entity: entities.at(-1).id })),
    ).toMatch(/\d/);
    expect(JSON.stringify(await a.ask("view.step", { ...at, placement: red }))).toMatch(/\d/);
    expect(JSON.stringify(await a.ask("view.pick", { ...at, point: [0.5, 0.72] }))).toContain(red);
    expect(
      JSON.stringify(
        await a.ask("view.plan", {
          scene: placements[0].scene,
          placements: [red],
          t: 0,
          aspect: 1,
        }),
      ),
    ).toMatch(/\d/);
    covers("view.landing", "view.step", "view.pick", "view.plan");
  });
  test("view.chooseAt takes no point outside of the picture", async ({ a }) => {
    expect(await a.ask("view.chooseAt", { point: [3, 3] })).toMatch(
      /goes from \(0, 0\) to \(1, 1\)/,
    );
    expect(await a.chosen()).toEqual([]);
  });
  test("view.pick says what would be seen beside the picture", async ({ a }) => {
    // Issue 199: a hand may go on out there.
    const { films } = await a.outline();
    const { hits } = await a.ask("view.pick", {
      film: films[0].id,
      n: 0,
      point: [2, 0.8],
      aspect: 1.7778,
    });
    expect(hits).toHaveLength(1);
  });
  test("entity.mesh with a part that is not there says so", async ({ a }) => {
    // Repaired: issue 196.
    await a.make("Box", "Red");
    const { entities } = await a.outline();
    expect(
      JSON.stringify(await a.ask("entity.mesh", { entity: entities.at(-1).id, part: "none" })),
    ).toMatch(/has no part/);
    // Of a box that is there it says what it is made of.
    const is = JSON.stringify(
      await a.ask("entity.mesh", { entity: entities.at(-1).id, part: "main" }),
    );
    expect(is).not.toMatch(/has no part/);
    expect(is.length).toBeGreaterThan(20);
    covers("entity.mesh");
  });
  test("material.values of a material that is not there says so", async ({ a }) => {
    // Repaired: issue 197.
    await a.make("Box", "Red");
    const { entities } = await a.outline();
    expect(
      JSON.stringify(
        await a.ask("material.values", { entity: entities.at(-1).id, material: "none" }),
      ),
    ).toMatch(/is not known/);
  });
  test("what is written about surfaces and not seen yet", async ({ a }) => {
    await a.add("Box", "Red");
    await a.chooseNamed("Red");
    expect(JSON.stringify(await a.ask("material.notDrawn"))).not.toContain("fuzz_weight");
    await a.write("fuzz_weight", "1");
    expect(JSON.stringify(await a.ask("material.notDrawn"))).toContain("fuzz_weight");
    covers("material.notDrawn");
  });
});

test.describe("Defaults", () => {
  /** Opens the panel, and the group that is asked for by its head. */
  const open = async (a: EditorA, page: Page, group: string) => {
    await a.press("Defaults");
    const panel = page.locator("[data-panel=defaults]");
    for (const path of group.split("/").map((_, i, all) => all.slice(0, i + 1).join("/")))
      await panel.locator(`details[data-default="${path}"] > summary`).click();
    return panel;
  };
  const LENSES = "editor/lenses";
  const lenses = async (a: EditorA) => {
    await a.chooseNamed("Camera A");
    return (await a.choices("A usual one")).filter((name) => /^\d/.test(name));
  };
  for (const back of ["editor/lenses as at first", "All as at first"])
    test(`other lenses are offered at once, and "${back}" brings the old ones`, async ({
      a,
      page,
    }) => {
      const project = await a.project();
      const first = await lenses(a);
      expect(first).toContain("35 mm");
      const panel = await open(a, page, "editor");
      const field = panel.getByLabel(LENSES, { exact: true });
      const reset = panel.getByRole("button", { name: back, exact: true });
      const canReset = async () => (await reset.count()) > 0 && (await reset.isEnabled());
      expect(await canReset(), "nothing to bring back yet").toBe(false);
      await field.fill("[24, 40, 60]");
      await field.press("Enter");
      await expect.poll(() => lenses(a)).toEqual(["24 mm", "40 mm", "60 mm"]);
      const all = (await a.ask("defaults.list")).all;
      expect(all.editor.lenses).toEqual([24, 40, 60]);
      covers("defaults.list");
      await reset.click();
      await expect.poll(() => lenses(a)).toEqual(first);
      expect(await canReset()).toBe(false);
      await same(a, project, "defaults are not in the project");
    });
  for (const wrong of ["[[[", '"wide"', "[-5]"])
    test(`${wrong} as lenses is refused with a reason`, async ({ a, page }) => {
      const first = await lenses(a);
      const panel = await open(a, page, "editor");
      const field = panel.getByLabel(LENSES, { exact: true });
      await field.fill(wrong);
      await field.press("Enter");
      await expect(panel.getByRole("alert")).not.toBeEmpty();
      expect(await lenses(a)).toEqual(first);
    });
  test("one more sensor can be chosen, until it is deleted", async ({ a, page }) => {
    await a.chooseNamed("Camera A");
    const first = await a.choices("Sensor");
    const panel = await open(a, page, "editor/sensors");
    await panel.getByLabel("Name of one more in editor/sensors", { exact: true }).fill("Mine");
    await panel.getByRole("button", { name: /^Add it like Full frame$/ }).click();
    await expect.poll(async () => (await a.choices("Sensor")).join()).toContain("Mine");
    await panel.getByRole("button", { name: "Delete Mine", exact: true }).click();
    await expect.poll(() => a.choices("Sensor")).toEqual(first);
  });
  test("downloaded, they can be opened again", async ({ a, page }) => {
    // Repaired: issue 183.
    await a.press("Defaults");
    const panel = page.locator("[data-panel=defaults]");
    const download = page.waitForEvent("download");
    await panel.locator('[data-do="defaults.download"]').first().click();
    const file = await (await download).path();
    const asks = page.waitForEvent("filechooser");
    await panel.locator('[data-do="defaults.open"]').first().click();
    await (await asks).setFiles({
      name: "defaults.zip",
      mimeType: "application/zip",
      buffer: (await import("node:fs")).readFileSync(file),
    });
    await page.waitForTimeout(1500);
    expect(await a.says()).toBe("");
  });
});

test.describe("Find and Help", () => {
  test("Ctrl+K finds by words and does it; Escape closes it", async ({ a, page }) => {
    await page.keyboard.press("Control+k");
    const box = page.getByRole("combobox", { name: "What to do" });
    await expect(box).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(box).toHaveCount(0);
    await a.find("Make a film");
    await a.answer("Second");
    await expect.poll(() => a.choices("Film")).toEqual(["Film", "Second"]);
  });
  test("F1 over a button says what it does, and Escape closes it", async ({ page, a }) => {
    void a;
    await page.getByRole("button", { name: "Snap", exact: true }).first().hover();
    await page.keyboard.press("F1");
    const help = page.locator("[data-panel=help]");
    await expect(help).toContainText("Close");
    await page.keyboard.press("Escape");
    await expect(help).toHaveCount(0);
    covers("help.show");
  });
});

test.describe("The film itself", () => {
  test("New film: empty, chosen from the list, and undone", async ({ a, look }) => {
    const before = await a.project();
    const was = await look("the first film");
    await a.press("New film");
    expect(await a.choices("Film")).toHaveLength(2);
    await a.pick("Film", 0);
    picture.isAsBefore(await look("the first film again"), was);
    await a.undo();
    await same(a, before);
  });
  test("every size and every ratio of the lists", async ({ a, look }) => {
    const before = await a.project();
    for (const list of ["Size", "Aspect"])
      for (const one of await a.choices(list)) {
        await a.pick(list, one);
        const { size } = (await a.outline()).films[0];
        const { width, height } = await a.shows("picture");
        expect(width / height, `${list} ${one}`).toBeCloseTo(size[0] / size[1], 1);
      }
    picture.hasContent(await look("the last one"));
    await a.undoAll();
    await same(a, before);
  });
  test("after Undo of New film the film is on screen again", async ({ a }) => {
    expect(await a.choice("Show")).toBe("Film");
    await a.press("New film");
    await a.undo();
    expect(await a.choices("Film")).toHaveLength(1);
    known(235);
    expect(await a.choice("Show")).toBe("Film");
  });
  for (const no of ["abc", "0", "1000", "-1", ""])
    test(`Ratio of the sides: "${no}" is refused and says why`, async ({ a, page }) => {
      const before = await a.project();
      await a.write("Ratio of the sides", no);
      expect(await a.read("Ratio of the sides")).toBe("16:9");
      if (no) await expect(page.locator("[data-panel=timeline]")).toContainText(/is no ratio/);
      await same(a, before);
    });
  test("Width and Height typed", async ({ a }) => {
    const before = await a.project();
    await a.write("Width", "640");
    expect((await a.outline()).films[0].size[0]).toBe(640);
    await thereAndBack(a, before);
    await a.write("Height", "0");
    expect(await a.says()).not.toBe("");
    await same(a, before);
  });
  test("Width takes a sum", async ({ a }) => {
    expect(await a.read("Width")).toBe("1920");
    await a.write("Width", "1280/2");
    // Closed until the whole page is worked over, not repaired.
    known(48);
    expect(await a.read("Width")).toBe("640");
  });
  test("a button is found by the words that are on it", async ({ a, page }) => {
    await page.keyboard.press("Control+k");
    const box = page.getByRole("combobox", { name: "What to do" });
    await box.fill("Make a film");
    await expect(page.getByRole("option").first()).toBeVisible();
    await box.fill("New film");
    known(241);
    await expect(page.getByRole("option").first()).toBeVisible();
    void a;
  });
  test("Frames per second: the same moments, another number of frames", async ({ a }) => {
    const before = await a.project();
    for (const rate of await a.choices("Frames per second")) {
      await a.pick("Frames per second", rate);
      const [n, d] = (await a.outline()).films[0].fps;
      expect(n / d).toBeCloseTo(Number.parseFloat(rate), 2);
    }
    await a.undoAll();
    await same(a, before);
  });
  test("Start: the first frame has this timecode", async ({ a }) => {
    const before = await a.project();
    await a.write("Start", "01:00:00:00");
    await a.toStart();
    expect(await a.read("Timecode")).toBe("01:00:00:00");
    await thereAndBack(a, before);
  });
  test("The last shot gets longer by itself, or not", async ({ a }) => {
    const before = await a.project();
    await a.toggle("The last shot gets longer by itself");
    await thereAndBack(a, before);
  });

  for (const [field, low, high] of [
    ["Brightness", "-2", "2"],
    ["Contrast", "0.5", "1.8"],
    ["Temperature", "3000", "12000"],
    ["Tint", "-80", "80"],
  ] as const)
    test(`Color: ${field}`, async ({ a, look }) => {
      await a.add("Box", "Red");
      await a.goTo("color" as "place");
      const before = await a.project();
      const was = await look("before");
      await a.write(field, low);
      const less = await look(low);
      picture.hasChanged(less, was);
      await a.write(field, high);
      picture.hasChanged(await look(high), less);
      await a.undo();
      await a.undo();
      await same(a, before);
      picture.isAsBefore(await look("undone"), was);
    });
  test("Color: the other ways to the screen, and the box for strong colors", async ({
    a,
    look,
  }) => {
    await a.goTo("color" as "place");
    const before = await a.project();
    const was = await look("before");
    await a.pick("Color transform", "AgX");
    picture.hasChanged(await look("AgX"), was);
    await a.pick("Color transform", "As it is");
    picture.hasContent(await look("As it is"));
    await a.undo();
    await a.undo();
    await a.toggle("Pull in colors that are too strong");
    await thereAndBack(a, before);
  });
});

test.describe("History", () => {
  test("every step in the list can be gone back to, and forward again", async ({ a, page }) => {
    await a.add("Box", "Red");
    await a.chooseNamed("Red");
    await a.write("x", "1");
    await a.write("x", "2");
    const last = await a.project();
    const rows = page.locator('[data-panel=scene] [data-do="history.goTo"]');
    await rows.first().click();
    await expect.poll(() => a.names()).not.toContain("Red");
    await rows.last().click();
    await same(a, last);
  });
  test("Ctrl+Alt+Z takes back the last step of what is chosen, and not that of others", async ({
    a,
  }) => {
    await a.add("Box", "Red");
    await a.add("Box", "Blue");
    await a.chooseNamed("Red");
    await a.write("x", "1");
    await a.chooseNamed("Blue");
    await a.write("x", "4");
    await a.chooseNamed("Red");
    await a.key("Control+Alt+z");
    await expect.poll(() => a.read("x")).toBe("0");
    await a.chooseNamed("Blue");
    expect(await a.read("x"), "Blue stays").toBe("4");
    covers("history.undoThis");
  });
});
