import { covers, expect, film, known, onlyInNew, test } from "./bc-app.ts";

const RED = "#d01010";
const frames = (all: { frames: number }[]) => all.map((shot) => shot.frames);

test.describe("Shots in the timeline", () => {
  onlyInNew();

  test("a new shot comes behind the others, and goes again", async ({ editor }) => {
    const [first] = await editor.shots();
    await editor.addShot();
    const two = await editor.shots();
    expect(two).toHaveLength(2);
    expect(two[0]).toEqual(first);
    expect(two[1]?.frames).toBeGreaterThan(0);
    await editor.undo();
    expect(await editor.shots()).toEqual([first]);
    await editor.redo();
    expect(await editor.shots()).toEqual(two);
  });

  test("a cut changes no picture, and joining takes it away", async ({ editor, look }) => {
    await editor.makeBox("Red", RED);
    await editor.moveOver("Red", 48, [0.25, 0.8]);
    await editor.enter("join");
    const was = await editor.shots();
    const seen = [];
    for (const n of [35, 36]) {
      await editor.goToFrame(n);
      seen.push(await look(`frame ${n} before`));
    }
    await editor.goToFrame(36);
    await editor.cutHere();
    expect(frames(await editor.shots())).toEqual([36, (was[0]?.frames ?? 0) - 36]);
    for (const [i, n] of [35, 36].entries()) {
      await editor.goToFrame(n);
      film.isSame(await look(`frame ${n} after`), seen[i] as (typeof seen)[number], `frame ${n}`);
    }
    covers("shot.join");
    await editor.joinAfter(1);
    expect(frames(await editor.shots())).toEqual(frames(was));
    await editor.undo();
    await editor.undo();
    expect(await editor.shots()).toEqual(was);
  });

  test("the tool cuts where the hand presses", async ({ editor }) => {
    await editor.enter("join");
    await editor.cutAt(1, 0.25);
    const [one = 0, two = 0] = frames(await editor.shots());
    expect(one + two).toBe(240);
    expect(Math.abs(one - 60)).toBeLessThanOrEqual(1);
  });

  for (const [text, is] of [
    ["48f", 48],
    ["2s", 48],
    ["1:12", 36],
    ["12+12f", 24],
  ] as const)
    test(`a length typed as ${text} is ${is} frames`, async ({ editor }) => {
      await editor.change(1, "length", text);
      expect(frames(await editor.shots())).toEqual([is]);
      await editor.undo();
      expect(frames(await editor.shots())).toEqual([240]);
    });

  test("a length that is none is refused, and says why", async ({ editor }) => {
    for (const text of ["0", "0f", "abc"]) {
      await editor.change(1, "length", text);
      expect(await editor.message(), text).not.toBe("");
      expect(frames(await editor.shots()), text).toEqual([240]);
    }
    await editor.change(1, "length", "30f");
    expect(await editor.message(), "the message goes with a right length").toBe("");
    expect(frames(await editor.shots())).toEqual([30]);
  });

  test("the end of a shot pulled to the left, in one step", async ({ editor }) => {
    await editor.enter("join");
    await editor.addShot();
    const was = frames(await editor.shots());
    await editor.dragEnd(2, -60);
    const is = frames(await editor.shots());
    expect(is[0]).toBe(was[0]);
    expect(is[1]).toBeLessThan(was[1] ?? 0);
    expect(is[1]).toBeGreaterThan(0);
    await editor.undo();
    expect(frames(await editor.shots())).toEqual(was);
  });

  test("the end of a shot pulled far too much leaves a shot", async ({ editor }) => {
    await editor.enter("join");
    await editor.addShot();
    await editor.dragEnd(2, -1200);
    const is = await editor.shots();
    expect(is).toHaveLength(2);
    expect(is[1]?.frames).toBeGreaterThanOrEqual(1);
  });

  test("a cut moved by hand takes from one shot what the other gets", async ({ editor }) => {
    await editor.enter("join");
    await editor.goToFrame(120);
    await editor.cutHere();
    await editor.dragCut(1, 100);
    const [one = 0, two = 0] = frames(await editor.shots());
    expect(one).toBeGreaterThan(125);
    expect(one + two).toBe(240);
    await editor.undo();
    expect(frames(await editor.shots())).toEqual([120, 120]);
  });

  test("a shot pulled behind the next one, and back with undo", async ({ editor }) => {
    await editor.change(1, "length", "48f");
    await editor.enter("join");
    await editor.addShot();
    await editor.change(2, "length", "72f");
    await editor.enter("join");
    const was = await editor.shots();
    covers("shot.reorder");
    await editor.dragShot(1, 900);
    const is = await editor.shots();
    expect(is.map((shot) => shot.number)).toEqual([was[1]?.number, was[0]?.number]);
    expect(frames(is)).toEqual([72, 48]);
    await editor.undo();
    expect(await editor.shots()).toEqual(was);
  });

  test("the shot before the last one keeps its typed length when that is taken out", async ({
    editor,
  }) => {
    // #30, repaired
    await editor.change(1, "length", "48f");
    await editor.addShot();
    await editor.takeOut(2);
    expect(frames(await editor.shots())).toEqual([48]);
    await editor.undo();
    expect(await editor.shots()).toHaveLength(2);
  });

  test("a double has the same length and the same picture", async ({ editor, look }) => {
    await editor.makeBox("Red", RED);
    await editor.moveOver("Red", 24, [0.25, 0.8]);
    await editor.change(1, "length", "48f");
    await editor.double(1);
    await editor.enter("join");
    expect(frames(await editor.shots())).toEqual([48, 48]);
    await editor.goToFrame(12);
    const one = await look("in the first");
    await editor.goToFrame(60);
    film.isSame(await look("in the double"), one);
  });

  test("twice as fast is half as long, and backwards ends where it began", async ({
    editor,
    look,
  }) => {
    await editor.makeBox("Red", RED);
    await editor.moveOver("Red", 40, [0.25, 0.8]);
    await editor.change(1, "length", "48f");
    await editor.enter("join");
    await editor.toStart();
    const first = await look("the first frame");
    await editor.toEnd();
    const last = await look("the last frame");
    film.isOther(last, first);
    await editor.change(1, "speed", "200");
    expect(frames(await editor.shots())).toEqual([24]);
    await editor.undo();
    await editor.change(1, "speed", "-100");
    expect(frames(await editor.shots())).toEqual([48]);
    await editor.enter("join");
    await editor.toStart();
    film.isSame(await look("the first frame, backwards"), last, "the first frame, backwards");
    await editor.toEnd();
    film.isSame(await look("the last frame, backwards"), first, "the last frame, backwards");
  });

  test("a name, a number and a note stay after a reload", async ({ editor }) => {
    await editor.change(1, "name", "Arrival");
    await editor.change(1, "number", "7B");
    await editor.change(1, "note", "more light");
    await editor.reload();
    expect(await editor.about(1)).toMatchObject({
      name: "Arrival",
      number: "7B",
      note: "more light",
    });
  });
});

test.describe("The width of the timeline", () => {
  for (const steps of [5, 40])
    test(`${steps} steps of the wheel wider and narrower: the moment stays in it`, async ({
      editor,
    }) => {
      await editor.enter("join");
      await editor.goToFrame(100);
      const was = await editor.shots();
      const width = await editor.timelineWidth();
      await editor.zoomTimeline(-steps);
      expect(await editor.timelineWidth()).toBeGreaterThan(width * 1.2);
      await editor.goToFrame(101);
      expect(await editor.isHeadSeen(), "the moment is outside of the window").toBe(true);
      await editor.zoomTimeline(steps * 2);
      expect(await editor.timelineWidth()).toBeCloseTo(width, 1);
      expect(await editor.isHeadSeen()).toBe(true);
      expect(await editor.shots()).toEqual(was);
      expect(await editor.canUndo(), "looking is no step").toBe(false);
    });

  test("a press on the ruler goes to that frame, also in its right half", async ({ editor }) => {
    // #152, repaired
    await editor.enter("join");
    const all = (await editor.shots()).reduce((sum, shot) => sum + shot.frames, 0);
    for (const at of [0.2, 0.7]) {
      const frame = Math.floor(all / 3) + at;
      await editor.pressRuler(frame / all);
      expect(Math.abs((await editor.frame()) - Math.floor(frame))).toBeLessThanOrEqual(1);
    }
  });
});

test.describe("The format of a film", () => {
  onlyInNew();

  test("the first timecode moves all of the timecodes, and an impossible one is refused", async ({
    editor,
  }) => {
    // #3, repaired
    await editor.setFormat({ start: "01:00:00:00" });
    await editor.toStart();
    expect(await editor.time()).toBe("01:00:00:00");
    expect((await editor.shots())[0]?.from).toBe("01:00:00:00");
    await editor.setFormat({ start: "99:99:99:99" });
    expect(await editor.message()).not.toBe("");
    expect((await editor.format()).start).toBe("01:00:00:00");
  });

  test("sums in the size, and what is no size says why", async ({ editor }) => {
    // It is planned, and closed until then.
    await editor.setFormat({ width: "1280", height: "720" });
    expect(await editor.format(), "the control").toMatchObject({ width: "1280", height: "720" });
    await editor.setFormat({ width: "0" });
    expect(await editor.message()).not.toBe("");
    expect((await editor.format()).width).toBe("1280");
    known(48);
    await editor.setFormat({ width: "320*2", height: "720/2" });
    expect(await editor.format()).toMatchObject({ width: "640", height: "360" });
  });

  test("a ratio that is none says why", async ({ editor }) => {
    // #178, repaired
    const was = await editor.format();
    for (const ratio of ["abc", "0", "1000"]) {
      await editor.setFormat({ ratio });
      expect(await editor.message(), ratio).not.toBe("");
      expect(await editor.format(), ratio).toEqual(was);
    }
  });

  test("another frame rate keeps how long it lasts", async ({ editor }) => {
    await editor.setFormat({ rate: "25" });
    expect(frames(await editor.shots())).toEqual([250]);
    await editor.undo();
    expect(frames(await editor.shots())).toEqual([240]);
  });
});
