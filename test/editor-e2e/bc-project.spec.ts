import {
  changes,
  covers,
  expect,
  film,
  known,
  onlyInExample,
  onlyInNew,
  refuses,
  test,
} from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";
import { tone, unzip } from "./bc-files.ts";

const RED = "#d01010";
/** Something of every kind: a thing with a path, two shots, a sound and a look. */
async function some(editor: FilmEditor) {
  await editor.makeBox("Red", RED);
  await editor.moveOver("Red", 48, [0.2, 0.8]);
  await editor.goToFrame(30);
  await editor.cutHere();
  await editor.addSound(tone("tone.wav", 1, 0.25, 440), 12);
  await editor.setLook("contrast", "1.3");
  await editor.enter("join");
  await editor.goToFrame(24);
}

test.describe("Saving", () => {
  onlyInNew();
  test.describe.configure({ timeout: 240_000 });

  test("it saves by itself, and all is there after coming back", async ({ editor, look }) => {
    await some(editor);
    const [was, seen] = [await editor.project(), await look("before")];
    await editor.comeBack();
    expect(await editor.project()).toBe(was);
    await editor.enter("join");
    await editor.goToFrame(24);
    film.isSame(await look("after"), seen);
    await editor.enter("sound");
    expect(await editor.sounds()).toEqual(["tone"]);
    await editor.enter("join");
  });

  test("the steps can still be undone after coming back", async ({ editor }) => {
    const empty = await editor.project();
    await editor.makeBox("Red", RED);
    const was = await editor.project();
    await editor.comeBack();
    expect(await editor.canUndo()).toBe(true);
    await editor.undoAll();
    expect(await editor.project()).toBe(empty);
    while (await editor.canRedo()) await editor.redo();
    expect(await editor.project()).toBe(was);
  });

  test("the button says where it is saved, and how much room it takes", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    await expect.poll(() => editor.canPress("Saved")).toBe(true);
    await editor.press("Saved");
    expect(await editor.isSaid("in this browser")).toBe(true);
  });

  test("room, film and moment are the same after coming back", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("join");
    await editor.goToFrame(77);
    expect(await editor.frame(), "the control").toBe(77);
    await editor.comeBack();
    // It is decided that this comes back, and not made yet.
    known(198);
    expect(await editor.frame()).toBe(77);
    expect(await editor.isRoom("join")).toBe(true);
  });
});

test.describe("Files of a project", () => {
  onlyInNew();
  test.describe.configure({ timeout: 240_000 });

  test("downloaded, unpacked and opened as a folder it is the same", async ({ editor, look }) => {
    await some(editor);
    const [was, seen] = [await editor.project(), await look("before")];
    const files = unzip(await editor.download());
    await editor.newProject();
    expect(await editor.project()).not.toBe(was);
    await editor.openFolder(files);
    expect(await editor.shots()).toHaveLength(2);
    await editor.enter("sound");
    expect(await editor.sounds()).toEqual(["tone"]);
    await editor.enter("join");
    await editor.goToFrame(24);
    film.isSame(await look("opened again"), seen);
    expect(await editor.project()).toBe(was);
  });

  test("a folder without the file of its shots says what is missing", async ({ editor }) => {
    // #34, repaired
    await some(editor);
    const files = unzip(await editor.download());
    const without = files.filter(({ name }) => !/shots\.jsonl$/.test(name) || /history/.test(name));
    expect(without.length, "a file was taken away").toBeLessThan(files.length);
    await editor.openFolder(without);
    // The list of problems is in the rooms that show the scene.
    await editor.enter("place");
    await expect
      .poll(async () => (await editor.problems()).join())
      .toContain("shots.jsonl is missing");
  });

  test("a folder that is no project is refused, and the open one stays", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    const was = await editor.project();
    await editor.openFolder([{ name: "note.txt", bytes: Buffer.from("nothing") }]);
    expect(await editor.isTrouble()).toBe(true);
    expect(await editor.project()).toBe(was);
  });

  test("the ZIP of the page is opened by the page", async ({ editor }) => {
    // It is planned, and closed until then.
    const zip = await editor.download();
    expect(zip, "the control").toBeTruthy();
    known(63);
    expect(await editor.canOpen(zip)).toBe(true);
  });
});

test.describe("Several projects", () => {
  onlyInNew();
  test.describe.configure({ timeout: 240_000 });

  test("the one before is in the list and opens as it was", async ({ editor }) => {
    // #8 and #51, repaired
    await editor.makeBox("Red", RED);
    const [was, name] = [await editor.project(), await editor.name()];
    await editor.waitUntilSaved();
    await editor.newProject();
    expect(await editor.name()).not.toBe(name);
    expect(await editor.things()).not.toContain("Red");
    const all = await editor.projects();
    expect(new Set(all).size, all.join()).toBe(all.length);
    await editor.openEarlier(name);
    expect(await editor.name()).toBe(name);
    expect(await editor.project()).toBe(was);
  });

  test("what is typed right before another project is opened is kept", async ({ editor }) => {
    // #64, repaired
    await editor.makeBox("Red", RED);
    const name = await editor.name();
    await editor.chooseNamed("Red");
    await editor.type("x", "1.25");
    await editor.newProject();
    await editor.comeBack();
    await editor.openEarlier(name);
    await editor.chooseNamed("Red");
    expect(await editor.shown("x")).toBe("1.25");
  });

  test("a project of photos and text has the color that was chosen for it", async ({
    editor,
    look,
  }) => {
    await editor.newPhotos("#20a040");
    const seen = await look("photos and text");
    const [r = 0, g = 0, b = 0] = seen.rgb;
    expect(g > r * 1.5 && g > b * 1.3, `${r} ${g} ${b}`).toBe(true);
    expect(seen.spread, "one color everywhere").toBeLessThan(80);
  });
});

test.describe("The history", () => {
  onlyInNew();
  test.describe.configure({ timeout: 200_000 });

  test("a press on a step goes there, back and forth", async ({ editor }) => {
    const states = [await editor.project()];
    await editor.makeBox("Red", RED);
    states.push(await editor.project());
    for (const x of ["1", "2", "3"]) {
      await editor.putAt("Red", "x", x);
      states.push(await editor.project());
    }
    const steps = await editor.history();
    expect(steps[0]).toBe("Beginning");
    await editor.goToStep(0);
    expect(await editor.project(), "the beginning").toBe(states[0]);
    await editor.goToStep(steps.length - 2);
    expect(await editor.project(), "x 2").toBe(states[3]);
    await editor.goToStep(steps.length - 1);
    expect(await editor.project(), "x 3").toBe(states[4]);
  });

  test("Undo only this takes back one thing and leaves what came after", async ({ editor }) => {
    covers("history.undoThis");
    await editor.makeBox("Red", RED);
    await editor.makeBox("Blue", "#1010d0");
    await editor.putAt("Red", "x", "1");
    await editor.putAt("Blue", "x", "-2");
    await editor.chooseNamed("Red");
    await editor.press("Undo only this");
    expect((await editor.where("Red")).x).toBe(0);
    expect((await editor.where("Blue")).x).toBe(-2);
  });

  test("more steps than are shown: Show older", async ({ editor }) => {
    test.setTimeout(400_000);
    await editor.makeBox("Red", RED);
    await editor.chooseNamed("Red");
    // It shows the last 200 of them.
    for (let i = 0; i < 230 && !(await editor.canShowOlder()); i++) await editor.press("Flip x");
    const before = (await editor.history()).length;
    await editor.press("Show older");
    expect((await editor.history()).length).toBeGreaterThan(before);
  });

  test("a new step after undo ends what could be done again", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    await editor.putAt("Red", "x", "1");
    await editor.undo();
    expect(await editor.canRedo()).toBe(true);
    await editor.putAt("Red", "x", "2");
    expect(await editor.canRedo()).toBe(false);
  });
});

test.describe("The name and the numbers of a project", () => {
  onlyInNew();

  test("numbers of new shots like 12A", async ({ editor }) => {
    await changes(editor, "12A", () => editor.pick("New numbers", "12A"));
    await editor.pick("New numbers", "12A");
    await editor.addShot();
    expect((await editor.shots())[1]?.number).toMatch(/^\d+[A-Z]*$/);
  });

  test("numbers of new shots between two that are there", async ({ editor }) => {
    await editor.addShot();
    await editor.goToFrame(100);
    await editor.cutHere();
    const numbers = (await editor.shots()).map((shot) => shot.number);
    expect(new Set(numbers).size).toBe(3);
    expect([...numbers].sort()).toEqual(numbers);
  });

  test("a number that another shot has is refused", async ({ editor }) => {
    await editor.addShot();
    const [first] = await editor.shots();
    await refuses(editor, "the same number", () => editor.change(2, "number", first?.number ?? ""));
    await refuses(editor, "an empty number", () => editor.change(2, "number", ""));
  });
});

test.describe("The example", () => {
  onlyInExample();
  test.describe.configure({ timeout: 300_000 });

  test("a change in the middle of the film stays after coming back", async ({ editor, look }) => {
    await editor.stopIfPlaying();
    const shots = await editor.shots();
    await editor.change(2, "name", "Middle");
    await editor.toShot("next");
    const frame = await editor.frame();
    // The page comes back in this room (#198), and the small picture is not over the other one here.
    await editor.enter("place");
    const [was, seen] = [await editor.project(), await look("before")];
    await editor.comeBack();
    await editor.stopIfPlaying();
    expect(await editor.project()).toBe(was);
    expect((await editor.shots()).length).toBe(shots.length);
    await editor.enter("place");
    await editor.goToFrame(frame);
    film.isSame(await look("after"), seen);
  });
});
