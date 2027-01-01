import { changes, covers, expect, film, onlyInNew, type Seen, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";
import { fieldTests } from "./bc-fields.ts";
import type { Spot } from "./editor.ts";

const RED = "#d01010";
/** A red box with a way of three points, which is chosen. */
async function three(editor: FilmEditor) {
  await editor.makeBox("Red", RED);
  await editor.moveOver("Red", 48, [0.25, 0.7]);
  await editor.moveOver("Red", 96, [0.7, 0.75]);
  await editor.enter("move");
  await editor.chooseNamed("Red");
}
/** The points of the picture where the way is drawn, in parts of it. */
function drawn(seen: Seen): Spot[] {
  const all: Spot[] = [];
  for (let i = 0; i < 160 * 90; i++) {
    const [r = 0, g = 0, b = 0] = seen.rgb.slice(i * 3, i * 3 + 3);
    if (r > 170 && g > 90 && g < 200 && b < 90)
      all.push([((i % 160) + 0.5) / 160, (Math.floor(i / 160) + 0.5) / 90]);
  }
  return all;
}

test.describe("The numbers of the points", () => {
  onlyInNew();
  const second = async (editor: FilmEditor) => {
    await three(editor);
    await editor.press("Choose point 2");
  };
  const stops = async (editor: FilmEditor) => {
    await second(editor);
    await editor.pick("2: How", "Stops");
  };
  const own = async (editor: FilmEditor) => {
    await second(editor);
    await editor.pick("2: How", "Own speed");
  };
  const none = ["abc", ""];
  fieldTests(
    [
      { label: "2: Arrives", usual: "24f", shows: "00:00:01:00", refused: ["abc"], pull: 0 },
      { label: "2: Takes", usual: "36f", shows: "00:00:01:12", refused: none },
      { label: "2: Speed", usual: "9", shows: "9.0", refused: none },
      { label: "Usual speed", usual: "7.2", refused: [...none, "-1"] },
    ],
    second,
  );
  fieldTests(
    [{ label: "2: Stays", usual: "12f", shows: "00:00:00:12", refused: [...none, "-00:00:00:05"] }],
    stops,
  );
  fieldTests(
    [
      { label: "2: In", usual: "5", shows: "5.0", refused: none },
      { label: "2: Out", usual: "5", shows: "5.0", refused: none },
    ],
    own,
  );
});

test.describe("Points by hand", () => {
  onlyInNew();
  test.describe.configure({ timeout: 200_000 });

  test("a point pulled in the picture goes there, and only the way changes", async ({
    editor,
    look,
  }) => {
    covers("motion.movePoints");
    await three(editor);
    await editor.goToFrame(48);
    // Without the marks of what is chosen, or its middle is not where the point is.
    await editor.chooseNothing();
    const at = film.redIsAt(await look("at its second point"));
    await editor.toStart();
    await editor.chooseNamed("Red");
    // The second point is the one that is furthest to the left, and its mark is some pixels wide.
    // Right beside it stands the one of the line, where a pull would make a new point.
    const way = drawn(await look("the way"));
    const left = Math.min(...way.map(([x]) => x));
    const mark = way.filter(([x]) => x <= left + 1.5 / 160);
    const mean = (n: 0 | 1) => mark.reduce((sum, spot) => sum + spot[n], 0) / mark.length;
    const count = await editor.countOf("Choose point");
    await changes(
      editor,
      "pulled",
      () => editor.drag([mean(0), mean(1)], [0, -40]),
      async () => {
        expect(await editor.countOf("Choose point"), "no new point").toBe(count);
        await editor.chooseNothing();
        await editor.goToFrame(48);
        const is = film.redIsAt(await look("its second point now"));
        expect(is.y).toBeLessThan(at.y - 0.04);
      },
    );
  });

  test("the line pulled between two points gets a new point", async ({ editor, look }) => {
    covers("motion.insertPoint");
    await three(editor);
    await editor.toStart();
    await editor.chooseNamed("Red");
    const count = await editor.countOf("Choose point");
    const line = drawn(await look("the line"));
    expect(line.length, "the way is drawn").toBeGreaterThan(20);
    await editor.goToFrame(48);
    const second = film.redIsAt(await look("its second point"));
    await editor.toStart();
    const first = film.redIsAt(await look("its first point"));
    const middle = (second.x + first.x) / 2;
    const [spot = [0.5, 0.5] as Spot] = line.sort(
      (a, b) => Math.abs(a[0] - middle) - Math.abs(b[0] - middle),
    );
    await editor.chooseNamed("Red");
    await changes(
      editor,
      "the line pulled",
      () => editor.dragFrom(spot, [0, 40]),
      async () => {
        await editor.chooseNamed("Red");
        expect(await editor.countOf("Choose point")).toBe(count + 1);
      },
    );
  });

  test("without a time a point only bends the way", async ({ editor, look }) => {
    await three(editor);
    await editor.press("Choose point 2");
    await editor.goToFrame(96);
    const last = film.redIsAt(await look("its last point")).x;
    await changes(
      editor,
      "Take its time away",
      () => editor.press("Take its time away"),
      async () => {
        expect(await editor.isSaid("bends only")).toBe(true);
        await editor.goToFrame(96);
        expect(Math.abs(film.redIsAt(await look("its last point still")).x - last)).toBeLessThan(
          0.02,
        );
      },
    );
  });

  test("each axis alone and again as a path: it goes the same way", async ({ editor, look }) => {
    await three(editor);
    const seen: Seen[] = [];
    for (const frame of [24, 48, 72]) {
      await editor.goToFrame(frame);
      seen.push(await look(`frame ${frame}`));
    }
    const same = async (what: string) => {
      for (const [i, frame] of [24, 48, 72].entries()) {
        await editor.goToFrame(frame);
        const [is, was] = [
          film.redIsAt(await look(`${frame} ${what}`)),
          film.redIsAt(seen[i] as Seen),
        ];
        expect(Math.abs(is.x - was.x), `${what}, frame ${frame}`).toBeLessThan(0.02);
        expect(Math.abs(is.y - was.y), `${what}, frame ${frame}`).toBeLessThan(0.02);
      }
    };
    await editor.unfold("Precisely");
    await editor.press("How close?");
    expect(await editor.message()).toMatch(/keys, at most/);
    await changes(
      editor,
      "Each axis alone",
      () => editor.press("Each axis alone"),
      () => same("each axis"),
    );
    await editor.press("Each axis alone");
    await changes(
      editor,
      "As a path",
      () => editor.press("As a path"),
      () => same("as a path"),
    );
  });

  test("Order of turning: the numbers change, and the box looks the same or says that it does not", async ({
    editor,
    look,
  }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    await editor.type("turn y", "30");
    await editor.type("turn x", "20");
    const before = await look("before");
    await editor.unfold("Precisely");
    for (let i = 0; i < 6; i++) {
      const names = await editor.choices("Order of turning");
      if (names[i] === (await editor.chosen("Order of turning"))) continue;
      await changes(editor, names[i] ?? "", () => editor.pick("Order of turning", i));
    }
    film.isSame(await look("after all of them"), before);
  });

  test("how a value goes on: straight, a step, a jump, by hand", async ({ editor, look }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    await editor.tick("Size over time");
    await editor.goToFrame(48);
    await editor.type("Size", "2");
    const sizeAt = async (frame: number, what: string) => {
      await editor.goToFrame(frame);
      return film.redIsAt(await look(`${what}, frame ${frame}`)).size;
    };
    const [small, large] = [await sizeAt(0, "auto"), await sizeAt(48, "auto")];
    expect(large).toBeGreaterThan(small * 1.5);
    for (const [shape, frame, to] of [
      ["Step", 47, small],
      ["Jump", 1, undefined],
      ["Straight", 47, undefined],
      ["By hand", 47, undefined],
    ] as const) {
      await editor.goToFrame(0);
      await changes(
        editor,
        shape,
        () => editor.pick("Size goes on", shape),
        async () => {
          const is = await sizeAt(frame, shape);
          if (to !== undefined) expect(Math.abs(is - to)).toBeLessThan(small * 0.1);
        },
      );
    }
  });

  test("a key of a value: taken away, set again, and gone to", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    await editor.toStart();
    await editor.tick("Size over time");
    await editor.goToFrame(48);
    await editor.press("Size: key here");
    await editor.press("Size: previous key");
    expect(await editor.frame()).toBe(0);
    await editor.press("Size: next key");
    expect(await editor.frame()).toBe(48);
    await changes(editor, "take this key away", () => editor.press("Size: take this key away"));
  });
});

test.describe("What a project is made of", () => {
  onlyInNew();
  test.describe.configure({ timeout: 200_000 });

  test("project.rename: the name on the page, the list and the file follow", async ({ editor }) => {
    covers("project.rename");
    await changes(
      editor,
      "a name",
      () => editor.command("project.rename", { name: "Winter" }),
      async () => expect(await editor.name()).toBe("Winter"),
    );
    await editor.command("project.rename", { name: "Winter" });
    expect((await editor.download()).name).toContain("Winter");
    const was = await editor.project();
    const said = JSON.stringify(await editor.command("project.rename", { name: "" }));
    expect(said, "an empty name is refused").not.toContain("Done");
    expect(await editor.project()).toBe(was);
  });

  test("the example opens, and is another project than the one before", async ({ editor }) => {
    const name = await editor.name();
    await editor.openExample();
    expect(await editor.name()).not.toBe(name);
    expect((await editor.shots()).length).toBeGreaterThan(2);
  });

  test("a photo on the box is seen, and undo takes it away", async ({ editor, look }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("place");
    await editor.chooseNamed("Red");
    const before = await look("before");
    await changes(
      editor,
      "a photo",
      () => editor.addPhoto("Picture for base_color", "stripes.png"),
      async () => {
        const is = await look("with the photo");
        film.isOther(is, before);
      },
    );
  });

  test("Visible and Throws a shadow", async ({ editor, look }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    const before = await look("before");
    await changes(
      editor,
      "Throws a shadow",
      () => editor.tick("Throws a shadow"),
      async () => film.isOther(await look("without a shadow"), before),
    );
    await changes(
      editor,
      "Visible",
      () => editor.tick("Visible"),
      async () => film.isOther(await look("not seen"), before),
    );
  });
});
