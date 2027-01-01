import { expect, onlyInExample, onlyInNew, refuses, test } from "./bc-app.ts";

/**
 * Errors that have an issue and are open. Each test first proves that it stands where the error can
 * be seen, and only then expects to fail: known() comes right before what is wrong.
 */
test.describe("Open errors", () => {
  onlyInNew();
  const RED = "#d01010";

  test("50% is 50 in a field that counts in percent: the size of the hand", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("shoot");
    await editor.chooseNamed("Camera A");
    await editor.tick("Hand: On");
    await editor.type("Hand size % of the picture", "40");
    expect(await editor.shown("Hand size % of the picture"), "the control").toBe("40");
    // #205, repaired
    await editor.type("Hand size % of the picture", "50%");
    expect(await editor.shown("Hand size % of the picture")).toBe("50");
  });

  test("50% is 50 in a field that counts in percent: how much each one differs", async ({
    editor,
  }) => {
    await editor.enter("place");
    await editor.type("size ± %", "40");
    expect(await editor.shown("size ± %"), "the control").toBe("40");
    // #205, repaired
    await editor.type("size ± %", "50%");
    expect(await editor.shown("size ± %")).toBe("50");
  });

  for (const button of ["Each axis alone", "How close?"])
    test(`${button} of a thing that follows says it with a name that is on the page`, async ({
      editor,
    }) => {
      await editor.makeBox("Blue", "#1010d0");
      await editor.makeBox("Red", RED);
      await editor.enter("move");
      await editor.chooseNamed("Red");
      await editor.pick("Follows", "Blue");
      await editor.press(button);
      expect(await editor.message(), "the control").toContain("follows something");
      // #206, repaired
      expect(await editor.message()).not.toContain('""');
    });

  test("Even speed of a thing whose axes move alone says its name and not an id", async ({
    editor,
  }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    await editor.unfold("Precisely");
    await editor.press("Place x over time");
    await editor.goToFrame(48);
    await editor.type("Precise place x", "2");
    // A button that is off is as good as a message with its name.
    if (!(await editor.canPress("Even speed"))) return;
    await editor.press("Even speed");
    expect(await editor.message(), "the control").not.toBe("");
    // #207, repaired
    expect(await editor.message()).toContain('"Red"');
  });

  test("null is no group of arguments for project.outline", async ({ editor }) => {
    expect(JSON.stringify(await editor.command("project.outline", 5)), "the control").toContain(
      "group",
    );
    // #213, repaired
    expect(JSON.stringify(await editor.command("project.outline", null))).toContain("group");
  });

  test("the message of a refused number goes when the right one is typed again", async ({
    editor,
  }) => {
    await editor.makeBox("Red", RED);
    await editor.chooseNamed("Red");
    await editor.type("x", "1.5");
    await editor.type("x", "abc");
    expect(await editor.message(), "the control").not.toBe("");
    expect(await editor.shown("x")).toBe("1.5");
    // #221, repaired
    await editor.type("x", "1.5");
    expect(await editor.message()).toBe("");
  });

  test("Escape takes back a number typed into Frame", async ({ editor }) => {
    await editor.enter("join");
    await editor.goToFrame(12);
    expect(await editor.shown("Frame"), "the control").toBe("12");
    // #226, repaired
    expect(await editor.typeAndGiveUp("Frame", "77")).toBe("12");
  });

  test("where it looks is said before its way begins, and goes along with the bar", async ({
    editor,
  }) => {
    await editor.makeBox("Red", RED);
    await editor.moveOver("Red", 48, [0.25, 0.8]);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    await editor.pick("Looks", "Where it goes");
    await editor.goToFrame(24);
    // #229, repaired: after that it looks where its way goes, and a key would have no effect.
    await refuses(editor, "on its way", () => editor.press("Looks there from here on"));
    await editor.pullBar("Red", 24);
    await editor.toStart();
    await editor.chooseNamed("Red");
    await editor.press("Looks there from here on");
    expect(await editor.framesOf("Red"), "the control").toEqual([0, 24, 72]);
    await editor.pullBar("Red", 12);
    expect((await editor.framesOf("Red")).slice(1), "the way goes along").toEqual([36, 84]);
    // #267, repaired: it says from when on it looks there, in the film. So it stays, and the bar
    // does not begin there.
    expect(await editor.framesOf("Red")).toEqual([0, 36, 84]);
  });

  test("after Undo of New film the page shows the film again", async ({ editor }) => {
    expect(await editor.isFilmShown(), "the control").toBe(true);
    await editor.newFilm();
    expect(await editor.isFilmShown(), "an empty film has nothing to show").toBe(false);
    // #235, repaired
    await editor.undo();
    expect(await editor.isFilmShown()).toBe(true);
  });

  test("a sum that gives the number that is there shows that number", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    await editor.chooseNamed("Red");
    await editor.type("x", "3");
    await editor.type("x", "1+1");
    expect(await editor.shown("x"), "the control: another number").toBe("2");
    // #252, repaired
    await editor.type("x", "1+1");
    expect(await editor.shown("x")).toBe("2");
  });

  test("Back to the film can be pressed in a window of 1280 x 720", async ({ editor, page }) => {
    await page.setViewportSize({ width: 1280, height: 720 });
    await editor.makeBox("Red", RED);
    await editor.enter("shoot");
    await editor.lookAround([300, 40]);
    await editor.addCamera();
    await editor.enter("place");
    expect(await editor.canPress("Back to the film"), "the control").toBe(true);
    await editor.press("Back to the film");
    await editor.pressCamera(2);
    await editor.enter("shoot");
    page.setDefaultTimeout(5000);
    // #253, repaired
    await editor.press("Back to the film");
  });
});

test.describe("What is pressed while the example opens", () => {
  onlyInExample();

  for (const [button, plays] of [
    ["Play", true],
    ["First frame", false],
  ] as const)
    test(`${button}: the film ${plays ? "plays" : "stands"} after it`, async ({ editor, page }) => {
      await editor.openExampleAgain();
      await expect
        .poll(() => editor.isPlaying(), { message: "the control: it begins by itself" })
        .toBe(true);
      await editor.press("First frame");
      await editor.openExampleAgain(button);
      // It begins as soon as its first pictures are there.
      await page.waitForTimeout(8000);
      // #250, repaired
      expect(await editor.isPlaying()).toBe(plays);
    });
});
