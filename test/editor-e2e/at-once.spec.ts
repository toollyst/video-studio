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
    // This goes when the issue is closed.
    if (is !== moment) known(288);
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
    // This goes when the issue is closed.
    if (is !== wanted) known(289);
    expect(is).toBe(wanted);
  });
});
