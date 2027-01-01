// The timeline in a window of its own can do what it can in the page, by mouse and by key.
import type { Page } from "@playwright/test";
import { expect, onlyInNew, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";
import { TodayFilm } from "./bc-today.ts";

/** The same hands, in the other window. */
async function timelineThere(editor: FilmEditor, page: Page): Promise<FilmEditor> {
  const coming = page.context().waitForEvent("page");
  await editor.second("timeline");
  return new TodayFilm(await coming);
}
const lengths = async (editor: FilmEditor) => (await editor.shots()).map(({ frames }) => frames);

test.describe("The timeline in a second window", () => {
  onlyInNew();
  test.describe.configure({ timeout: 240_000 });

  test("the keys go through the film", async ({ editor, page }) => {
    await editor.change(1, "length", "48f");
    const there = await timelineThere(editor, page);
    for (const [key, frame] of [
      ["ArrowRight", 1],
      ["ArrowRight", 2],
      ["ArrowLeft", 1],
      ["End", 47],
      ["Home", 0],
    ] as const) {
      await there.key(key);
      await expect.poll(() => there.frame(), key).toBe(frame);
    }
  });

  test("Space plays the film, and stops it where it is", async ({ editor, page }) => {
    const there = await timelineThere(editor, page);
    await there.key(" ");
    expect(await there.isPlaying()).toBe(true);
    await expect.poll(() => there.frame(), { timeout: 30_000 }).toBeGreaterThan(20);
    await there.key(" ");
    expect(await there.isPlaying()).toBe(false);
    const is = await there.frame();
    await page.waitForTimeout(1000);
    expect(await there.frame(), "it stands").toBe(is);
    expect(is).toBeGreaterThan(20);
  });

  test("M makes a marker, and its flag can be pulled, taken back and deleted", async ({
    editor,
    page,
  }) => {
    await editor.change(1, "length", "96f");
    const was = await editor.project();
    const there = await timelineThere(editor, page);
    await there.goToFrame(24);
    await there.key("m");
    expect(await there.flags()).toEqual(["Marker 1"]);
    const made = await editor.project();
    expect(made).not.toBe(was);
    await there.pullFlag("Marker 1", 24);
    const pulled = await editor.project();
    expect(pulled, "the pull").not.toBe(made);
    await there.key("Control+z");
    expect(await editor.project(), "Ctrl+Z").toBe(made);
    await there.key("Control+Shift+z");
    expect(await editor.project(), "Ctrl+Shift+Z").toBe(pulled);
    await there.pressFlag("Marker 1");
    await there.key("Delete");
    expect(await there.flags()).toEqual([]);
  });

  test("a shot is cut and taken out there, and after a reload the page has the same film", async ({
    editor,
    page,
  }) => {
    await editor.change(1, "length", "96f");
    const there = await timelineThere(editor, page);
    await there.goToFrame(30);
    await there.cutHere();
    expect(await lengths(there)).toEqual([30, 66]);
    await there.goToFrame(50);
    await there.cutHere();
    expect(await lengths(there)).toEqual([30, 20, 46]);
    await there.chooseShot(2);
    await there.key("Delete");
    expect(await lengths(there)).toEqual([30, 46]);
    await editor.comeBack();
    await editor.enter("join");
    expect(await lengths(editor)).toEqual([30, 46]);
  });
});
