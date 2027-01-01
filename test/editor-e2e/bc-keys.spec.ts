import { covers, expect, film, onlyInNew, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";

const RED = "#d01010";
async function red(editor: FilmEditor) {
  await editor.makeBox("Red", RED);
  await editor.enter("move");
  await editor.chooseNamed("Red");
}

/** Every key, what it does, and that it is a letter in a field. */
test.describe("Keys", () => {
  onlyInNew();
  test.describe.configure({ timeout: 150_000 });

  test("P draws a way: Backspace takes the last place back, Enter ends it", async ({ editor }) => {
    covers("motion.drawPath", "path.to", "path.back", "path.finish");
    await red(editor);
    const was = await editor.project();
    await editor.key("p");
    await editor.choose([0.4, 0.3]);
    await editor.choose([0.6, 0.3]);
    await editor.choose([0.3, 0.6]);
    await editor.key("Backspace");
    await editor.key("Enter");
    expect(await editor.project()).not.toBe(was);
    await editor.chooseNamed("Red");
    expect(await editor.isSaid("Even speed")).toBe(true);
    expect(
      (await editor.keysOf("Red")).length,
      "where it stood and two more",
    ).toBeGreaterThanOrEqual(2);
    await editor.undoAll();
  });

  test("Escape gives a way up", async ({ editor }) => {
    covers("path.cancel");
    await red(editor);
    const was = await editor.project();
    await editor.key("p");
    await editor.choose([0.4, 0.3]);
    await editor.choose([0.6, 0.3]);
    await editor.key("Escape");
    expect(await editor.project()).toBe(was);
  });

  test("Shift+P: be here at this moment", async ({ editor, look }) => {
    covers("motion.setPointAt");
    await red(editor);
    await editor.goToFrame(48);
    const before = film.redIsAt(await look("before")).x;
    await editor.key("Shift+P");
    await editor.choose([0.2, 0.8]);
    expect(film.redIsAt(await look("after")).x).toBeLessThan(before - 0.15);
  });

  test("Ctrl and an arrow go to the points of what is chosen", async ({ editor }) => {
    covers("play.toPoint");
    await red(editor);
    await editor.moveOver("Red", 30, [0.3, 0.8]);
    await editor.moveOver("Red", 70, [0.2, 0.7]);
    await editor.chooseNamed("Red");
    await editor.toStart();
    await editor.key("Control+ArrowRight");
    expect(await editor.frame()).toBe(30);
    await editor.key("Control+ArrowRight");
    expect(await editor.frame()).toBe(70);
    await editor.key("Control+ArrowLeft");
    expect(await editor.frame()).toBe(30);
  });

  test("Delete takes a chosen point away and not the thing", async ({ editor }) => {
    covers("motion.deletePoints");
    await red(editor);
    await editor.moveOver("Red", 48, [0.3, 0.8]);
    await editor.chooseNamed("Red");
    await editor.press("Choose point 2");
    const was = await editor.project();
    await editor.key("Delete");
    expect(await editor.project()).not.toBe(was);
    expect(await editor.things()).toContain("Red");
    await editor.undo();
    expect(await editor.project()).toBe(was);
  });

  test("Ctrl+Z, Ctrl+Shift+Z and Ctrl+Alt+Z", async ({ editor }) => {
    covers("history.undo", "history.redo", "history.undoThis");
    await red(editor);
    await editor.putAt("Red", "x", "1");
    await editor.putAt("Red", "y", "2");
    await editor.key("Control+z");
    expect((await editor.where("Red")).y).toBe(0.5);
    await editor.key("Control+Shift+z");
    expect((await editor.where("Red")).y).toBe(2);
    await editor.key("Control+Alt+z");
    expect(await editor.where("Red")).toMatchObject({ x: 1, y: 0.5 });
  });

  test("in a field all of them write, and Ctrl+Z belongs to the field", async ({ editor }) => {
    const was = await editor.project();
    await editor.typeWithoutEnter(1, "name", "jkl io p PG gdfcvbn 129 [] ");
    expect(await editor.frame()).toBe(0);
    expect(await editor.isPlaying()).toBe(false);
    expect(await editor.part()).toBeUndefined();
    expect((await editor.about(1)).name.trim()).toBe("jkl io p PG gdfcvbn 129 []");
    await editor.undo();
    expect(await editor.project()).toBe(was);
  });
});

test.describe("Edges between the panels", () => {
  onlyInNew();
  for (const edge of ["left", "right", "bottom"] as const)
    test(`the ${edge} edge pulled makes a panel larger, and far too much leaves the picture`, async ({
      editor,
    }) => {
      const was = await editor.shows("picture");
      await editor.dragEdge(edge, 80);
      const is = await editor.shows("picture");
      // The picture keeps its sides, so with less room beside it it stands somewhere else first.
      const size = edge === "bottom" ? "height" : "x";
      expect(is[size], `${was[size]} became ${is[size]}`).not.toBe(was[size]);
      await editor.dragEdge(edge, 3000);
      const far = await editor.shows("picture");
      expect(far.width).toBeGreaterThan(100);
      expect(far.height).toBeGreaterThan(60);
      expect(await editor.canUndo()).toBe(false);
    });
});
