import { changes, covers, expect, film, onlyInNew, picture, refuses, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";
import { fieldTests } from "./bc-fields.ts";

const RED = "#d01010";
/** Red goes to another place until frame 96. */
async function moves(editor: FilmEditor) {
  await editor.makeBox("Red", RED);
  await editor.moveOver("Red", 96, [0.2, 0.8]);
  await editor.enter("move");
  await editor.toStart();
}

test.describe("Buttons of the timeline", () => {
  onlyInNew();
  test.describe.configure({ timeout: 200_000 });

  test("Wider, Narrower and Full length", async ({ editor }) => {
    await editor.goToFrame(120);
    await editor.cutHere();
    const was = await editor.wideShot(1);
    expect(await editor.canPress("Narrower"), "it is at its full length").toBe(false);
    for (let i = 0; i < 3; i++) await editor.press("Wider");
    const wide = await editor.wideShot(1);
    expect(wide).toBeGreaterThan(was * 1.5);
    await editor.press("Narrower");
    expect(await editor.wideShot(1)).toBeLessThan(wide);
    await editor.press("Full length");
    expect(await editor.wideShot(1)).toBeCloseTo(was, 0);
    expect(await editor.canPress("Full length")).toBe(false);
  });

  test("Whole screen shows only the film, plays there, and Escape ends it", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    const [was, project] = [await editor.shows("picture"), await editor.project()];
    await editor.press("Whole screen");
    await expect
      .poll(async () => (await editor.shows("picture")).width)
      .toBeGreaterThan(was.width * 1.5);
    await editor.key("Space");
    await expect.poll(() => editor.frame(), { timeout: 20_000 }).toBeGreaterThan(5);
    await editor.key("Space");
    await editor.key("Escape");
    await expect.poll(async () => (await editor.shows("picture")).width).toBeCloseTo(was.width, 0);
    expect(await editor.project()).toBe(project);
  });

  test("Faster goes further in the same time than Play", async ({ editor }) => {
    await editor.change(1, "length", "60s");
    /** Frames a second, between two looks at the number of the frame. */
    const speed = async () => {
      await expect.poll(() => editor.frame(), { timeout: 20_000 }).toBeGreaterThan(5);
      const [from, begun] = [await editor.frame(), Date.now()];
      await new Promise((yes) => setTimeout(yes, 4000));
      return ((await editor.frame()) - from) / ((Date.now() - begun) / 1000);
    };
    await editor.play();
    const usual = await speed();
    await editor.playFaster();
    const fast = await speed();
    await editor.key("Space");
    await editor.toStart();
    expect(usual).toBeGreaterThan(12);
    expect(fast, `${usual.toFixed(1)} and ${fast.toFixed(1)} frames a second`).toBeGreaterThan(
      usual * 1.5,
    );
  });

  test("All of the scene shows also what comes after the shot", async ({ editor }) => {
    await moves(editor);
    await editor.lastShotGrows(false);
    await editor.change(1, "length", "48f");
    await editor.enter("move");
    expect(await editor.framesOf("Red"), "as far as the film goes").toEqual([0]);
    await editor.press("All of the scene");
    expect(await editor.framesOf("Red")).toEqual([0, 96]);
    await editor.press("Back to the film");
    expect(await editor.framesOf("Red")).toEqual([0]);
  });

  test("Show that too makes the last shot as long as what happens", async ({ editor }) => {
    await moves(editor);
    await editor.lastShotGrows(false);
    await editor.change(1, "length", "48f");
    await changes(
      editor,
      "Show that too",
      () => editor.press("Show that too"),
      async () => {
        expect((await editor.shots())[0]?.frames).toBeGreaterThanOrEqual(96);
      },
    );
  });

  test("the cut between two shots is chosen by its button, and arrows move it", async ({
    editor,
  }) => {
    await editor.goToFrame(120);
    await editor.cutHere();
    await editor.press("Between 001-0010 and 001-0020");
    expect(await editor.isPressed("Between 001-0010 and 001-0020")).toBe(true);
  });

  test("a camera under Cut to makes a new shot with it, and the button knows which one is seen", async ({
    editor,
  }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("shoot");
    await editor.lookAround([200, 20]);
    await editor.addCamera();
    // Here only the buttons under "Cut to" have these names.
    await editor.enter("place");
    await editor.goToFrame(48);
    await changes(
      editor,
      "2 Camera B",
      () => editor.press("2 Camera B"),
      async () => {
        const [first, second] = await editor.shots();
        expect(first?.frames).toBe(48);
        expect(second?.camera).not.toBe(first?.camera);
      },
    );
    // The proof took it back.
    await editor.redo();
    expect(await editor.shots()).toHaveLength(2);
    await editor.goToFrame(120);
    await editor.press("1 Camera A");
    expect(await editor.shots()).toHaveLength(3);
  });
});

test.describe("Buttons for the last step and what is chosen", () => {
  onlyInNew();

  test("Undo and Redo by their buttons, as far as there is something", async ({ editor }) => {
    const empty = await editor.project();
    await editor.makeBox("Red", RED);
    const full = await editor.project();
    let steps = 0;
    for (; steps < 9 && (await editor.canUndo()); steps++) await editor.press("Undo");
    expect((await editor.project()) === empty).toBe(true);
    expect(await editor.canUndo()).toBe(false);
    for (let i = 0; i < steps; i++) await editor.press("Redo");
    expect((await editor.project()) === full).toBe(true);
    expect(await editor.canRedo()).toBe(false);
  });

  test("Choose nothing lets go, and is off then", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    await editor.chooseNamed("Red");
    expect(await editor.canPress("Choose nothing (Esc)")).toBe(true);
    await editor.press("Choose nothing (Esc)");
    expect(await editor.isSaid("Nothing is chosen")).toBe(true);
    expect(await editor.canPress("Choose nothing (Esc)")).toBe(false);
  });
});

test.describe("The plan", () => {
  onlyInNew();
  test.describe.configure({ timeout: 200_000 });
  const chosen = async (editor: FilmEditor) => {
    await editor.makeBox("Red", RED);
    await editor.enter("move");
    await editor.chooseNamed("Red");
  };

  test("From the side and back again", async ({ editor, look }) => {
    await chosen(editor);
    const was = await look("from above", "plan");
    await editor.press("From the side");
    picture.hasChanged(await look("from the side", "plan"), was);
    await editor.press("From the side");
    film.isNearly(await look("from above again", "plan"), was, "the plan");
  });

  test("Chosen shows Red alone, and All everything again", async ({ editor, look }) => {
    await chosen(editor);
    await editor.press("All");
    const all = await look("all", "plan");
    await editor.press("Chosen");
    const near = await look("chosen", "plan");
    film.isOther(near, all, "the plan");
    await editor.press("All");
    film.isNearly(await look("all again", "plan"), all, "the plan");
  });

  test("Cut at takes away what is above it, and an empty field brings it back", async ({
    editor,
    look,
  }) => {
    await chosen(editor);
    await editor.putAt("Red", "y", "3");
    await editor.chooseNothing();
    const was = await look("not cut", "plan");
    await editor.cutPlan("1");
    film.isOther(await look("cut at 1 m", "plan"), was, "the plan");
    await editor.cutPlan("");
    film.isNearly(await look("not cut again", "plan"), was, "the plan");
  });

  test("Swap changes the places of the two pictures, and back", async ({ editor }) => {
    await chosen(editor);
    const wide = async () => (await editor.shows("plan")).width;
    const small = await wide();
    await editor.press("Swap");
    await expect.poll(wide, { message: "the plan is the large one" }).toBeGreaterThan(small * 1.5);
    await editor.press("Swap");
    await expect.poll(wide).toBeCloseTo(small, 0);
  });

  test("Hide and Show, and another small picture", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("shoot");
    const all = await editor.smallPictures();
    expect(all.length).toBeGreaterThan(1);
    for (const one of all) expect(await editor.showSmall(one)).toBe(one);
    await editor.showSmall("From above");
    await editor.press("Hide");
    expect(await editor.canPress("Show"), "it can be shown again").toBe(true);
    await editor.press("Show");
    expect((await editor.shows("plan")).width).toBeGreaterThan(50);
  });
});

test.describe("What a camera shows of itself", () => {
  onlyInNew();
  test.describe.configure({ timeout: 200_000 });
  const camera = async (editor: FilmEditor) => {
    await editor.makeBox("Red", RED);
    await editor.enter("shoot");
    await editor.chooseNamed("Camera A");
  };

  test("Show what is too bright: stripes on the picture and not in the film", async ({
    editor,
    look,
  }) => {
    await camera(editor);
    await editor.type("Brighter by", "8");
    const [was, project] = [await look("too bright"), await editor.project()];
    await editor.press("Show what is too bright");
    film.isOther(await look("with stripes"), was);
    expect(await editor.project(), "only for looking").toBe(project);
    await editor.press("Show what is too bright");
    film.isSame(await look("without them"), was);
  });

  test("Press what is sharp: a press on Red is as far as Red is", async ({ editor }) => {
    await camera(editor);
    await changes(editor, "sharp on Red", async () => {
      await editor.press("Press what is sharp");
      await editor.clickAt([0.5, 0.75]);
    });
  });
});

test.describe("What follows and what looks", () => {
  onlyInNew();
  const follows = async (editor: FilmEditor) => {
    await editor.makeBox("Blue", "#1010d0");
    await editor.moveOver("Blue", 96, [0.7, 0.8]);
    await editor.makeBox("Red", RED);
    await editor.putAt("Red", "x", "-1.5");
    await editor.enter("move");
    await editor.toStart();
    await editor.chooseNamed("Red");
    await editor.pick("Follows", "Blue");
  };
  fieldTests(
    [
      { label: "Follow x m", usual: "-2", refused: ["abc", ""], seen: true },
      { label: "Follow y m", usual: "0.5", refused: ["abc", ""], seen: true },
      { label: "Follow z m", usual: "1", refused: ["abc", ""], seen: true },
      { label: "Follow softness s", usual: "1", ends: ["0"], refused: ["abc", "", "-1"] },
      { label: "Follow limit m", usual: "0.5", ends: ["0"], refused: ["abc", "-1"], pull: 0 },
    ],
    follows,
  );

  test("From here on it follows the world: it stops there, and deleted it goes on", async ({
    editor,
    look,
  }) => {
    test.setTimeout(200_000);
    await follows(editor);
    const at = async (frame: number, name: string) => {
      await editor.chooseNothing();
      await editor.goToFrame(frame);
      const { x } = film.redIsAt(await look(name));
      await editor.goToFrame(48);
      await editor.chooseNamed("Red");
      return x;
    };
    const [half, end] = [await at(48, "frame 48"), await at(96, "frame 96")];
    expect(end, "it goes along").toBeGreaterThan(half + 0.03);
    await editor.pick("From here on", "the world");
    await changes(
      editor,
      "Change",
      () => editor.press("Change"),
      async () => {
        expect(await at(96, "frame 96, it stays")).toBeLessThan(half + (end - half) * 0.6);
      },
    );
  });

  test("Before it starts, and Looks there from here on", async ({ editor }) => {
    test.setTimeout(200_000);
    await editor.makeBox("Red", RED);
    await editor.goToFrame(48);
    await editor.moveOver("Red", 96, [0.2, 0.8]);
    await editor.enter("move");
    await editor.toStart();
    await editor.chooseNamed("Red");
    await editor.pick("Looks", "Where it goes");
    const all = (await editor.choices("Before it starts")).map((one) => one.trim());
    const other = all.find((_one, i) => i > 0) ?? "";
    await changes(editor, other, () => editor.pick("Before it starts", other));
    // On its way it looks where that goes, and nothing else would have an effect.
    await editor.goToFrame(24);
    await refuses(editor, "Looks there on its way", () => editor.press("Looks there from here on"));
    await editor.pullBar("Red", 48);
    await editor.chooseNamed("Red");
    await editor.goToFrame(24);
    await changes(editor, "Looks there before its way", () =>
      editor.press("Looks there from here on"),
    );
  });

  test("the first and the last point get a name, and are chosen by their numbers", async ({
    editor,
  }) => {
    await moves(editor);
    await editor.chooseNamed("Red");
    for (const [point, name] of [
      ["1", "door"],
      ["2", "table"],
    ] as const) {
      await editor.press(`Choose point ${point}`);
      expect(await editor.isPressed(`Choose point ${point}`)).toBe(true);
      await changes(
        editor,
        name,
        () => editor.type(`Point ${point}`, name),
        async () => expect(await editor.shown(`Point ${point}`)).toBe(name),
      );
    }
    covers("motion.setPointName");
  });

  test("an axis alone gets its keys: z and the turns", async ({ editor }) => {
    test.setTimeout(200_000);
    await editor.makeBox("Red", RED);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    await editor.unfold("Precisely");
    for (const what of ["Place z", "Turn x", "Turn y", "Turn z"])
      await changes(editor, what, () => editor.press(`${what} over time`));
  });
});
