import { changes, covers, expect, isAsLoud, onlyInNew, refuses, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";
import { hear, tone } from "./bc-files.ts";

const RED = "#d01010";
/** Three shots of a second each, without anything chosen. */
async function shots(editor: FilmEditor) {
  await editor.enter("join");
  await editor.change(1, "length", "24f");
  await editor.addShot();
  await editor.change(2, "length", "24f");
  await editor.addShot();
  await editor.change(3, "length", "24f");
  await editor.chooseNothing();
  // The room where all markers are listed.
  await editor.enter("join");
  expect((await editor.shots()).map((shot) => shot.frames)).toEqual([24, 24, 24]);
}
async function marked(editor: FilmEditor, frame: number) {
  await editor.goToFrame(frame);
  await editor.key("m");
}
async function at(editor: FilmEditor, name: string) {
  await editor.enter("join");
  return (await editor.markers()).find((one) => one.name === name)?.when;
}

test.describe("Markers", () => {
  onlyInNew();
  test.describe.configure({ timeout: 240_000 });

  test("M gives the moment a name, and the button does the same", async ({ editor }) => {
    covers("film.markers");
    await shots(editor);
    await editor.goToFrame(30);
    await changes(
      editor,
      "M",
      () => editor.key("m"),
      async () =>
        expect(await editor.markers()).toEqual([{ name: "Marker 1", when: "00:00:01:06" }]),
    );
    await editor.goToFrame(40);
    await changes(
      editor,
      "the button",
      () => editor.press("Add a marker"),
      async () => expect(await at(editor, "Marker 1")).toBe("00:00:01:16"),
    );
    await marked(editor, 10);
    await marked(editor, 50);
    expect(await editor.flags(), "each has a name of its own").toEqual(["Marker 1", "Marker 2"]);
  });

  test("while it plays M takes the moment that is seen", async ({ editor }) => {
    await editor.enter("join");
    await editor.play();
    await expect.poll(() => editor.frame(), { timeout: 30_000 }).toBeGreaterThan(20);
    await editor.key("m");
    await editor.stop();
    const all = await editor.markers();
    expect(all).toHaveLength(1);
    expect(all[0]?.when).not.toBe("00:00:00:00");
  });

  test("its name, its moment and its note, and what is none is refused", async ({ editor }) => {
    await shots(editor);
    await marked(editor, 30);
    await changes(
      editor,
      "the name",
      () => editor.type("Marker name", "Boom"),
      async () => expect(await editor.flags()).toEqual(["Boom"]),
    );
    await changes(
      editor,
      "the moment",
      () => editor.type("Moment", "00:00:02:00"),
      async () => expect(await at(editor, "Marker 1")).toBe("00:00:02:00"),
    );
    await changes(
      editor,
      "the note",
      () => editor.type("Marker note", "The door closes"),
      async () => expect(await editor.shown("Marker note")).toBe("The door closes"),
    );
    await refuses(editor, "a moment that is none", () => editor.type("Moment", "abc"));
    await changes(editor, "the color", () => editor.type("Marker color", "#10d010"));
  });

  test("a press on the flag and on its time goes there, and changes nothing", async ({
    editor,
  }) => {
    await shots(editor);
    await marked(editor, 30);
    const was = await editor.project();
    await editor.toStart();
    await editor.pressFlag("Marker 1");
    expect(await editor.frame()).toBe(30);
    await editor.toStart();
    await editor.press("00:00:01:06");
    expect(await editor.frame()).toBe(30);
    expect((await editor.project()) === was).toBe(true);
  });

  test("a flag is pulled: it meets the cuts, stops at the ends, and Escape gives it back", async ({
    editor,
  }) => {
    await shots(editor);
    await marked(editor, 30);
    await changes(
      editor,
      "pulled",
      () => editor.pullFlag("Marker 1", 10),
      async () => expect(await at(editor, "Marker 1")).toBe("00:00:01:16"),
    );
    await changes(
      editor,
      "near a cut",
      () => editor.pullFlag("Marker 1", -5.6),
      async () => expect(await at(editor, "Marker 1"), "it meets the cut").toBe("00:00:01:00"),
    );
    await changes(
      editor,
      "far too much",
      () => editor.pullFlag("Marker 1", -90),
      async () => expect(await at(editor, "Marker 1")).toBe("00:00:00:00"),
    );
    const was = await editor.project();
    await editor.pullFlag("Marker 1", 10, { escape: true });
    expect((await editor.project()) === was, "Escape").toBe(true);
    expect(await at(editor, "Marker 1")).toBe("00:00:01:06");
  });

  test("with the film it stays at its time, and with a shot it goes where that goes", async ({
    editor,
  }) => {
    await shots(editor);
    await marked(editor, 30);
    expect(await editor.chosen("Goes along with")).toBe("the film");
    await marked(editor, 36);
    await changes(
      editor,
      "with the shot",
      () => editor.pick("Goes along with", "the shot there"),
      async () => expect(await editor.chosen("Goes along with")).toBe("the shot there"),
    );
    await editor.redo();
    await editor.change(1, "length", "12f");
    expect(await at(editor, "Marker 1"), "of the film").toBe("00:00:01:06");
    expect(await at(editor, "Marker 2"), "of the shot").toBe("00:00:01:00");
    await editor.undo();
    expect(await at(editor, "Marker 2")).toBe("00:00:01:12");
  });

  test("with another marker it goes where that goes", async ({ editor }) => {
    await shots(editor);
    await marked(editor, 24);
    await marked(editor, 36);
    await editor.pick("Goes along with", "the marker Marker 1");
    expect(await at(editor, "Marker 2"), "it stays at first").toBe("00:00:01:12");
    await editor.pullFlag("Marker 1", 10);
    expect(await at(editor, "Marker 1")).toBe("00:00:01:10");
    expect(await at(editor, "Marker 2")).toBe("00:00:01:22");
    // Two that go along with each other would go nowhere.
    await editor.pressFlag("Marker 1");
    await refuses(editor, "a marker that goes along with it", () =>
      editor.pick("Goes along with", "the marker Marker 2"),
    );
  });

  test("its shot is taken out: it is listed as lost, and gets another place", async ({
    editor,
  }) => {
    await shots(editor);
    await marked(editor, 30);
    await editor.pick("Goes along with", "the shot there");
    await editor.takeOut(2);
    await editor.enter("join");
    expect(await editor.flags()).toEqual([]);
    expect(await editor.lostMarkers()).toEqual(["Marker 1"]);
    await editor.goToFrame(12);
    await editor.press("Marker 1");
    await editor.pick("Goes along with", "the film");
    expect(await editor.lostMarkers()).toEqual([]);
    expect(await at(editor, "Marker 1"), "where somebody is").toBe("00:00:00:12");
  });

  for (const how of ["Delete", "Delete the marker"])
    test(`${how} takes a marker away, and nothing else`, async ({ editor }) => {
      await shots(editor);
      await marked(editor, 30);
      await changes(
        editor,
        how,
        async () => {
          await editor.pressFlag("Marker 1");
          await (how === "Delete" ? editor.key("Delete") : editor.press(how));
        },
        async () => {
          expect(await editor.markers()).toEqual([]);
          expect(await editor.shots()).toHaveLength(3);
        },
      );
    });

  test("a point of a way goes along with a marker of the scene", async ({ editor }) => {
    covers("motion.goWith");
    await editor.makeBox("Red", RED);
    await editor.moveOver("Red", 48, [0.25, 0.7]);
    await editor.moveOver("Red", 96, [0.7, 0.75]);
    await editor.enter("move");
    await editor.goToFrame(48);
    await editor.chooseNamed("Red");
    await editor.key("m");
    expect(await editor.chosen("Goes along with"), "something of the scene was chosen").toBe(
      "the scene there",
    );
    await editor.chooseNamed("Red");
    await editor.press("Choose point 2");
    await changes(
      editor,
      "Goes with",
      () => editor.pick("Goes with", "Marker 1"),
      async () => expect(await editor.framesOf("Red"), "it stays").toEqual([0, 48, 96]),
    );
    await editor.redo();
    await changes(
      editor,
      "the marker pulled",
      () => editor.pullFlag("Marker 1", -20),
      async () => expect(await editor.framesOf("Red")).toEqual([0, 28, 96]),
    );
    await editor.pressFlag("Marker 1");
    await editor.press("Delete the marker");
    expect(await editor.framesOf("Red"), "without it all stays").toEqual([0, 48, 96]);
  });
});

test.describe("What happens to the film, and the markers in it", () => {
  onlyInNew();
  test.describe.configure({ timeout: 240_000 });
  const places = async (editor: FilmEditor) => {
    await editor.enter("join");
    return (await editor.markers()).map(({ name, when }) => `${name} ${when}`);
  };
  /** One of the film and one of the second shot, both half a second after that begins. */
  async function two(editor: FilmEditor) {
    await shots(editor);
    await marked(editor, 36);
    await editor.type("Marker name", "Film");
    await marked(editor, 36);
    await editor.pick("Goes along with", "the shot there");
    await editor.type("Marker name", "Shot");
  }
  const AT_FIRST = ["Film 00:00:01:12", "Shot 00:00:01:12"];

  for (const [what, act, then] of [
    ["the shot before gets longer", (e) => e.change(1, "length", "36f"), "00:00:02:00"],
    ["the shot before is taken out", (e) => e.takeOut(1), "00:00:00:12"],
    ["the shot before is there twice", (e) => e.double(1), "00:00:02:12"],
    ["a cut before it", (e) => e.cutAt(2, 0.25), "00:00:01:12"],
    ["a cut after it", (e) => e.cutAt(2, 0.75), "00:00:01:12"],
  ] as [string, (editor: FilmEditor) => Promise<void>, string][])
    test(`${what}: the marker of the shot is at its picture`, async ({ editor }) => {
      await two(editor);
      await changes(
        editor,
        what,
        () => act(editor),
        async () =>
          expect(new Set(await places(editor))).toEqual(new Set([AT_FIRST[0], `Shot ${then}`])),
      );
      expect(new Set(await places(editor)), "after Undo").toEqual(new Set(AT_FIRST));
    });

  test("a marker of a shot is still there after a reload, and goes on with its shot", async ({
    editor,
  }) => {
    await two(editor);
    const was = await editor.project();
    await editor.comeBack();
    expect(await editor.project()).toBe(was);
    expect(new Set(await places(editor))).toEqual(new Set(AT_FIRST));
    await editor.change(1, "length", "12f");
    expect(await at(editor, "Shot")).toBe("00:00:01:00");
  });

  test("Undo brings back what a shot took along", async ({ editor }) => {
    await two(editor);
    await editor.takeOut(2);
    await editor.enter("join");
    expect(await editor.lostMarkers()).toEqual(["Shot"]);
    await editor.undo();
    expect(await editor.lostMarkers()).toEqual([]);
    expect(new Set(await places(editor))).toEqual(new Set(AT_FIRST));
  });

  test("a marker of the scene has a flag wherever its moment is seen", async ({ editor }) => {
    await shots(editor);
    await marked(editor, 36);
    await editor.pick("Goes along with", "the scene there");
    // Each of the three shots shows the scene from its beginning.
    expect(await editor.flags()).toHaveLength(3);
    await editor.takeOut(1);
    expect(await editor.flags()).toHaveLength(2);
    await editor.change(1, "length", "6f");
    expect(await editor.flags(), "the first one ends before it").toHaveLength(1);
  });

  test("M in the scene alone goes along with the scene", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    // The button is only there when something moves.
    await editor.moveOver("Red", 48, [0.25, 0.7]);
    await editor.enter("move");
    await editor.chooseNothing();
    await editor.press("All of the scene");
    await editor.key("m");
    expect(await editor.chosen("Goes along with")).toBe("the scene there");
  });

  test("M with another key makes none, and in a field it is a letter", async ({ editor }) => {
    await shots(editor);
    await editor.goToFrame(30);
    const was = await editor.project();
    for (const key of ["Shift+M", "Alt+m", "Control+m"]) await editor.key(key);
    expect(await editor.project()).toBe(was);
    await editor.key("m");
    expect(await editor.markers(), "the control").toHaveLength(1);
    await editor.type("Marker name", "mmm");
    expect(await editor.flags()).toEqual(["mmm"]);
  });

  test("with Alt and Shift a flag meets nothing", async ({ editor }) => {
    await shots(editor);
    await marked(editor, 30);
    await editor.pullFlag("Marker 1", -5, { held: ["Alt", "Shift"] });
    // The ~ says that it is between two frames.
    expect(await at(editor, "Marker 1")).toMatch(/^00:00:01:01~?$/);
  });

  test("a flag comes as far as the hand goes", async ({ editor }) => {
    await shots(editor);
    await marked(editor, 30);
    await editor.pullFlag("Marker 1", 7.6);
    expect(await at(editor, "Marker 1")).toBe("00:00:01:14");
  });

  test("a marker goes as far as the points that go with it can", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    await editor.moveOver("Red", 48, [0.25, 0.7]);
    await editor.moveOver("Red", 96, [0.7, 0.75]);
    await editor.enter("move");
    await editor.goToFrame(48);
    await editor.chooseNamed("Red");
    await editor.key("m");
    await editor.chooseNamed("Red");
    await editor.press("Choose point 2");
    await editor.pick("Goes with", "Marker 1");
    await editor.pullFlag("Marker 1", -10);
    expect(await editor.framesOf("Red"), "the control").toEqual([0, 38, 96]);
    // #258, repaired
    await editor.pullFlag("Marker 1", -90);
    expect((await editor.framesOf("Red"))[1]).toBeLessThanOrEqual(2);
  });

  test("a lost marker can go along with a shot again", async ({ editor }) => {
    await two(editor);
    await editor.takeOut(2);
    await editor.enter("join");
    await editor.goToFrame(12);
    await editor.press("Shot");
    expect(await editor.lostMarkers(), "the control").toEqual(["Shot"]);
    // #260, repaired
    // What the list says already cannot be taken.
    expect(await editor.chosen("Goes along with")).not.toBe("the shot there");
  });

  test("a marker of the scene typed in a second film is where it was typed", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("join");
    await editor.chooseNothing();
    await marked(editor, 48);
    await editor.pick("Goes along with", "the scene there");
    const scene = (await editor.shots()).length;
    expect(scene).toBe(1);
    await editor.newFilm();
    await editor.addShot();
    await editor.change(1, "length", "24f");
    await editor.addShot();
    await editor.enter("join");
    const first = await at(editor, "Marker 1");
    expect(first, "the control: the second film shows it too").toBeDefined();
    await editor.pressFlag("Marker 1");
    // #259, repaired
    // The second film is three seconds long.
    await editor.type("Moment", "00:00:02:00");
    expect(await at(editor, "Marker 1")).toBe("00:00:02:00");
  });
});

test.describe("What a sound goes along with", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });
  const LOUD = 0.25 / Math.SQRT2;

  /** In which quarters of a second something is heard. */
  async function heard(editor: FilmEditor) {
    const is = hear(await editor.listen());
    const all: number[] = [];
    for (let t = 0; t + 0.25 <= is.seconds + 0.01; t += 0.25)
      if (is.loud(t + 0.03, t + 0.22) > LOUD / 4) all.push(t);
    return all;
  }
  async function ready(editor: FilmEditor) {
    await shots(editor);
    await editor.addSound(tone("bell.wav", 0.5, 0.25, 440), 30);
    expect(await heard(editor), "the control").toEqual([1.25, 1.5]);
  }

  test("with the film it stays at its time, and with the shot it is heard with it", async ({
    editor,
  }) => {
    await ready(editor);
    await editor.chooseSound("bell");
    await editor.pick("Goes along with", "the film");
    await editor.change(1, "length", "12f");
    expect(await heard(editor), "of the film").toEqual([1.25, 1.5]);
    await editor.undo();
    await editor.chooseSound("bell");
    await changes(
      editor,
      "with the shot",
      () => editor.pick("Goes along with", "the shot there"),
      async () => expect(await heard(editor), "it stays at first").toEqual([1.25, 1.5]),
    );
    await editor.redo();
    await editor.change(1, "length", "12f");
    expect(await heard(editor), "of the shot").toEqual([0.75, 1]);
  });

  test("with a marker it is heard where that is", async ({ editor }) => {
    await ready(editor);
    await editor.enter("move");
    await marked(editor, 30);
    await editor.chooseSound("bell");
    await editor.pick("Goes along with", "the marker Marker 1");
    await editor.pullFlag("Marker 1", 18);
    expect(await heard(editor)).toEqual([2, 2.25]);
    await editor.undo();
    expect(await heard(editor)).toEqual([1.25, 1.5]);
  });

  test("with the scene it is heard whenever that moment is seen", async ({ editor }) => {
    await ready(editor);
    await editor.chooseSound("bell");
    await editor.pick("Goes along with", "the scene there");
    // Each of the three shows the scene from its beginning.
    expect(await heard(editor)).toEqual([0.25, 0.5, 1.25, 1.5, 2.25, 2.5]);
    await editor.double(2);
    expect(
      (await editor.shots()).map((shot) => shot.frames),
      "the control",
    ).toEqual([24, 24, 24, 24]);
    expect(await heard(editor), "once more with the double").toEqual([
      0.25, 0.5, 1.25, 1.5, 2.25, 2.5, 3.25, 3.5,
    ]);
    const is = hear(await editor.listen());
    isAsLoud(is.loud(2.3, 2.6), LOUD, "as loud as the first time");
  });

  test("its shot is taken out, and somebody says what becomes of the sound", async ({ editor }) => {
    await ready(editor);
    await editor.chooseSound("bell");
    await editor.pick("Goes along with", "the shot there");
    await editor.enter("shoot");
    await editor.goToFrame(30);
    await editor.chooseShot(2);
    await changes(
      editor,
      "go too",
      () => editor.pick("Take out, and its sounds", "go too"),
      async () => {
        expect(await editor.shots()).toHaveLength(2);
        await editor.enter("sound");
        expect(await editor.sounds()).toEqual([]);
        expect(await editor.isSaid("Not in the film as it is now")).toBe(false);
      },
    );
    await editor.chooseShot(2);
    await editor.enter("shoot");
    await editor.pick("Take out, and its sounds", "wait for another place");
    await editor.enter("sound");
    expect(await editor.isSaid("Not in the film as it is now")).toBe(true);
    expect(await heard(editor), "it is in no file").toEqual([]);
  });
});
