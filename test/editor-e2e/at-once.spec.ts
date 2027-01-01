// What somebody does right after something else counts as much as what was done before. These go
// wrong only now and then, so each test tries until it does, or is good often enough.
import { TodayAtOnce } from "./at-once-today.ts";
import { expect, known, onlyInNew, test } from "./bc-app.ts";

test.describe("One thing right after another", () => {
  onlyInNew();
  test.describe.configure({ timeout: 400_000 });

  test("the moment that was typed stays when one looks around at once", async ({
    editor,
    page,
  }) => {
    const hand = new TodayAtOnce(page);
    await editor.makeBox("Red", "#d01010");
    await editor.chooseNothing();
    const moment = "00:00:02:12";
    let is = moment;
    for (let i = 0; i < 30 && is === moment; i++) {
      await editor.toStart();
      await hand.goAndLook(moment);
      await page.waitForTimeout(1500);
      is = await editor.time();
      expect(await editor.isSaid("Free view"), "the control: it looks around").toBe(true);
      await editor.press("Back");
    }
    // #288, repaired.
    expect(is).toBe(moment);
  });

  test("a name that is typed right after a folder was chosen is kept", async ({ editor, page }) => {
    const hand = new TodayAtOnce(page);
    let [is, wanted] = ["", ""];
    for (let i = 0; i < 15 && is === wanted; i++) {
      // A project that is in a folder stays there, and another folder opens another one.
      if (i > 0) await editor.press("New: 3D");
      await page.waitForTimeout(1500);
      await editor.makeBox("Red", "#d01010");
      await hand.chooseProp();
      wanted = `After${i}`;
      await editor.standInFolder(`folder${i}`);
      await hand.folderAndName(wanted);
      await page.waitForTimeout(2500);
      is = await hand.nameInList();
      expect(await hand.nameInField(), "the field says the same").toBe(is);
    }
    // #289, repaired.
    expect(is).toBe(wanted);
  });

  for (const enter of [true, false])
    test(`a layer that is made right after a number${enter ? "" : " without Enter"} has a name of its own`, async ({
      editor,
      page,
    }) => {
      await page.setViewportSize({ width: 1600, height: 1000 });
      const hand = new TodayAtOnce(page);
      let is = ["Layer 2", "Layer 1"];
      for (let i = 0; i < 8 && is[0] === "Layer 2"; i++) {
        if (i > 0) await editor.newProject();
        await editor.enter("shoot");
        await editor.chooseNamed("Camera A");
        expect(await editor.layers(), "the control: it has none").toEqual([]);
        await hand.typeAndPress("Arm length m", "1", "New layer", enter);
        await page.waitForTimeout(2500);
        is = await editor.layers();
      }
      // The list grows while the button is held, so that the button is not under the mouse any more.
      if (!enter && is.length === 1) known(314);
      expect(is).toEqual(["Layer 2", "Layer 1"]);
    });

  for (const how of ["M", "+ Marker"])
    test(`two markers made quickly with ${how} have two names`, async ({ editor, page }) => {
      const hand = new TodayAtOnce(page);
      for (let i = 0; i < 6; i++) {
        await editor.goToFrame(10 * i + 5);
        // Not into the field of the frame.
        await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
        if (how === "M") for (let n = 0; n < 2; n++) await page.keyboard.press("m");
        else await hand.twice(how);
        await page.waitForTimeout(1000);
      }
      const names = (await editor.markers()).map(({ name }) => name);
      expect(names, "both are made").toHaveLength(12);
      if (new Set(names).size < 12) known(300);
      expect(new Set(names).size, names.join()).toBe(12);
    });

  test("two films made quickly have two names", async ({ editor, page }) => {
    const hand = new TodayAtOnce(page);
    for (let i = 0; i < 5; i++) {
      await hand.twice("New film");
      await page.waitForTimeout(1500);
    }
    // A double press may also be taken as one.
    const names = await editor.films();
    expect(names.length, names.join()).toBeGreaterThan(5);
    if (new Set(names).size < names.length) known(301);
    expect(new Set(names).size, names.join()).toBe(names.length);
  });

  test("two shots made quickly come one after the other", async ({ editor, page }) => {
    const hand = new TodayAtOnce(page);
    for (let i = 0; i < 4; i++) {
      await hand.twice("+ Shot");
      await page.waitForTimeout(1500);
    }
    const numbers = (await editor.shots()).map(({ number }) => number);
    expect(numbers.length, numbers.join()).toBeGreaterThan(4);
    // A number between two others is one that was put between two shots.
    const between = numbers.filter((number) => !number.endsWith("0"));
    if (between.length) known(302);
    expect(between, numbers.join()).toEqual([]);
  });
});
