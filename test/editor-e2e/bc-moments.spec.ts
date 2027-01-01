import { changes, covers, expect, film, known, onlyInNew, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";

const RED = "#d01010";
/** A red box that is at a second place at frame 48, and at a third at frame 96. */
async function moves(editor: FilmEditor) {
  await editor.makeBox("Red", RED);
  await editor.moveOver("Red", 48, [0.25, 0.7]);
  await editor.moveOver("Red", 96, [0.7, 0.75]);
  await editor.enter("move");
  await editor.toStart();
  await editor.chooseNamed("Red");
  expect(await editor.framesOf("Red"), "the control").toEqual([0, 48, 96]);
}
/** A second one, at its other place at frame 72. */
async function two(editor: FilmEditor) {
  await moves(editor);
  await editor.makeBox("Blue", "#1010d0");
  await editor.moveOver("Blue", 72, [0.4, 0.8]);
  await editor.enter("move");
  await editor.toStart();
  await editor.chooseNothing();
  expect(await editor.framesOf("Blue"), "the control").toEqual([0, 72]);
}

test.describe("Moments pulled in the timeline", () => {
  onlyInNew();
  test.describe.configure({ timeout: 200_000 });

  test("a bar takes all that something does along, and the film shows it later", async ({
    editor,
    look,
  }) => {
    await moves(editor);
    await editor.chooseNothing();
    await editor.goToFrame(48);
    const was = film.redIsAt(await look("frame 48 before"));
    await editor.toStart();
    await changes(
      editor,
      "the bar pulled",
      () => editor.pullBar("Red", 30),
      async () => {
        expect(await editor.framesOf("Red")).toEqual([30, 78, 126]);
        expect(await editor.chosenRows()).toEqual(["Red"]);
        await editor.chooseNothing();
        await editor.goToFrame(78);
        const is = film.redIsAt(await look("frame 78 now"));
        expect(is.x).toBeCloseTo(was.x, 2);
        expect(is.y).toBeCloseTo(was.y, 2);
        await editor.toStart();
      },
    );
  });

  test("Escape gives the hand back, and nothing has changed", async ({ editor }) => {
    await moves(editor);
    const was = await editor.project();
    await editor.pullBar("Red", 30, { escape: true });
    await editor.pullEnd("Red", "end", 40, { escape: true });
    await editor.pullPoint("Red", 2, 20, { escape: true });
    expect(await editor.framesOf("Red")).toEqual([0, 48, 96]);
    expect(await editor.project()).toBe(was);
  });

  for (const [end, by, is] of [
    ["end", 48, [0, 72, 144]],
    ["start", 48, [48, 72, 96]],
  ] as const)
    test(`the ${end} pulled makes all of it ${end === "end" ? "longer" : "shorter"}`, async ({
      editor,
    }) => {
      await moves(editor);
      await changes(
        editor,
        end,
        () => editor.pullEnd("Red", end, by),
        async () => {
          expect(await editor.framesOf("Red")).toEqual(is);
        },
      );
    });

  test("an end pulled far beyond the other one stays on its side", async ({ editor }) => {
    await moves(editor);
    await editor.pullEnd("Red", "end", -200);
    const is = await editor.framesOf("Red");
    expect(is).toHaveLength(3);
    expect(
      [...is].sort((a, b) => a - b),
      "in the same order",
    ).toEqual(is);
    while ((await editor.framesOf("Red"))[2] !== 96 && (await editor.canUndo()))
      await editor.undo();
    expect(await editor.framesOf("Red")).toEqual([0, 48, 96]);
  });

  test("a point takes the ones after it along, and with Alt it goes alone", async ({ editor }) => {
    covers("motion.setPointTime");
    await moves(editor);
    await changes(
      editor,
      "with the rest",
      () => editor.pullPoint("Red", 2, 20),
      async () => {
        expect(await editor.framesOf("Red")).toEqual([0, 68, 116]);
      },
    );
    await changes(
      editor,
      "alone",
      () => editor.pullPoint("Red", 2, 20, { held: ["Alt"] }),
      async () => {
        expect(await editor.framesOf("Red")).toEqual([0, 68, 96]);
      },
    );
  });

  test("a point pulled far past its neighbors stays between them", async ({ editor }) => {
    await moves(editor);
    await editor.pullPoint("Red", 2, 150, { held: ["Alt"] });
    const [first = 0, second = 0, third = 0] = await editor.framesOf("Red");
    expect(first).toBe(0);
    expect(third).toBe(96);
    expect(second).toBeGreaterThan(90);
    expect(second).toBeLessThanOrEqual(96);
    await editor.undo();
    await editor.pullPoint("Red", 2, -150, { held: ["Alt"] });
    expect((await editor.framesOf("Red"))[1]).toBeLessThan(3);
    await editor.undo();
    expect(await editor.framesOf("Red")).toEqual([0, 48, 96]);
  });

  test("how long it stays is pulled out of its mark, and less than nothing is nothing", async ({
    editor,
  }) => {
    await moves(editor);
    await editor.press("Choose point 2");
    await editor.pick("2: How", "Stops");
    await editor.type("2: Stays", "12f");
    expect(await editor.framesOf("Red"), "the control").toEqual([0, 48, 108]);
    await changes(
      editor,
      "stays longer",
      () => editor.pullStay("Red", 20),
      async () => {
        expect(await editor.shown("2: Stays")).toBe("00:00:01:08");
        expect(await editor.framesOf("Red")).toEqual([0, 48, 128]);
      },
    );
    await changes(
      editor,
      "stays no more",
      () => editor.pullStay("Red", -100),
      async () => {
        expect(await editor.framesOf("Red")).toEqual([0, 48, 96]);
      },
    );
  });

  test("a hand meets the moment on screen, unless Meet other moments is off", async ({
    editor,
  }) => {
    await moves(editor);
    await editor.goToFrame(70);
    expect(await editor.isPressed("Meet other moments")).toBe(true);
    // Two frames beside it is near enough.
    await changes(
      editor,
      "met",
      () => editor.pullPoint("Red", 2, 21),
      async () => {
        expect(await editor.framesOf("Red")).toEqual([0, 70, 118]);
      },
    );
    await editor.press("Meet other moments");
    expect(await editor.isPressed("Meet other moments")).toBe(false);
    await changes(
      editor,
      "not met",
      () => editor.pullPoint("Red", 2, 21),
      async () => {
        expect(await editor.framesOf("Red")).toEqual([0, 69, 117]);
      },
    );
  });

  test("rows chosen one by one go together, as one step", async ({ editor }) => {
    await two(editor);
    await editor.pressBar("Red");
    expect(await editor.chosenRows()).toEqual(["Red"]);
    await editor.pressRow("Blue", true);
    expect((await editor.chosenRows()).sort()).toEqual(["Blue", "Red"]);
    await editor.pressRow("Blue", true);
    expect(await editor.chosenRows(), "taken away again").toEqual(["Red"]);
    await editor.pressRow("Blue", true);
    await changes(
      editor,
      "both pulled",
      () => editor.pullBar("Red", 30),
      async () => {
        expect(await editor.framesOf("Red")).toEqual([30, 78, 126]);
        expect(await editor.framesOf("Blue")).toEqual([30, 102]);
      },
    );
  });

  test("Ctrl and a press on a bar chooses it as well", async ({ editor }) => {
    await two(editor);
    await editor.pressRow("Red");
    await editor.pressRow("Blue", true);
    expect((await editor.chosenRows()).sort(), "the control: by its name").toEqual(["Blue", "Red"]);
    await editor.pressRow("Red");
    expect(await editor.chosenRows()).toEqual(["Red"]);
    await editor.pressBar("Blue", true);
    expect((await editor.chosenRows()).sort()).toEqual(["Blue", "Red"]);
  });

  test("a box with Shift that begins at the lower edge of the panel stays where the hand began", async ({
    editor,
  }) => {
    await two(editor);
    await editor.boxOverRows(20, 60);
    expect((await editor.chosenRows()).sort(), "the control").toEqual(["Blue", "Red"]);
    await editor.chooseNothing();
    // It may have the same cause as #228: the press marks the text of the page, and the panel scrolls.
    known(242);
    await editor.boxOverRows(20, 60, true);
    expect((await editor.chosenRows()).sort()).toEqual(["Blue", "Red"]);
  });

  test("a bar pulled by 12 frames comes 12 frames later", async ({ editor }) => {
    await moves(editor);
    await editor.pullBar("Red", 30);
    expect((await editor.framesOf("Red"))[0], "the control: with 4 pixels more").toBe(30);
    await editor.undo();
    known(232);
    await editor.pullBar("Red", 30, { exact: true });
    expect((await editor.framesOf("Red"))[0]).toBe(30);
  });

  test("Alt and Shift held before the press: the bar goes to any moment", async ({ editor }) => {
    await moves(editor);
    await editor.pullBar("Red", 30, { held: ["Alt"] });
    expect((await editor.framesOf("Red"))[0], "the control: Alt alone").toBe(30);
    await editor.undo();
    known(231);
    await editor.pullBar("Red", 30, { held: ["Alt", "Shift"] });
    expect((await editor.framesOf("Red"))[0]).not.toBe(0);
  });

  test("a box with Shift chooses the rows under it, and one beside them chooses nothing", async ({
    editor,
  }) => {
    await two(editor);
    await editor.boxOverRows(20, 60);
    expect((await editor.chosenRows()).sort()).toEqual(["Blue", "Red"]);
    await editor.boxOverRows(80, 90);
    expect(await editor.chosenRows(), "only Red still moves there").toEqual(["Red"]);
    await editor.boxOverRows(150, 200);
    expect(await editor.chosenRows()).toEqual([]);
  });

  test("something can begin before the film", async ({ editor }) => {
    await moves(editor);
    await changes(
      editor,
      "before",
      () => editor.pullBar("Red", -30),
      async () => {
        expect((await editor.framesOf("Red")).slice(-2)).toEqual([18, 66]);
      },
    );
  });
});
