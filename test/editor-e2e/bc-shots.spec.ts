import { changes, covers, expect, film, onlyInNew, refuses, test } from "./bc-app.ts";
import { fieldTests } from "./bc-fields.ts";

const RED = "#d01010";

test.describe("The numbers of a shot", () => {
  onlyInNew();
  fieldTests(
    [
      {
        label: "How long",
        usual: "48f",
        shows: "00:00:02:00",
        refused: ["0", "abc", ""],
        ends: ["1f"],
        endsShow: ["00:00:00:01"],
        pull: 0,
      },
      { label: "Speed of the shot", usual: "50", refused: ["abc", ""], ends: ["0", "-100"] },
    ],
    async (editor) => {
      await editor.enter("shoot");
      await editor.chooseShot(1);
    },
  );
});

test.describe("What a shot can do", () => {
  onlyInNew();
  test.describe.configure({ timeout: 180_000 });

  test("Speed 200 and keep how long it is: the film stays as long, and more happens in it", async ({
    editor,
    look,
  }) => {
    await editor.makeBox("Red", RED);
    await editor.moveOver("Red", 48, [0.2, 0.8]);
    await editor.enter("shoot");
    await editor.goToFrame(24);
    const middle = film.redIsAt(await look("frame 24")).x;
    await editor.goToFrame(12);
    const quarter = film.redIsAt(await look("frame 12")).x;
    await editor.chooseShot(1);
    await editor.pick("and keep", "how long it is");
    await changes(
      editor,
      "200",
      () => editor.type("Speed of the shot", "200"),
      async () => {
        expect((await editor.shots())[0]?.frames).toBe(240);
        await editor.goToFrame(12);
        const is = film.redIsAt(await look("frame 12 at 200")).x;
        expect(Math.abs(is - middle)).toBeLessThan(0.02);
        expect(Math.abs(is - quarter)).toBeGreaterThan(0.02);
      },
    );
  });

  test("a speed far too large or far too small leaves a film that can be seen", async ({
    editor,
    look,
  }) => {
    await editor.makeBox("Red", RED);
    const was = await editor.project();
    for (const speed of ["1000000000", "-1000000000", "0.001"]) {
      await editor.change(1, "speed", speed);
      const [shot] = await editor.shots();
      if ((await editor.project()) === was) {
        expect(await editor.message(), `${speed} is refused and says why`).not.toBe("");
        continue;
      }
      expect(shot?.frames, `${speed}: frames`).toBeGreaterThan(0);
      await editor.toStart();
      film.redIsAt(await look(`speed ${speed}`));
      await editor.undo();
    }
  });

  test("out of the film and in again", async ({ editor }) => {
    await editor.goToFrame(100);
    await editor.cutHere();
    await editor.enter("shoot");
    await editor.chooseShot(1);
    await changes(
      editor,
      "In the film",
      () => editor.tick("In the film"),
      async () => {
        await editor.toEnd();
        expect(await editor.frame()).toBe(139);
      },
    );
  });

  test("Duplicate, Once more with another camera, and Take out", async ({ editor }) => {
    await editor.addCamera();
    await editor.chooseShot(1);
    await changes(
      editor,
      "Duplicate",
      () => editor.press("Duplicate"),
      async () => expect(await editor.shots()).toHaveLength(2),
    );
    await editor.chooseShot(1);
    await changes(
      editor,
      "Once more with",
      () => editor.pick("Once more with", 2),
      async () => {
        const all = await editor.shots();
        expect(all).toHaveLength(2);
        expect(all[1]?.camera).not.toBe(all[0]?.camera);
      },
    );
    await editor.addShot();
    await editor.chooseShot(2);
    await changes(
      editor,
      "Take out",
      () => editor.press("Take out"),
      async () => expect(await editor.shots()).toHaveLength(1),
    );
  });

  test("Delete takes the chosen shot out, and Ctrl+B cuts", async ({ editor }) => {
    covers("shot.delete", "shot.split");
    await editor.goToFrame(60);
    await changes(
      editor,
      "Ctrl+B",
      () => editor.key("Control+b"),
      async () => expect((await editor.shots()).map((shot) => shot.frames)).toEqual([60, 180]),
    );
    await editor.key("Control+b");
    await editor.chooseShot(2);
    await changes(
      editor,
      "Delete",
      () => editor.key("Delete"),
      async () => expect(await editor.shots()).toHaveLength(1),
    );
  });

  test("a key with the number of a camera cuts to it, and Alt with it changes the shot", async ({
    editor,
  }) => {
    covers("shot.cutTo", "shot.setCamera");
    await editor.addCamera();
    const before = (await editor.shots())[0]?.camera;
    await editor.goToFrame(60);
    await changes(
      editor,
      "2",
      () => editor.key("2"),
      async () => {
        const all = await editor.shots();
        expect(all.map((shot) => shot.frames)).toEqual([60, 180]);
        expect(all[1]?.camera).not.toBe(before);
      },
    );
    await editor.chooseShot(1);
    await changes(
      editor,
      "Alt+2",
      () => editor.key("Alt+2"),
      async () => {
        const all = await editor.shots();
        expect(all).toHaveLength(1);
        expect(all[0]?.camera).not.toBe(before);
      },
    );
  });

  test("the buttons under Cut to do what the keys do", async ({ editor }) => {
    await editor.addCamera();
    await editor.goToFrame(60);
    await changes(
      editor,
      "Cut to 2",
      () => editor.cutTo(2),
      async () => expect(await editor.shots()).toHaveLength(2),
    );
  });

  test("a cut is where two pictures change, and moves with the hand by whole frames", async ({
    editor,
    look,
  }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("shoot");
    await editor.lookAround([250, 0]);
    await editor.addCamera();
    await editor.goToFrame(60);
    await editor.key("2");
    await editor.enter("join");
    await editor.goToFrame(59);
    const one = await look("frame 59");
    await editor.goToFrame(60);
    const two = await look("frame 60");
    film.isOther(two, one, "the other camera");
    covers("shot.roll");
    await editor.dragCut(1, 60);
    const [first] = await editor.shots();
    const to = first?.frames ?? 0;
    expect(to).toBeGreaterThan(61);
    await editor.goToFrame(to - 1);
    film.isSame(await look("the last frame of the first"), one);
    await editor.goToFrame(to);
    film.isSame(await look("the first frame of the second"), two);
  });

  test("the same number for two shots is refused, and an empty one", async ({ editor }) => {
    await editor.addShot();
    const [first] = await editor.shots();
    await editor.enter("shoot");
    await editor.chooseShot(2);
    await refuses(editor, "the same number", () => editor.type("Number", first?.number ?? ""));
    await refuses(editor, "no number", () => editor.type("Number", ""));
  });

  test("a camera of its own: what it does then is not done in the other shot", async ({
    editor,
    look,
  }) => {
    await editor.makeBox("Red", RED);
    await editor.goToFrame(120);
    await editor.cutHere();
    // The same room for both, and without the plan, which shows the new camera too.
    await editor.enter("shoot");
    await editor.press("Hide");
    await editor.goToFrame(60);
    const first = await look("the first shot");
    await editor.chooseShot(2);
    await editor.press("A camera of its own");
    await editor.goToFrame(130);
    await editor.aim([120, 0]);
    film.isOther(await look("the second shot, aimed"), first);
    await editor.goToFrame(60);
    film.isSame(await look("the first shot again"), first);
  });

  test("a new film is empty, and the first one is still there", async ({ editor }) => {
    const names = await editor.films();
    await editor.newFilm();
    expect(await editor.films()).toHaveLength(names.length + 1);
    expect(await editor.shots()).toHaveLength(0);
    await editor.chooseFilm(names[0] ?? "");
    expect(await editor.shots()).toHaveLength(1);
    await editor.undo();
    expect(await editor.films()).toEqual(names);
  });

  test("a film without a shot: Export says that there is nothing", async ({ editor }) => {
    await editor.newFilm();
    await editor.beginExport("pictures");
    expect(await editor.message()).not.toBe("");
  });

  test("the last shot grows with what happens, until it is told not to", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    await editor.lastShotGrows(false);
    const [was] = await editor.shots();
    await editor.lastShotGrows(true);
    expect((await editor.shots())[0]?.frames).toBe(was?.frames);
  });
});
