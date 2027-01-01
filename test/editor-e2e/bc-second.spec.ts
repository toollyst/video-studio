import { expect, film, onlyInNew, test } from "./bc-app.ts";

test.describe("A second window", () => {
  onlyInNew();
  test.describe.configure({ timeout: 200_000 });

  test("the timeline there and the page are one film", async ({ editor }) => {
    const other = await editor.second("timeline");
    expect(await other.has("timeline")).toBe(true);
    await other.goToFrame(50);
    await other.addShot();
    await other.close();
    expect(await editor.shots()).toHaveLength(2);
    await editor.undo();
    expect(await editor.shots()).toHaveLength(1);
  });

  test("Ctrl+Z works in it", async ({ editor }) => {
    const other = await editor.second("timeline");
    const was = await editor.project();
    await other.addShot();
    expect(await editor.project()).not.toBe(was);
    await other.undo();
    expect(await editor.project()).toBe(was);
    await other.close();
  });

  test("the picture there, and back in the page after closing it", async ({ editor, look }) => {
    await editor.makeBox("Red", "#d01010");
    await editor.enter("join");
    const before = await look("in the page");
    const other = await editor.second("picture");
    expect(await other.has("picture")).toBe(true);
    await other.close();
    film.isSame(await look("in the page again"), before);
  });

  test("the library there puts something into the scene", async ({ editor }) => {
    await editor.makeBox("Red", "#d01010");
    await editor.enter("place");
    const other = await editor.second("library");
    expect(await other.has("library")).toBe(true);
    const was = await editor.things();
    await other.press("Put in the scene");
    await other.close();
    expect((await editor.things()).length).toBe(was.length + 1);
  });

  test("closing the page closes the second window too", async ({ editor }) => {
    const other = await editor.second("timeline");
    await editor.comeBack();
    expect(await other.isOpen()).toBe(false);
  });
});
