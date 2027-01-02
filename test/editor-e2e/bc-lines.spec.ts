import { changes, covers, expect, film, known, onlyInNew, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";

const RED = "#d01010";
/** Red is as large as usual, twice as large after a second, and as usual again after two. */
async function sized(editor: FilmEditor, name = "Red") {
  await editor.makeBox(name, RED);
  await editor.enter("move");
  await editor.chooseNamed(name);
  await editor.toStart();
  await editor.unfold("All that can change");
  await editor.tick("Size over time");
  await editor.goToFrame(24);
  await editor.type("size", "2");
  await editor.goToFrame(48);
  await editor.type("size", "1");
  await editor.toStart();
}
async function unfolded(editor: FilmEditor) {
  await sized(editor);
  await editor.press("Lines of Red");
  expect(await editor.keysIn("Size"), "the control").toEqual([
    "Size 1 at 00:00:00:00",
    "Size 2 at 00:00:01:00",
    "Size 1 at 00:00:02:00",
  ]);
}
const TOP = "Size 2 at 00:00:01:00";

test.describe("Rows of the timeline unfolded into lines", () => {
  onlyInNew();
  test.use({ viewport: { width: 1366, height: 1100 } });
  test.describe.configure({ timeout: 240_000 });

  test("a row unfolds into its lines and folds again, and that is only for looking", async ({
    editor,
  }) => {
    covers("timeline.curves");
    await sized(editor);
    const was = await editor.project();
    expect(await editor.lines()).toEqual([]);
    await editor.press("Lines of Red");
    expect((await editor.lines()).join()).toContain("Size");
    expect(await editor.rangeOf("Size")).toContain("1 to 2");
    await editor.press("Lines of Red");
    expect(await editor.lines()).toEqual([]);
    expect((await editor.project()) === was).toBe(true);
  });

  test("a key pulled to the side and down is another moment and another value in one step", async ({
    editor,
    look,
  }) => {
    covers("motion.moveKeys");
    await unfolded(editor);
    const seen = async (name: string) => {
      await editor.chooseNothing();
      await editor.goToFrame(24);
      const { size } = film.redIsAt(await look(name));
      await editor.toStart();
      return size;
    };
    const large = await seen("twice as large at frame 24");
    await changes(
      editor,
      "pulled",
      () => editor.pullKey(TOP, 12, -20),
      async () => {
        expect(await editor.keysIn("Size")).toEqual([
          "Size 1 at 00:00:00:00",
          "Size 1.5 at 00:00:01:12",
          "Size 1 at 00:00:02:00",
        ]);
        expect(await seen("less at frame 24 now")).toBeLessThan(large * 0.8);
      },
    );
  });

  test("with Shift only the moment or only the value changes", async ({ editor }) => {
    await unfolded(editor);
    await changes(
      editor,
      "up",
      () => editor.pullKey(TOP, 1, 20, { during: "Shift" }),
      async () => {
        expect((await editor.keysIn("Size"))[1]).toBe("Size 2.5 at 00:00:01:00");
      },
    );
  });

  test("a key never passes the next one, and Escape gives it back", async ({ editor }) => {
    await unfolded(editor);
    const was = await editor.project();
    await editor.pullKey(TOP, 100, 0);
    const all = await editor.keysIn("Size");
    expect(all).toHaveLength(3);
    expect(all[2], "the next one stays").toBe("Size 1 at 00:00:02:00");
    expect(all[1]).toMatch(/^Size 2 at 00:00:0(1:2\d|2:00~)/);
    await editor.undo();
    await editor.pullKey(TOP, 12, -20, { escape: true });
    expect((await editor.project()) === was).toBe(true);
  });

  test("how it goes on: each choice of the list, and the handles bend it", async ({ editor }) => {
    covers("motion.setKeyShape");
    await unfolded(editor);
    await editor.pressKey(TOP);
    const was = await editor.chosen("Goes on");
    const all = (await editor.choices("Goes on")).map((one) => one.trim());
    expect(all.length).toBeGreaterThan(3);
    for (const one of all.filter((one) => one !== was && one !== "–"))
      await changes(
        editor,
        one,
        () => editor.pick("Goes on", one),
        async () => expect(await editor.chosen("Goes on")).toBe(one),
      );
  });

  for (const [side, right] of [
    ["out", 20],
    ["in", -20],
  ] as const)
    test(`the ${side === "out" ? "right" : "left"} handle of a key bends the line, once and again`, async ({
      editor,
      look,
    }) => {
      await unfolded(editor);
      await editor.pressKey(TOP);
      const place = side === "out" ? 36 : 12;
      const seen = async (name: string) => {
        await editor.goToFrame(place);
        const { size } = film.redIsAt(await look(name));
        return size;
      };
      const was = await seen("before it");
      await editor.pressKey(TOP);
      await changes(
        editor,
        "the first pull",
        () => editor.pullHandle(side, right, -25),
        async () => {
          const is = await seen("bent");
          expect(is, `${was} became ${is}`).toBeLessThan(was * 0.99);
          await editor.pressKey(TOP);
        },
      );
      // Another moment lets a handle go again, so here nothing is between the two pulls.
      const none = await editor.project();
      await editor.goToFrame(24);
      await editor.pressKey(TOP);
      await editor.pullHandle(side, right, -25);
      const once = await editor.project();
      expect(once !== none, "the control: the first pull").toBe(true);
      await editor.goToFrame(24);
      await editor.pressKey(TOP);
      await editor.pullHandle(side, right, 5);
      const twice = await editor.project();
      expect(twice !== once, "the control: after another moment").toBe(true);
      await editor.pullHandle(side, right, 5);
      // #246, repaired
      expect((await editor.project()) !== twice, "the next pull at once").toBe(true);
    });

  test("a box over two lines chooses the keys of both", async ({ editor }) => {
    await unfolded(editor);
    await editor.boxInLine("Size", 18, 60);
    expect((await editor.chosenKeys("Size")).length, "the control: a box in one line").toBe(2);
    await editor.toStart();
    await editor.tick("Roughness over time");
    await editor.goToFrame(36);
    await editor.type("Roughness", "0.9");
    await editor.toStart();
    const lines = await editor.lines();
    expect(lines.length, lines.join()).toBeGreaterThan(1);
    await editor.boxOverLines(18, 60);
    // #244, repaired
    expect((await editor.chosenKeys("Size")).length).toBe(2);
    expect((await editor.chosenKeys("Roughness")).length).toBeGreaterThan(0);
  });

  test("Copy, and Paste here at the moment on screen", async ({ editor }) => {
    covers("motion.copyKeys");
    await unfolded(editor);
    expect(await editor.canPress("Copy keys"), "nothing is chosen yet").toBe(false);
    expect(await editor.canPress("Paste keys here"), "nothing is copied yet").toBe(false);
    await editor.pressKey(TOP);
    await editor.press("Copy keys");
    await editor.goToFrame(96);
    await changes(
      editor,
      "Paste here",
      () => editor.press("Paste keys here"),
      async () => {
        expect(await editor.keysIn("Size")).toEqual([
          "Size 1 at 00:00:00:00",
          TOP,
          "Size 1 at 00:00:02:00",
          "Size 2 at 00:00:04:00",
        ]);
      },
    );
  });

  test("keys are pasted onto something else", async ({ editor }) => {
    await unfolded(editor);
    await editor.pressKey(TOP);
    await editor.press("Copy keys");
    await editor.press("Lines of Red");
    await sized(editor, "Other");
    await editor.press("Lines of Other");
    await editor.goToFrame(96);
    await changes(
      editor,
      "onto Other",
      () => editor.press("Paste keys here"),
      async () => {
        expect((await editor.keysIn("Size")).at(-1)).toBe("Size 2 at 00:00:04:00");
      },
    );
  });

  for (const by of ["Take away", "Delete", "Backspace"])
    test(`${by} takes the chosen key and not the thing`, async ({ editor }) => {
      covers("motion.deleteKeys");
      await unfolded(editor);
      await editor.pressKey(TOP);
      const act = () => (by === "Take away" ? editor.press(by) : editor.keyInLines(by));
      await changes(
        editor,
        by,
        async () => {
          await editor.pressKey((await editor.keysIn("Size")).find((is) => is === TOP) ?? "");
          await act();
        },
        async () => {
          expect(await editor.keysIn("Size")).toEqual([
            "Size 1 at 00:00:00:00",
            "Size 1 at 00:00:02:00",
          ]);
          expect(await editor.things()).toContain("Red");
        },
      );
    });

  test("Ctrl+C and Ctrl+V say a key again", async ({ editor }) => {
    await unfolded(editor);
    await editor.pressKey(TOP);
    await editor.keyInLines("Control+c");
    await editor.goToFrame(96);
    await changes(
      editor,
      "Ctrl+V",
      async () => {
        await editor.focusLines();
        await editor.keyInLines("Control+v");
      },
      async () => {
        expect(await editor.keysIn("Size")).toHaveLength(4);
      },
    );
  });

  test("several keys: by a box and by Ctrl, and they go together", async ({ editor }) => {
    await unfolded(editor);
    await editor.boxInLine("Size", 18, 60);
    expect(await editor.chosenKeys("Size")).toEqual([TOP, "Size 1 at 00:00:02:00"]);
    await changes(
      editor,
      "both pulled",
      () => editor.pullKey("Size 1 at 00:00:02:00", 24, 0),
      async () => {
        expect(await editor.keysIn("Size")).toEqual([
          "Size 1 at 00:00:00:00",
          "Size 2 at 00:00:02:00",
          "Size 1 at 00:00:03:00",
        ]);
      },
    );
    await editor.pressKey(TOP);
    await editor.pressKey("Size 1 at 00:00:02:00", true);
    known(331);
    expect(await editor.chosenKeys("Size")).toEqual([TOP, "Size 1 at 00:00:02:00"]);
    await editor.pressKey("Size 1 at 00:00:02:00", true);
    expect(await editor.chosenKeys("Size"), "taken away again").toEqual([TOP]);
  });

  test("Alt and the wheel give a line more room, and Fit takes it back", async ({ editor }) => {
    covers("view.setLane");
    await unfolded(editor);
    const project = await editor.project();
    const was = await editor.rangeOf("Size");
    for (const steps of [1, 10, 40]) {
      await editor.wheelInLine("Size", steps);
      expect(await editor.rangeOf("Size"), `${steps} steps`).not.toBe(was);
      expect(await editor.keysIn("Size")).toHaveLength(3);
      await editor.press("Show all of Size");
      expect(await editor.rangeOf("Size"), `Fit after ${steps} steps`).toBe(was);
      await editor.wheelInLine("Size", -steps);
      expect(await editor.rangeOf("Size"), `${steps} steps the other way`).not.toBe(was);
      await editor.press("Show all of Size");
      expect(await editor.rangeOf("Size")).toBe(was);
    }
    expect((await editor.project()) === project, "only for looking").toBe(true);
  });

  test("the speed is pulled at a point of the path, and chosen from a list", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    await editor.moveOver("Red", 48, [0.25, 0.7]);
    await editor.moveOver("Red", 96, [0.7, 0.75]);
    await editor.enter("move");
    await editor.toStart();
    await editor.chooseNamed("Red");
    await editor.press("Lines of Red");
    const middle = async () =>
      (await editor.keysIn("Speed")).find((is) => is.endsWith("00:00:02:00")) ?? "";
    const was = await middle();
    expect(was, "the control").toContain("Speed");
    await changes(
      editor,
      "pulled down",
      async () => editor.pullKey(await middle(), 0, -12),
      async () => {
        expect(await middle()).not.toBe(was);
      },
    );
    await editor.pressKey(await middle());
    for (const one of (await editor.choices("How fast")).map((one) => one.trim()).slice(1, 4))
      await editor.pick("How fast", one);
    expect(await editor.canPress("Copy keys"), "a speed is no key of a value").toBe(false);
  });

  test("a diamond in the row takes along what is said then", async ({ editor }) => {
    await sized(editor);
    expect(await editor.framesOf("Red"), "the control").toEqual([0, 24, 48]);
    await changes(
      editor,
      "the diamond",
      () => editor.pullPoint("Red", 2, 12),
      async () => {
        expect(await editor.framesOf("Red")).toEqual([0, 36, 48]);
      },
    );
  });

  test("a color over time is a band, and its key goes to another moment", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    await editor.toStart();
    await editor.unfold("All that can change");
    await editor.tick("Color over time");
    await editor.goToFrame(24);
    await editor.type("Color", "#10d010");
    await editor.toStart();
    await editor.press("Lines of Red");
    const [, second = ""] = await editor.keysIn("Color");
    expect(second, "the control").toContain("at 00:00:01:00");
    await changes(
      editor,
      "later",
      () => editor.pullKey(second, 24, 0),
      async () => {
        expect((await editor.keysIn("Color"))[1]).toContain("at 00:00:02:00");
      },
    );
  });
});
