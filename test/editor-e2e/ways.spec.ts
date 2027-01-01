// A film keeps the way in which its colors, light, shadows and skies are calculated, and one shot
// can have another way than the rest. So far there is one way of each.
import type { Any } from "./a-editor.ts";
import { covers, expect, film, onlyInNew, test } from "./bc-app.ts";
import type { File, FilmEditor } from "./bc-editor.ts";
import { unzip } from "./bc-files.ts";
import { TodayWays } from "./ways-today.ts";

const WAYS = { color: "Colors", light: "Light", shadow: "Shadows", sky: "Skies" };
type Way = keyof typeof WAYS;

/** Closes the panel again, because a long answer leaves the picture no room. */
async function command(editor: FilmEditor, name: string, args: object = {}) {
  const answer = (await editor.command(name, args)) as Any;
  await editor.press("All commands");
  return answer;
}

/** A film of three shots, and their ids. */
async function three(editor: FilmEditor) {
  await editor.makeBox("Red", "#d01010");
  await editor.goToFrame(40);
  await editor.cutHere();
  await editor.goToFrame(80);
  await editor.cutHere();
  const { shots } = await command(editor, "project.outline");
  return (shots as { id: string }[]).map(({ id }) => id);
}
const keep = (editor: FilmEditor, shot: string | undefined, name: Way, to?: number) =>
  command(editor, "shot.setCalc", { shot, name, ...(to && { to }) });
async function own(editor: FilmEditor, name: Way) {
  const { ways } = await command(editor, "project.calc");
  return ways.find((one: Any) => one.name === name).shots.map(({ shot }: Any) => shot);
}
async function unfold(editor: FilmEditor) {
  await editor.unfold("Inside the project");
  await editor.unfold("Ways of calculating");
}
/** The same project with other words in its first file. */
const withWords = (files: File[], change: (is: Any) => void) =>
  files.map((file) => {
    if (!file.name.endsWith("project.json")) return file;
    const is = JSON.parse(file.bytes.toString());
    change(is);
    return { name: file.name, bytes: Buffer.from(JSON.stringify(is)) };
  });

test.describe("Ways of calculating pictures", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });

  test("a shot keeps its own way through everything", async ({ editor, page, look }) => {
    covers("shot.setCalc");
    const ways = new TodayWays(page);
    const [first, second] = await three(editor);
    await editor.goToFrame(60);
    const before = await look("the second shot");
    const was = await editor.project();
    for (const name of Object.keys(WAYS) as Way[])
      expect(await keep(editor, second, name, 1), name).toContain("Done: 1");
    await keep(editor, first, "light", 1);
    const is = await editor.project();
    expect(is).not.toBe(was);
    film.isSame(await look("with a way of its own"), before);

    await unfold(editor);
    const number = (await editor.shots())[1]?.number ?? "?";
    for (const title of Object.values(WAYS))
      expect(await ways.says(title), title).toMatch(
        new RegExp(`On their own: .*${number} \\(1\\)`),
      );

    for (let i = 0; i < 5; i++) await editor.undo();
    expect(await editor.project(), "undo").toBe(was);
    for (let i = 0; i < 5; i++) await editor.redo();
    expect(await editor.project(), "redo").toBe(is);

    await editor.openFolder(unzip(await editor.download()));
    expect(await own(editor, "light"), "after it was saved and opened").toHaveLength(2);
    expect(await own(editor, "sky")).toEqual([second]);

    await editor.double(2);
    expect(await own(editor, "sky"), "a copy has it too").toHaveLength(2);
    await editor.goToFrame(60);
    await editor.cutHere();
    expect(await own(editor, "sky"), "both halves have it").toHaveLength(3);
  });

  test("every shot is shown before and after", async ({ editor, page }) => {
    const ways = new TodayWays(page);
    const [first, second] = await three(editor);
    await keep(editor, first, "light", 1);
    await keep(editor, second, "light", 1);
    await unfold(editor);
    await ways.lookAtEveryShot("Light");
    await expect.poll(ways.count, { timeout: 60_000 }).toContain("3 of 3 shots looked at");
    const all = await ways.listed();
    expect(all.map(({ percent }) => percent)).toEqual([0, 0]);
    const [now, then] = await ways.pictures();
    expect(now?.equals(then ?? Buffer.alloc(0)), "the same way makes the same picture").toBe(true);

    await ways.asTheProject();
    await expect.poll(() => own(editor, "light")).toEqual([second]);
    await expect.poll(async () => (await ways.listed()).length).toBe(1);
    await editor.undo();
    await expect.poll(() => own(editor, "light")).toHaveLength(2);
  });

  test("a shot that looks the same is not one that changes", async ({ editor, page }) => {
    const ways = new TodayWays(page);
    const [first] = await three(editor);
    await keep(editor, first, "light", 1);
    await unfold(editor);
    await ways.lookAtEveryShot("Light");
    await expect.poll(ways.count, { timeout: 60_000 }).toContain("3 of 3 shots looked at");
    // #303, repaired
    expect(await ways.count()).toContain(" 0 of them change");
  });

  test("how different a shot would be, and what is no way", async ({ editor }) => {
    covers("shot.compareCalc");
    const [first] = await three(editor);
    const was = await editor.project();
    for (const name of Object.keys(WAYS)) {
      const is = await command(editor, "shot.compareCalc", { shot: first, name, to: 1 });
      expect(is, name).toMatchObject({ is: 1, own: false, far: 0, waits: false });
      expect(
        is.frames.map(({ n }: Any) => n),
        "its first frame, the one in the middle and its last one",
      ).toEqual([0, 20, 39]);
      for (const to of [0, 2, -1]) {
        for (const one of ["shot.compareCalc", "shot.setCalc"])
          expect(await command(editor, one, { shot: first, name, to }), one).toContain("not known");
        expect(await command(editor, "project.setCalc", { name, to })).toContain("not known");
      }
    }
    // What moves things counts for all of the project.
    expect(await command(editor, "shot.setCalc", { shot: first, name: "path", to: 1 })).toContain(
      "cannot be",
    );
    expect(await editor.project()).toBe(was);
  });

  test("a project from before gets the first way, and looks the same", async ({ editor, look }) => {
    await three(editor);
    await editor.goToFrame(60);
    const before = await look("as it was");
    const old = withWords(unzip(await editor.download()), (is) => {
      is.format = "project/4";
      for (const name of Object.keys(WAYS)) delete is.calc[name];
    });
    await editor.openFolder(old);
    await editor.goToFrame(60);
    film.isSame(await look("opened"), before);
    const { ways } = await command(editor, "project.calc");
    for (const name of Object.keys(WAYS))
      expect(ways.find((one: Any) => one.name === name)).toMatchObject({ is: 1, shots: [] });
    await editor.putAt("Red", "x", "1");
    expect(await editor.canUndo(), "it can be worked on").toBe(true);
  });

  test("a way that is not known yet can be looked at, and not changed", async ({
    editor,
    page,
  }) => {
    const ways = new TodayWays(page);
    await three(editor);
    expect(await ways.whyReadOnly(), "the control").toBe("");
    const later = withWords(unzip(await editor.download()), (is) => {
      is.calc.light = 7;
    });
    await editor.openFolder(later);
    await expect.poll(ways.whyReadOnly).toContain('"light" 7');
    const was = await editor.project();
    await editor.putAt("Red", "x", "1");
    await expect.poll(() => editor.message()).toContain('"light" 7');
    expect(await editor.project()).toBe(was);
    // #304, repaired
    expect(await ways.whyReadOnly(), "light moves nothing").not.toContain("positions");
  });
});
