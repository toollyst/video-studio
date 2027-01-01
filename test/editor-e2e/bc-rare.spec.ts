import { expect, film, onlyInNew, test } from "./bc-app.ts";
import { unzip } from "./bc-files.ts";

const RED = "#d01010";

/** What goes wrong seldom, and must not cost anybody any work. */
test.describe("When something goes wrong", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });

  test("the engine stops again and again: Restart brings everything back", async ({ page }) => {
    // The console says that it crashed, so the fixture that forbids this cannot be used.
    const { TodayFilm } = await import("./bc-today");
    const editor = new TodayFilm(page);
    await editor.open("new");
    await editor.makeBox("Red", RED);
    const was = await editor.project();
    await editor.waitUntilSaved();
    for (let i = 0; i < 8 && !(await editor.canRestart()); i++) await editor.crash();
    expect(await editor.canRestart()).toBe(true);
    await editor.press("Restart");
    await expect.poll(() => editor.canRestart(), { timeout: 30_000 }).toBe(false);
    expect(await editor.project()).toBe(was);
    await editor.undoAll();
    expect(await editor.things()).not.toContain("Red");
  });

  test("the part for videos cannot be fetched: it says so, Try again and Retry work", async ({
    page,
  }) => {
    const { TodayFilm } = await import("./bc-today");
    const editor = new TodayFilm(page);
    await editor.open("new");
    await editor.change(1, "length", "3f");
    await editor.exportSize("720p");
    await editor.waitUntilSaved();
    await editor.comeBack();
    const back = await editor.cutOffVideos();
    await editor.beginExport("video");
    await expect.poll(() => editor.message(), { timeout: 60_000 }).not.toBe("");
    await editor.openJobList();
    expect(await editor.countOf("Retry"), "Retry").toBeGreaterThan(0);
    const pictures = await editor.saveBy("Download the pictures");
    expect(unzip(pictures)).toHaveLength(3);
    // That was the same one tried again as pictures, so another one has to fail.
    await editor.beginExport("video");
    await editor.openJobList();
    await expect.poll(() => editor.countOf("Retry"), { timeout: 60_000 }).toBeGreaterThan(0);
    await back();
    if (await editor.countOf("Try again")) await editor.press("Try again");
    const video = await editor.saveBy("Retry");
    expect(video.name).toMatch(/\.mp4$|\.webm$/);
  });

  test("a project whose file is broken says so in the list, and can be downloaded as it is", async ({
    page,
  }) => {
    const { TodayFilm } = await import("./bc-today");
    const editor = new TodayFilm(page);
    await editor.open("new");
    await editor.makeBox("Broken", RED);
    await editor.waitUntilSaved();
    const id = await editor.idInBrowser();
    await editor.newProject();
    await editor.damage(id);
    await editor.comeBack();
    // Its name is in the file that is damaged.
    expect(await editor.aboutProject("Cannot be opened")).toContain("it is damaged");
    const rest = await editor.saveBy("Download it as it is");
    expect(rest.bytes.length).toBeGreaterThan(100);
  });

  test("a shot whose length in the file is below 0 is named, and can be put right", async ({
    page,
  }) => {
    const { TodayFilm } = await import("./bc-today");
    const editor = new TodayFilm(page);
    await editor.open("new");
    await editor.makeBox("Red", RED);
    const files = unzip(await editor.download());
    const broken = files.map(({ name, bytes }) =>
      /shots\.jsonl$/.test(name)
        ? { name, bytes: Buffer.from(bytes.toString().replace(/"length":\d+/, '"length":-5')) }
        : { name, bytes },
    );
    await editor.openFolder(broken);
    expect(await editor.isSaid("Problems (")).toBe(true);
    const [first = ""] = await editor.problems();
    expect(first).toContain('the shot "001-0010"');
    expect(first).toContain("has the length");
    await editor.openProblem(1);
    expect(await editor.isSaid("All fields of 001-0010")).toBe(true);
    // Five seconds, in the unit of the file.
    await editor.type("length", `${5 * 705_600_000}`);
    await expect.poll(() => editor.problems()).toEqual([]);
    expect((await editor.shots()).map((shot) => shot.frames)).toEqual([120]);
  });
});

test.describe("Two tabs with one project", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });

  test("the second one shows it, and Edit here takes it over", async ({ editor, context }) => {
    await editor.makeBox("Red", RED);
    await editor.waitUntilSaved();
    const { TodayFilm } = await import("./bc-today");
    const other = new TodayFilm(await context.newPage());
    await other.comeTo();
    expect(await other.isSaid("Being edited in another tab")).toBe(true);
    expect(await other.things()).toContain("Red");
    await other.press("Edit here");
    await expect
      .poll(() => editor.isSaid("Being edited in another tab"), { timeout: 20_000 })
      .toBe(true);
    await other.makeBox("Blue", "#1010d0");
    await expect.poll(() => editor.things(), { timeout: 20_000 }).toContain("Blue");
  });

  for (const button of ["Follow the other tab", "Keep mine as a new project"])
    test(`what was done in a tab that hung: ${button}`, async ({ editor, context }) => {
      await editor.makeBox("Red", RED);
      await editor.waitUntilSaved();
      const name = await editor.name();
      const { TodayFilm } = await import("./bc-today.ts");
      const other = new TodayFilm(await context.newPage());
      await other.comeTo();
      await editor.hangs(12_000);
      await editor.makeBox("Late", "#d0d010");
      await other.press("Edit here");
      await expect.poll(() => editor.isSaid("Another tab took"), { timeout: 30_000 }).toBe(true);
      expect(await editor.things(), "it is still here").toContain("Late");
      expect(await other.things(), "and not there").not.toContain("Late");
      await editor.press(button);
      if (button.startsWith("Keep")) {
        await expect.poll(() => editor.isSaid("Another tab took"), { timeout: 20_000 }).toBe(false);
        expect(await editor.things()).toContain("Late");
        await editor.makeBox("More", "#10d010");
        expect(await other.things()).not.toContain("More");
      } else {
        await expect.poll(() => editor.things(), { timeout: 20_000 }).not.toContain("Late");
        expect(await editor.name()).toBe(name);
        await other.makeBox("Blue", "#1010d0");
        await expect.poll(() => editor.things(), { timeout: 20_000 }).toContain("Blue");
      }
    });
});

test.describe("A folder on the computer", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });

  test("it saves there, offers the folder after coming back, and opens it again", async ({
    editor,
  }) => {
    // The real window for choosing one cannot be used by a test: a folder of the browser stands for it.
    await editor.makeBox("Red", RED);
    await editor.standInFolder("one");
    await editor.press("Open a folder");
    await expect.poll(() => editor.savedIn(), { timeout: 20_000 }).toBe("one");
    await editor.makeBox("Blue", "#1010d0");
    await editor.waitUntilSaved();
    await editor.comeBack();
    await editor.press("Open it again");
    await expect.poll(() => editor.savedIn(), { timeout: 20_000 }).toBe("one");
    await expect.poll(() => editor.things()).toEqual(expect.arrayContaining(["Red", "Blue"]));
  });

  test("the folder is gone: Keep it in this browser saves everything here", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    await editor.standInFolder("two");
    await editor.press("Open a folder");
    await expect.poll(() => editor.savedIn(), { timeout: 20_000 }).toBe("two");
    await editor.takeFolderAway("two");
    await editor.makeBox("Blue", "#1010d0");
    await expect.poll(() => editor.isSaid("Could not save"), { timeout: 20_000 }).toBe(true);
    await editor.press("Keep it in this browser");
    await editor.waitUntilSaved();
    await editor.comeBack();
    expect(await editor.things()).toEqual(expect.arrayContaining(["Red", "Blue"]));
  });

  test("closing the window for choosing a folder changes nothing", async ({ editor }) => {
    await editor.standInFolder();
    const was = await editor.project();
    await editor.press("Open a folder");
    expect(await editor.project()).toBe(was);
    expect(await editor.savedIn()).toBe("");
  });
});

test.describe("A project of an older way", () => {
  onlyInNew();
  test.describe.configure({ timeout: 200_000 });

  test("Use the new way says what moves, Leave it leaves it, and Change does it", async ({
    editor,
    look,
  }) => {
    await editor.makeBox("Red", RED);
    await editor.moveOver("Red", 48, [0.2, 0.8]);
    await editor.command("project.setCalc", { name: "facing", to: 2 });
    const old = await editor.project();
    await editor.goToFrame(24);
    const before = await look("the old way");
    await editor.unfold("Inside the project");
    await editor.unfold("Ways of calculating");
    await editor.pressBeginning("Use the new way");
    await expect.poll(() => editor.isSaid("move")).toBe(true);
    await editor.press("Leave it");
    expect(await editor.project()).toBe(old);
    await editor.pressBeginning("Use the new way");
    await editor.press("Change");
    expect(await editor.project()).not.toBe(old);
    await editor.undo();
    expect(await editor.project()).toBe(old);
    film.isSame(await look("the old way again"), before);
  });
});
