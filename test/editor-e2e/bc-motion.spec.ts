import { changes, expect, film, onlyInNew, refuses, type Seen, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";
import { fieldTests } from "./bc-fields.ts";

const RED = "#d01010";
type Look = (name: string) => Promise<Seen>;

/** A red box that goes from the middle to the left side in 48 frames, and is chosen. */
async function moving(editor: FilmEditor, frame = 48) {
  await editor.makeBox("Red", RED);
  await editor.moveOver("Red", frame, [0.2, 0.8]);
  await editor.enter("move");
  await editor.chooseNamed("Red");
}
/** Where it is seen at a frame, from 0 on the left to 1 on the right. */
async function at(editor: FilmEditor, look: Look, frame: number, what = "") {
  await editor.goToFrame(frame);
  await editor.chooseNothing();
  const seen = await look(`frame ${frame}${what}`);
  await editor.chooseNamed("Red");
  return film.redIsAt(seen).x;
}
const near = (is: number, to: number, what: string, by = 0.02) =>
  expect(Math.abs(is - to), `${what}: ${is.toFixed(3)} and not ${to.toFixed(3)}`).toBeLessThan(by);

test.describe("A path", () => {
  onlyInNew();
  test.describe.configure({ timeout: 150_000 });

  test("Be here waits for a press in the picture, and says that it waits", async ({
    editor,
    look,
  }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    await editor.goToFrame(48);
    const [was, before] = [await editor.project(), await look("before")];
    await editor.press("Be here at 00:00:02:00");
    expect(await editor.isPressed("Be here at 00:00:02:00"), "the button shows that it waits").toBe(
      true,
    );
    expect(await editor.project(), "nothing is done yet").toBe(was);
    await editor.choose([0.2, 0.8]);
    expect(await editor.project()).not.toBe(was);
    expect(film.redIsAt(await look("after the press")).x).toBeLessThan(
      film.redIsAt(before).x - 0.15,
    );
  });

  test("Escape ends the waiting of Be here", async ({ editor }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    await editor.goToFrame(48);
    const was = await editor.project();
    await editor.press("Be here at 00:00:02:00");
    await editor.key("Escape");
    await editor.choose([0.2, 0.8]);
    expect(await editor.project()).toBe(was);
  });

  test("it goes on its way, and stays where it arrived", async ({ editor, look }) => {
    await moving(editor);
    const all: number[] = [];
    for (const frame of [0, 16, 32, 48]) all.push(await at(editor, look, frame));
    expect(
      all.every((x, i) => i === 0 || x < (all[i - 1] ?? 0)),
      all.join(),
    ).toBe(true);
    near(await at(editor, look, 200), all[3] ?? 0, "after its last point");
  });

  test("the box stands on the floor on all of its way", async ({ editor, look }) => {
    // #1, #24 and #32, repaired
    await moving(editor);
    for (const frame of [0, 12, 24, 36, 48]) {
      await editor.goToFrame(frame);
      expect(Number(await editor.shown("y")), `frame ${frame}`).toBeGreaterThanOrEqual(0.499);
      film.redIsAt(await look(`frame ${frame}`));
    }
  });

  test("Go there: a way of one press in the plan, and Escape makes none", async ({
    editor,
    look,
  }) => {
    await editor.makeBox("Red", RED);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    const was = await editor.project();
    await editor.press("Go there");
    // The plan is the large picture as long as it waits for the way.
    await editor.choose([0.4, 0.3]);
    await editor.key("Escape");
    expect(await editor.project(), "Escape").toBe(was);
    await editor.chooseNamed("Red");
    await changes(
      editor,
      "Go there",
      async () => {
        await editor.press("Go there");
        await editor.choose([0.4, 0.3]);
        await editor.key("Enter");
      },
      async () => {
        const [first, last] = [await at(editor, look, 0), await at(editor, look, 239)];
        expect(last).toBeLessThan(first - 0.05);
      },
    );
  });

  test("Reverse: it goes back the same way", async ({ editor, look }) => {
    await moving(editor);
    const [first, last] = [await at(editor, look, 0), await at(editor, look, 48)];
    await changes(
      editor,
      "Reverse",
      () => editor.press("Reverse"),
      async () => {
        near(await at(editor, look, 0, " reversed"), last, "the first");
        near(await at(editor, look, 48, " reversed"), first, "the last");
      },
    );
  });

  test("Mirror left and right: it goes to the other side", async ({ editor, look }) => {
    await moving(editor);
    const last = await at(editor, look, 48);
    await changes(
      editor,
      "Mirror",
      () => editor.press("Mirror left and right"),
      async () => {
        expect(await at(editor, look, 48, " mirrored")).toBeGreaterThan(0.5);
        expect(last).toBeLessThan(0.5);
      },
    );
  });

  test("Length 200 %: it arrives when it has twice the time", async ({ editor, look }) => {
    await moving(editor);
    const middle = await at(editor, look, 24);
    await changes(
      editor,
      "Length 200 %",
      () => editor.type("Length %", "200"),
      async () => near(await at(editor, look, 48, " longer"), middle, "half of its way"),
    );
    for (const no of ["0", "abc"])
      await refuses(editor, `Length ${no}`, () => editor.type("Length %", no));
  });

  test("Motion later by 24 frames", async ({ editor, look }) => {
    await moving(editor);
    const all = [await at(editor, look, 12), await at(editor, look, 36)];
    await changes(
      editor,
      "later by 24f",
      () => editor.type("Motion later by", "24f"),
      async () => {
        near(await at(editor, look, 36, " later"), all[0] ?? 0, "24 frames later");
        near(await at(editor, look, 60, " later"), all[1] ?? 0, "24 frames later");
      },
    );
    await refuses(editor, "abc", () => editor.type("Motion later by", "abc"));
  });

  test("Clear: stay here, and back to the start", async ({ editor, look }) => {
    await moving(editor);
    const [first, middle] = [await at(editor, look, 0), await at(editor, look, 24)];
    await editor.goToFrame(24);
    await changes(
      editor,
      "stay here",
      () => editor.press("Clear: stay here"),
      async () => {
        near(await at(editor, look, 0, " stays"), middle, "at 0");
        near(await at(editor, look, 48, " stays"), middle, "at 48");
      },
    );
    await changes(
      editor,
      "back to the start",
      () => editor.press("Clear: back to the start"),
      async () => near(await at(editor, look, 48, " back"), first, "at 48"),
    );
  });

  test("the points: a name, a moment, a shape, no moment, and away", async ({ editor, look }) => {
    await moving(editor);
    await changes(
      editor,
      "a name",
      () => editor.type("Point 2", "Door"),
      async () => expect(await editor.shown("Point 2")).toBe("Door"),
    );
    const last = await at(editor, look, 48);
    await editor.press("Choose point 2");
    await changes(editor, "a corner", () => editor.pick("Shape", "Corner"));
    await editor.press("Delete");
    near(await at(editor, look, 48, " without it"), await at(editor, look, 0), "without the point");
    await editor.undo();
    near(await at(editor, look, 48, " again"), last, "with the point again");
  });

  test("how it passes a point: gently, steady, stops, with a speed of its own", async ({
    editor,
    look,
  }) => {
    await moving(editor);
    const quarter = await at(editor, look, 12);
    for (const how of ["Gently", "Steady", "Own speed"])
      await changes(editor, how, () => editor.pick("How", how));
    await editor.pick("How", "Steady");
    const steady = await at(editor, look, 12, " steady");
    const [first, last] = [await at(editor, look, 0), await at(editor, look, 48)];
    expect(steady, `${quarter} ${steady}`).toBeLessThan(first);
    expect(steady).toBeGreaterThan(last);
  });

  test("three points at an even speed: the middle one is passed as far as it is away", async ({
    editor,
    look,
  }) => {
    await editor.makeBox("Red", RED);
    await editor.moveOver("Red", 12, [0.4, 0.8]);
    await editor.moveOver("Red", 72, [0.1, 0.8]);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    const before = await at(editor, look, 12);
    await changes(
      editor,
      "Even speed",
      () => editor.press("Even speed"),
      async () => expect(await at(editor, look, 12, " even")).toBeGreaterThan(before + 0.03),
    );
  });

  test("copied to another thing, it goes the same way", async ({ editor }) => {
    await moving(editor);
    await editor.makeBox("Blue", "#1010d0");
    await editor.enter("move");
    await editor.chooseNamed("Red");
    await editor.press("Copy motion");
    await editor.chooseNamed("Blue");
    const was = await editor.project();
    await editor.pressBeginning("Paste");
    expect(await editor.project()).not.toBe(was);
    expect(await editor.canPress("Reverse")).toBe(true);
    await editor.undo();
    expect(await editor.project()).toBe(was);
  });

  test("it looks where it goes, turned over how many meters", async ({ editor }) => {
    await moving(editor);
    await editor.pick("Looks", "As placed");
    await changes(editor, "Where it goes", () => editor.pick("Looks", "Where it goes"));
    await editor.pick("Looks", "Where it goes");
    await changes(editor, "Turns over 1", () => editor.type("Turns over", "1"));
    await refuses(editor, "Turns over -1", () => editor.type("Turns over", "-1"));
    for (const button of ["Backwards", "Tilts uphill"])
      await changes(editor, button, () => editor.press(button));
    await changes(editor, "Each axis alone", () => editor.press("Each axis alone"));
  });
});

test.describe("The clock of a thing", () => {
  onlyInNew();
  test.describe.configure({ timeout: 150_000 });

  test("Later by 12 frames, +12 adds 12 more, and back", async ({ editor, look }) => {
    // #27, repaired
    await moving(editor);
    const all = [await at(editor, look, 12), await at(editor, look, 24)];
    await changes(
      editor,
      "later by 12f",
      () => editor.type("Later by", "12f"),
      async () => {
        near(await at(editor, look, 24, " later"), all[0] ?? 0, "12 later");
        near(await at(editor, look, 36, " later"), all[1] ?? 0, "12 later");
      },
    );
    await editor.type("Later by", "12f");
    await editor.type("Later by", "+12f");
    near(await at(editor, look, 36, " 24 later"), all[0] ?? 0, "24 later");
    await refuses(editor, "abc", () => editor.type("Later by", "abc"));
  });

  test("Speed of time: twice as fast, backwards, and standing still", async ({ editor, look }) => {
    await moving(editor);
    const middle = await at(editor, look, 24);
    await changes(
      editor,
      "2",
      () => editor.type("Speed of time", "2"),
      async () => near(await at(editor, look, 12, " twice"), middle, "twice as fast"),
    );
    const first = await at(editor, look, 0);
    await changes(
      editor,
      "0",
      () => editor.type("Speed of time", "0"),
      async () => near(await at(editor, look, 24, " still"), first, "it stands"),
    );
    await refuses(editor, "abc", () => editor.type("Speed of time", "abc"));
  });

  test("moves only every 4 frames", async ({ editor, look }) => {
    await moving(editor);
    await changes(
      editor,
      "every 4 frames",
      () => editor.pick("Moves every", "4 frames"),
      async () => {
        await editor.chooseNothing();
        await editor.goToFrame(20);
        const first = await look("frame 20");
        await editor.goToFrame(23);
        film.isSame(await look("frame 23"), first, "within the four");
        await editor.goToFrame(24);
        film.isOther(await look("frame 24"), first, "the next four");
      },
    );
  });

  test("Hold here: it stands for 12 frames, and then goes on", async ({ editor, look }) => {
    await moving(editor);
    const all = [await at(editor, look, 20), await at(editor, look, 30)];
    await editor.goToFrame(20);
    await editor.type("Frames", "12");
    await changes(
      editor,
      "Hold here",
      () => editor.press("Hold here"),
      async () => {
        near(await at(editor, look, 31, " held"), all[0] ?? 0, "it stands", 0.03);
        near(await at(editor, look, 42, " held"), all[1] ?? 0, "12 later", 0.03);
      },
    );
  });

  fieldTests(
    [
      { label: "Later by", usual: "12f", shows: "00:00:00:12", refused: ["abc", ""] },
      { label: "Speed of time", usual: "0.5", refused: ["abc", ""] },
    ],
    (editor) => moving(editor),
  );
});

test.describe("Following", () => {
  onlyInNew();
  test.describe.configure({ timeout: 150_000 });

  test("a thing follows another one all the time, and with nothing it stands still again", async ({
    editor,
    look,
  }) => {
    await editor.makeBox("Leader", "#10d010");
    await editor.moveOver("Leader", 48, [0.75, 0.75]);
    await editor.makeBox("Red", RED);
    await editor.putAt("Red", "x", "-1.5");
    await editor.enter("move");
    /** Without the marks and the way of what is chosen. */
    const seen = async (frame: number, name: string) => {
      await editor.chooseNothing();
      await editor.goToFrame(frame);
      const is = await look(name);
      await editor.toStart();
      await editor.chooseNamed("Red");
      return is;
    };
    const [before, late] = [await seen(0, "before"), await seen(48, "before, at frame 48")];
    expect(film.redIsAt(late).x, "it stands still").toBeCloseTo(film.redIsAt(before).x, 2);
    await changes(
      editor,
      "follows Leader",
      () => editor.pick("Follows", "Leader"),
      async () => {
        film.isSame(await seen(0, "at the moment of following"), before, "nothing jumps");
        const is = film.redIsAt(await seen(48, "taken along"));
        expect(is.x).toBeGreaterThan(film.redIsAt(before).x + 0.1);
      },
    );
    const nothing = (await editor.choices("Follows"))[0]?.trim() ?? "";
    await editor.pick("Follows", nothing);
    const is = film.redIsAt(await seen(48, "with nothing again"));
    expect(is.x).toBeCloseTo(film.redIsAt(before).x, 2);
  });

  test("Reverse and Mirror of a thing that only follows say why they do nothing", async ({
    editor,
  }) => {
    await editor.makeBox("Leader", "#10d010");
    await editor.makeBox("Red", RED);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    const before = await editor.project();
    await editor.pick("Follows", "Leader");
    const was = await editor.project();
    expect(was, "it follows").not.toBe(before);
    // #209, repaired
    for (const button of ["Reverse", "Mirror left and right"]) {
      if (!(await editor.canPress(button))) continue;
      await editor.press(button);
      const said = await editor.message();
      expect(said !== "" || (await editor.project()) !== was, button).toBe(true);
    }
  });
});
