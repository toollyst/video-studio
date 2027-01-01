// Trimming with the keys alone: where one shot ends and the next one begins.
import type { Any } from "./a-editor.ts";
import {
  changes,
  covers,
  expect,
  film,
  onlyInExample,
  onlyInNew,
  refuses,
  type Seen,
  test,
} from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";
import { hear, tone } from "./bc-files.ts";
import { type Side, TodayTrim } from "./trim-today.ts";

const FRAME = 29_400_000;

/** A shot: which frame of the scene it begins with, how many it has, and how fast it goes. */
type Shot = { from: number; frames: number; speed: number };
/** A film whose second shot begins where the first one ends, and the third one somewhere else. */
const THREE: Shot[] = [
  { from: 24, frames: 48, speed: 1 },
  { from: 48, frames: 24, speed: 1 },
  { from: 24, frames: 48, speed: 1 },
];
const ALL_SPEEDS: Shot[] = [
  { from: 24, frames: 48, speed: 1 },
  { from: 48, frames: 24, speed: 2 },
  { from: 71, frames: 48, speed: -1 },
  { from: 36, frames: 24, speed: 0 },
  { from: 60, frames: 1, speed: 1 },
  { from: 100, frames: 48, speed: 0.5 },
];
const SIDES: Side[] = ["end", "beginning", "both"];

/** Closes the panel again, because a long answer leaves the picture no room. */
async function command(editor: FilmEditor, name: string, args: object = {}) {
  const answer = (await editor.command(name, args)) as Any;
  await editor.press("All commands");
  return answer;
}
async function does(editor: FilmEditor, name: string, args: object) {
  expect(JSON.stringify(await editor.command(name, args)), name).toContain("Done");
}
let made = 0;
/** An id of its own kind that is not there yet. */
const id = (kind: string) =>
  `${kind}_01kdvd${String(Date.now() * 1000 + made++).padStart(20, "0")}`;

/** A film of these shots in place of the first one. Gives the ids. */
async function shots(editor: FilmEditor, all: Shot[] = THREE) {
  const was = await command(editor, "project.outline");
  const [of, scene] = [was.films[0].id as string, was.scenes[0].id as string];
  const camera = was.entities.find((one: Any) => one.kind === "camera").id;
  const place = was.placements.find((one: Any) => one.entity === camera).id;
  const made: string[] = [];
  for (const { from, frames, speed } of all) {
    const shot = id("sh");
    made.push(shot);
    const length = Math.round(frames * (Math.abs(speed) || 1)) * FRAME;
    // One that goes backwards begins with the last moment of what it takes.
    const t = (speed < 0 ? from - frames * -speed + 1 : from) * FRAME;
    await does(editor, "shot.add", { id: shot, film: of, scene, camera: place, length, t });
    if (speed === 1) continue;
    const rate = speed === 0.5 ? [1, 2] : [speed, 1];
    const keep = speed === 0 && { keep: "length" };
    await does(editor, "shot.setTimeMap", { shot, rate, ...keep });
  }
  await does(editor, "shot.delete", { shot: was.shots[0].id });
  await editor.press("All commands");
  await editor.enter("join");
  return { film: of, scene, shots: made };
}

/** What the film really shows: the first and the last moment of each shot, in frames. */
async function shown(editor: FilmEditor) {
  const of = (await command(editor, "project.outline")).films[0].id;
  const all = (await command(editor, "film.frames", { film: of })).shots as Any[];
  const at = async (n: number) => {
    const { t } = (await editor.command("film.at", { film: of, T: n * FRAME })) as Any;
    return Math.round((t / FRAME) * 2) / 2;
  };
  const is = [];
  for (const { first, frames } of all)
    is.push({ frames, first: await at(first), last: await at(first + frames - 1) });
  await editor.press("All commands");
  return is;
}
const expected = (all: Shot[]) =>
  all.map(({ from, frames, speed }) => ({
    frames,
    first: from + 0,
    last: from + (frames - 1) * speed,
  }));
/** What becomes of these shots, and how far it goes: of each shot one frame is left. */
function trimmed(all: Shot[], cut: number, side: Side, by: number): [shots: Shot[], by: number] {
  const [front, back] = [all[cut - 2], all[cut - 1]];
  const is = !front ? "beginning" : back ? side : "end";
  let to = by;
  if (is !== "beginning" && front) to = Math.max(to, 1 - front.frames);
  if (is !== "end" && back) to = Math.min(to, back.frames - 1);
  const now = all.map((shot) => ({ ...shot }));
  const [before, after] = [now[cut - 2], now[cut - 1]];
  if (is !== "beginning" && before) before.frames += to;
  if (is !== "end" && after) {
    after.frames -= to;
    after.from += to * after.speed;
  }
  return [now, to];
}
const number = (shot: number) => `001-00${shot + 1}0`;
const many = (count: number) => `${count} frame${count === 1 ? "" : "s"}`;
const lengths = async (editor: FilmEditor) => (await editor.shots()).map(({ frames }) => frames);

async function begin(editor: FilmEditor, trim: TodayTrim, cut: number, side?: Side) {
  await editor.goToFrame(0);
  await trim.start();
  await trim.goTo(cut);
  if (side) await trim.take(side);
}

test.describe("Frame by frame", () => {
  onlyInNew();
  test.describe.configure({ timeout: 400_000 });
  test.beforeEach(() => covers("trim.start", "trim.go", "trim.side", "trim.by"));

  for (const side of SIDES)
    for (const by of [-11, -1, 1, 11])
      test(`${side}, ${by} at every cut, with shots of every speed`, async ({ editor, page }) => {
        const trim = new TodayTrim(page);
        await shots(editor, ALL_SPEEDS);
        expect(await shown(editor), "at the start").toEqual(expected(ALL_SPEEDS));
        const was = await editor.project();
        for (let cut = 1; cut <= ALL_SPEEDS.length + 1; cut++)
          await test.step(`cut ${cut}`, async () => {
            await begin(editor, trim, cut, side);
            expect(await trim.cut()).toEqual([cut, ALL_SPEEDS.length + 1]);
            await trim.by(by);
            const [should, went] = trimmed(ALL_SPEEDS, cut, side, by);
            const says = await trim.says();
            const how = went > 0 ? "later" : "earlier";
            expect(says).toContain(went ? `${many(Math.abs(went))} ${how}` : "as it was");
            for (const [i, { frames }] of should.entries())
              if (frames !== ALL_SPEEDS[i]?.frames) {
                // The numbers begin with the second one, because the first shot is gone.
                const words = says.split(" · ").join(" ");
                expect(words, "the shot, and how long it is then").toContain(number(i + 1));
                expect(words).toContain(`→ `);
                expect(words).toContain(`${frames} f`);
              }
            const count = (all: Shot[]) => all.reduce((sum, { frames }) => sum + frames, 0);
            const more = count(should) - count(ALL_SPEEDS);
            if (more) {
              const sign = more > 0 ? "+" : "−";
              expect(says).toContain(`film ${sign}${many(Math.abs(more))}`);
            } else expect(says).not.toContain("film");
            await trim.end();
            expect(await shown(editor)).toEqual(expected(should));
            for (let i = 0; i < 3 && (await editor.project()) !== was; i++) await editor.undo();
            expect((await editor.project()) === was, "Undo").toBe(true);
          });
      });

  test("forty keys in a row at all cuts do what they say, one after another", async ({
    editor,
    page,
  }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    await begin(editor, trim, 1);
    let is = THREE;
    let [cut, seed] = [1, 7];
    const next = (most: number) => {
      seed = (seed * 48_271) % 2_147_483_647;
      return seed % most;
    };
    for (let i = 0; i < 40; i++) {
      const [to, side, by] = [1 + next(4), SIDES[next(3)] as Side, next(23) - 11];
      await trim.goTo(to);
      cut = to;
      if (cut > 1 && cut < 4) await trim.take(side);
      // At the two ends of the film there is only one side.
      await trim.by(by);
      [is] = trimmed(is, cut, side, by);
      expect(await lengths(editor), `${i}: cut ${cut}, ${side}, ${by}`).toEqual(
        is.map(({ frames }) => frames),
      );
    }
    await trim.end();
    expect(await shown(editor)).toEqual(expected(is));
  });

  test("it shows the frame that matters: the last one before, or the first one after", async ({
    editor,
    page,
  }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    await begin(editor, trim, 2, "end");
    expect(await editor.frame()).toBe(47);
    await trim.by(-3);
    expect(await editor.frame()).toBe(44);
    await trim.take("beginning");
    expect(await editor.frame()).toBe(45);
    await trim.by(5);
    expect(await editor.frame()).toBe(45);
    await trim.take("both");
    await trim.by(2);
    expect(await editor.frame()).toBe(47);
  });

  test("what is pressed without a rest is one step, and Undo and Redo bring it back", async ({
    editor,
    page,
  }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    await begin(editor, trim, 2, "end");
    await changes(
      editor,
      "three keys",
      async () => {
        await trim.by(-12);
        await trim.settles();
      },
      async () => expect(await lengths(editor)).toEqual([36, 24, 48]),
    );
    const was = await editor.project();
    await trim.by(-2);
    await trim.settles();
    await trim.by(-3);
    await trim.settles();
    await editor.undo();
    expect(await lengths(editor), "after a rest it is another step").toEqual([46, 24, 48]);
    await editor.undo();
    expect((await editor.project()) === was).toBe(true);
    // There and back again is nothing at all.
    await trim.by(-2);
    await trim.by(2);
    await trim.settles();
    expect(await trim.says()).toContain("as it was");
    expect((await editor.project()) === was).toBe(true);
  });

  test("a key that is held goes on, and is one step", async ({ editor, page }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    const was = await editor.project();
    await begin(editor, trim, 2, "end");
    await trim.hold(",", 30);
    await trim.settles();
    expect(await lengths(editor)).toEqual([17, 24, 48]);
    await editor.undo();
    expect((await editor.project()) === was).toBe(true);
  });

  test("keys as fast as they can come, and Undo between them", async ({ editor, page }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    await begin(editor, trim, 2, "end");
    await trim.quick(",", ",", "]", ",", "\\", ".", "ArrowDown", "[", ",", "ArrowUp", "[", ".");
    await trim.settles();
    // 46, then 25, then 47 and 24, then 23 and then 48.
    expect(await lengths(editor)).toEqual([48, 23, 48]);
    for (let i = 0; i < 5; i++) await editor.undo();
    expect(await lengths(editor)).toEqual([48, 24, 48]);
    await trim.quick(",", "Control+z", ",", "Control+z", ",");
    await trim.settles();
    expect(await lengths(editor)).toEqual([47, 24, 48]);
  });

  test("a key right after Undo says what is true then", async ({ editor, page }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    await begin(editor, trim, 2, "end");
    await trim.rest(1000);
    await trim.quick(",", "Control+z", ",");
    await trim.settles();
    const [says, frame] = [await trim.says(), await editor.frame()];
    expect(await lengths(editor)).toEqual([47, 24, 48]);
    expect(says).toContain("1 frame earlier");
    // #313, repaired
    expect(says).toContain("48 f → 1.958 s · 47 f");
    expect(frame).toBe(46);
  });

  for (const { rate, second } of [
    { rate: "30", second: 30 },
    { rate: "23.976", second: 24 },
    { rate: "60", second: 60 },
  ])
    test(`with ${rate} frames per second one frame is one frame`, async ({ editor, page }) => {
      const trim = new TodayTrim(page);
      await shots(editor);
      await editor.setFormat({ rate });
      await editor.enter("join");
      const was = await lengths(editor);
      await begin(editor, trim, 2, "end");
      await trim.by(-11);
      await trim.settles();
      await trim.type("+1:00");
      await trim.end();
      expect(await lengths(editor)).toEqual([(was[0] as number) - 11 + second, ...was.slice(1)]);
    });
});

test.describe("A number", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });
  test.beforeEach(() => covers("trim.by"));

  test("as a person writes it", async ({ editor, page }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    const was = await editor.project();
    for (const [text, by] of [
      ["+12", 12],
      ["-12", -12],
      ["+1:00", 24],
      ["-1:00", -24],
      ["-0.5s", -12],
      ["+2s", 48],
      ["+12f", 12],
      ["+00:00:01:00", 24],
      ["+0", 0],
      ["-10s", -47],
    ] as const)
      await test.step(text, async () => {
        await begin(editor, trim, 2, "end");
        await trim.type(text);
        expect(await trim.isTyping(), "the keys trim again").toBe(false);
        await trim.end();
        expect(await lengths(editor)).toEqual([48 + by, 24, 48]);
        if (by) await editor.undo();
        expect((await editor.project()) === was).toBe(true);
      });
    // Right after it the keys go on from there.
    await begin(editor, trim, 2, "end");
    await trim.type("+5");
    await trim.by(-2);
    await trim.type("+7");
    await trim.end();
    expect(await lengths(editor)).toEqual([58, 24, 48]);
  });

  test("what is none is refused with the reason, and can be given up", async ({ editor, page }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    await begin(editor, trim, 2, "end");
    for (const text of ["+abc", "-", "+-5", "+1e9", "+,5", "+5%"])
      await refuses(editor, text, () => trim.type(text));
    await trim.type("+abc");
    expect(await trim.isTyping()).toBe(true);
    await trim.giveUp();
    expect(await trim.isOn(), "only the number is given up").toBe(true);
    await trim.escape();
    expect(await trim.isOn()).toBe(false);
    expect(await lengths(editor)).toEqual([48, 24, 48]);
  });
});

test.describe("The cut goes along with what plays", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });
  test.beforeEach(() => covers("trim.start", "trim.side"));

  /** How far it went, as it says, and that this is what happened. */
  async function went(editor: FilmEditor, trim: TodayTrim, cut: number, side: Side) {
    const [, count = "0", how] = /(\d+) frames? (later|earlier)/.exec(await trim.says()) ?? [];
    const by = Number(count) * (how === "earlier" ? -1 : 1);
    await trim.end();
    expect(await editor.isPlaying()).toBe(false);
    const [should, to] = trimmed(THREE, cut, side, by);
    expect(to, "not further than it can").toBe(by);
    expect(await shown(editor)).toEqual(expected(should));
    return by;
  }

  for (const side of SIDES)
    for (const way of ["on", "back"] as const)
      test(`${side}, ${way}, until K is pressed`, async ({ editor, page }) => {
        const trim = new TodayTrim(page);
        await shots(editor);
        const was = await editor.project();
        await begin(editor, trim, 2, side);
        await trim.plays(way, 600);
        expect(await editor.isPlaying()).toBe(true);
        await trim.stops();
        const by = await went(editor, trim, 2, side);
        expect(way === "on" ? by : -by).toBeGreaterThan(3);
        await editor.undo();
        expect((await editor.project()) === was, "one step").toBe(true);
      });

  test("it ends when one frame is left", async ({ editor, page }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    await begin(editor, trim, 2, "both");
    await trim.plays("on", 3500);
    expect(await editor.isPlaying()).toBe(false);
    expect(await trim.says()).toContain("Only one frame is left");
    expect(await went(editor, trim, 2, "both")).toBe(23);
  });

  test("the first beginning and the last end go along too", async ({ editor, page }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    await begin(editor, trim, 4);
    await trim.plays("on", 800);
    await trim.stops();
    expect(await went(editor, trim, 4, "end")).toBeGreaterThan(3);
    await editor.undo();
    await begin(editor, trim, 1);
    await trim.plays("back", 800);
    await trim.stops();
    expect(await went(editor, trim, 1, "beginning")).toBeLessThan(-3);
  });

  test("Esc is as if nothing had been", async ({ editor, page }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    const was = await editor.project();
    await begin(editor, trim, 2, "end");
    await trim.plays("on", 800);
    await trim.escape();
    await trim.rest(600);
    expect(await trim.isOn(), "one goes on trimming").toBe(true);
    expect(await editor.isPlaying()).toBe(false);
    expect(await lengths(editor)).toEqual([48, 24, 48]);
    expect((await editor.project()) === was).toBe(true);
  });

  for (const key of ["Space", "ArrowDown", "]", "t"])
    test(`${key} ends it where it is too`, async ({ editor, page }) => {
      const trim = new TodayTrim(page);
      await shots(editor);
      await begin(editor, trim, 2, "end");
      await trim.plays("on", 800);
      await trim.keys(key);
      await trim.rest(600);
      const [long = 0, ...rest] = await lengths(editor);
      expect(await editor.isPlaying()).toBe(false);
      expect(rest).toEqual([24, 48]);
      expect(long).toBeGreaterThan(52);
      expect(long, "not as far as it could").toBeLessThan(48 + 200);
    });

  test("with a part chosen and again and again it plays on all the same, and both stay", async ({
    editor,
    page,
  }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    await editor.goToFrame(10);
    await editor.partFromHere();
    await editor.goToFrame(30);
    await editor.partToHere();
    await editor.again(true);
    await editor.goToFrame(48);
    await trim.start();
    await trim.take("end");
    await trim.plays("on", 900);
    await trim.stops();
    expect(await went(editor, trim, 2, "end")).toBeGreaterThan(3);
    expect(await editor.part()).toEqual({ from: 10, to: 30 });
    expect(await editor.isAgain()).toBe(true);
  });

  for (const { what, act } of [
    { what: "another shot", act: (trim: TodayTrim) => trim.pressShot(3) },
    { what: "the ruler", act: (_: TodayTrim, editor: FilmEditor) => editor.pressRuler(0.8) },
    { what: "End", act: (trim: TodayTrim) => trim.keys("End") },
  ])
    test(`who presses ${what} meanwhile does not trim with that`, async ({ editor, page }) => {
      const trim = new TodayTrim(page);
      await shots(editor);
      await begin(editor, trim, 2, "end");
      await trim.plays("on", 800);
      const before = Number(/(\d+) frames? later/.exec(await trim.says())?.[1]);
      expect(before).toBeGreaterThan(3);
      await act(trim, editor);
      await trim.rest(1000);
      await trim.end();
      const [long = 0] = await lengths(editor);
      // #311, repaired
      expect(long, "about where it was").toBeLessThan(48 + before + 60);
      expect(long).toBeGreaterThan(47);
    });
});

test.describe("What is around the cut again and again", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });
  test.beforeEach(() => covers("trim.around"));

  async function part(editor: FilmEditor) {
    await editor.goToFrame(10);
    await editor.partFromHere();
    await editor.goToFrame(30);
    await editor.partToHere();
  }

  test("two seconds on both sides, also while it is trimmed", async ({ editor, page }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    await begin(editor, trim, 3, "end");
    await trim.around();
    expect(await editor.isPlaying()).toBe(true);
    // The cut is at 72, and the film has 120 frames.
    expect(await editor.part()).toEqual({ from: 24, to: 119 });
    await trim.by(-10);
    expect(await editor.isPlaying()).toBe(true);
    expect(await editor.part()).toEqual({ from: 14, to: 109 });
    await trim.goTo(2);
    expect(await editor.part()).toEqual({ from: 0, to: 96 });
    await trim.end();
    expect(await lengths(editor)).toEqual([48, 14, 48]);
  });

  for (const [what, leave] of [
    ["/", (trim: TodayTrim) => trim.around()],
    ["Esc", (trim: TodayTrim) => trim.escape()],
    ["T", (trim: TodayTrim) => trim.start()],
    ["K", (trim: TodayTrim) => trim.stops()],
    ["another room", (_: TodayTrim, editor: FilmEditor) => editor.enter("make")],
  ] as const)
    test(`${what} ends it, and the part that was chosen before is there again`, async ({
      editor,
      page,
    }) => {
      const trim = new TodayTrim(page);
      await shots(editor);
      await part(editor);
      await editor.goToFrame(48);
      await trim.start();
      await trim.around();
      expect(await editor.part()).toEqual({ from: 0, to: 96 });
      await leave(trim, editor);
      await trim.rest(600);
      await editor.enter("join");
      expect(await editor.isPlaying()).toBe(false);
      expect(await editor.part()).toEqual({ from: 10, to: 30 });
      expect(await editor.isAgain()).toBe(false);
    });

  for (const side of SIDES)
    test(`L while it repeats: the cut goes along with the film then, ${side}`, async ({
      editor,
      page,
    }) => {
      const trim = new TodayTrim(page);
      await shots(editor);
      await begin(editor, trim, 2, side);
      await trim.around();
      await trim.plays("on", 600);
      const plays = await editor.isPlaying();
      await trim.stops();
      const is = await lengths(editor);
      // #312, repaired
      expect(plays).toBe(true);
      expect(is.reduce((a, b) => a + b)).toBeLessThan(160);
      expect(is).not.toEqual([48, 24, 48]);
    });
});

test.describe("Beginning and ending it", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });
  test.beforeEach(() => covers("trim.start", "trim.go"));

  test("it begins at the nearest cut, or at the one that is chosen", async ({ editor, page }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    for (const [frame, cut] of [
      [0, 1],
      [20, 1],
      [30, 2],
      [48, 2],
      [59, 2],
      [60, 3],
      [70, 3],
      [110, 4],
    ] as const) {
      await editor.goToFrame(frame);
      await trim.start();
      expect(await trim.cut(), `from frame ${frame}`).toEqual([cut, 4]);
      await trim.end();
    }
    // None before the first one and after the last one.
    await begin(editor, trim, 1);
    await trim.keys("ArrowUp");
    expect(await trim.cut()).toEqual([1, 4]);
    await trim.keys(...Array(6).fill("ArrowDown"));
    expect(await trim.cut()).toEqual([4, 4]);
    await trim.pressJoint(1);
    expect(await trim.cut(), "pressed in the strip").toEqual([2, 4]);
    expect(await trim.side()).toBe("both");
  });

  test("everything has a button too", async ({ editor, page }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    await editor.goToFrame(0);
    await trim.pressStart();
    await trim.rest(500);
    expect(await trim.cut()).toEqual([1, 4]);
    await trim.pressCut("after");
    await trim.pressSide("End of 001-0020");
    await trim.pressBy("+10");
    await trim.pressBy("−1");
    expect(await trim.says()).toContain("9 frames later");
    await trim.pressSide("Beginning of 001-0030");
    await trim.pressBy("+1");
    await trim.pressSide("Both");
    await trim.pressBy("−10");
    await trim.pressCut("before");
    await trim.pressAround();
    await trim.rest(500);
    expect(await editor.isPlaying()).toBe(true);
    await trim.pressAround();
    await trim.rest(500);
    expect(await editor.isPlaying()).toBe(false);
    await trim.pressDone();
    expect(await trim.isOn()).toBe(false);
    expect(await lengths(editor)).toEqual([47, 33, 48]);
  });

  test("a film of one shot, and one without any", async ({ editor, page }) => {
    const trim = new TodayTrim(page);
    const one: Shot = { from: 0, frames: 240, speed: 1 };
    await editor.enter("join");
    await begin(editor, trim, 1, "both");
    expect(await trim.cut()).toEqual([1, 2]);
    expect(await trim.side(), "there is no other side").toBe("beginning");
    await trim.by(-1);
    await trim.goTo(2);
    expect(await trim.side()).toBe("end");
    await trim.by(-20);
    await trim.end();
    expect(await shown(editor)).toEqual(expected([{ ...one, from: -1, frames: 221 }]));
    await editor.takeOut(1);
    await editor.enter("join");
    const was = await editor.project();
    await trim.start();
    await trim.keys(",", "l", "/", "k");
    await trim.end();
    expect((await editor.project()) === was).toBe(true);
  });

  test("a film that plays stops for it, and a room without a timeline says why not", async ({
    editor,
    page,
  }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    await editor.goToFrame(20);
    await editor.play();
    await trim.rest(600);
    await trim.start();
    expect(await editor.isPlaying()).toBe(false);
    expect(await trim.isOn()).toBe(true);
    await trim.end();
    for (const room of ["make", "color"] as const) {
      await editor.enter(room);
      await refuses(editor, `in ${room}`, () => trim.start());
      expect(await editor.message()).toContain("no timeline");
      expect(await trim.isOn()).toBe(false);
    }
  });

  for (const [what, leave] of [
    ["another film", (editor: FilmEditor) => editor.newFilm()],
    ["another room", (editor: FilmEditor) => editor.enter("make")],
    ["a marker", (editor: FilmEditor) => editor.key("m")],
    ["a cut", (editor: FilmEditor) => editor.key("Control+b")],
    ["the file", (editor: FilmEditor) => editor.download()],
  ] as const)
    test(`what was trimmed right before counts: ${what}`, async ({ editor, page }) => {
      const trim = new TodayTrim(page);
      await shots(editor);
      await begin(editor, trim, 2, "end");
      await trim.keys(",", ",");
      await leave(editor);
      await trim.rest(600);
      await editor.enter("join");
      await editor.chooseFilm((await editor.films())[0] as string);
      const is = await lengths(editor);
      if (what === "a cut") expect(is).toEqual([45, 1, 24, 48]);
      else expect(is).toEqual([46, 24, 48]);
    });

  test("it is there after coming back, and before that the page asks", async ({ editor, page }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    await editor.waitUntilSaved();
    await begin(editor, trim, 2, "end");
    await trim.keys(",");
    expect(await editor.asksBeforeLeaving(), "not a step yet").toBe(true);
    await trim.settles();
    await editor.waitUntilSaved();
    await editor.comeBack();
    await editor.enter("join");
    expect(await lengths(editor)).toEqual([47, 24, 48]);
    expect(await trim.isOn()).toBe(false);
  });

  test("in a second window, and both show it", async ({ editor, page }) => {
    await shots(editor);
    const two = await editor.second("timeline");
    const there = page
      .context()
      .pages()
      .find((one) => one !== page);
    if (!there) throw new Error("no second window");
    const trim = new TodayTrim(there);
    await two.goToFrame(48);
    await trim.start();
    await trim.take("end");
    await trim.by(-12);
    await trim.plays("on", 1500);
    await trim.stops();
    const by = Number(/(\d+) frames? later/.exec(await trim.says())?.[1]);
    expect(by).toBeGreaterThan(3);
    await trim.end();
    await two.close();
    await editor.enter("join");
    expect(await lengths(editor)).toEqual([36 + by, 24, 48]);
  });
});

test.describe("Other keyboards and fields", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });

  test("the letters of a Korean keyboard are at the same places", async ({ editor, page }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    await editor.goToFrame(48);
    await trim.foreign("\u3145", "KeyT");
    await trim.rest(500);
    expect(await trim.cut()).toEqual([2, 4]);
    await trim.foreign("[", "BracketLeft");
    expect(await trim.side()).toBe("end");
    await trim.foreign("\u20a9", "Backslash");
    expect(await trim.side()).toBe("both");
    await trim.foreign("[", "BracketLeft");
    await trim.foreign("\u3163", "KeyL");
    await trim.rest(600);
    expect(await editor.isPlaying()).toBe(true);
    await trim.foreign("\u314f", "KeyK");
    await trim.rest(500);
    expect(await editor.isPlaying()).toBe(false);
    expect((await lengths(editor))[0]).toBeGreaterThan(51);
    await trim.foreign("\u3145", "KeyT");
    expect(await trim.isOn()).toBe(false);
  });

  test("the signs of a German keyboard are where they are written", async ({ editor, page }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    await begin(editor, trim, 2, "end");
    await trim.foreign(";", "Comma", true);
    await trim.settles();
    expect(await lengths(editor), "Shift and the comma").toEqual([38, 24, 48]);
    await trim.foreign("/", "Digit7", true);
    await trim.rest(500);
    expect(await editor.isPlaying()).toBe(true);
    await trim.foreign("+", "BracketRight");
    expect(await trim.isTyping()).toBe(true);
    await trim.giveUp();
    await trim.end();
    expect(await lengths(editor)).toEqual([38, 24, 48]);
  });

  test("in a field the keys are what is typed", async ({ editor, page }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    const was = await editor.project();
    await begin(editor, trim, 2, "end");
    const field = page.getByLabel("Timecode", { exact: true }).first();
    await field.click();
    await field.press("Control+a");
    await page.keyboard.type("t[],.+-/jkl");
    expect(await field.inputValue()).toBe("t[],.+-/jkl");
    await page.keyboard.press("Escape");
    expect(await trim.isOn()).toBe(true);
    expect(await trim.cut()).toEqual([2, 4]);
    await trim.end();
    expect((await editor.project()) === was).toBe(true);
  });
});

test.describe("The film", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });

  test("the pictures are those of before, without what was trimmed", async ({
    editor,
    page,
    look,
  }) => {
    const trim = new TodayTrim(page);
    await editor.makeBox("Red", "#d01010");
    await editor.moveOver("Red", 72, [0.2, 0.8]);
    await editor.chooseNothing();
    await editor.lastShotGrows(false);
    await shots(editor);
    const was = new Map<number, Seen>();
    for (const n of [0, 35, 47, 48, 60, 72, 119]) {
      await editor.goToFrame(n);
      was.set(n, await look(`frame ${n} before`));
    }
    film.isOther(was.get(0) as Seen, was.get(47) as Seen, "the picture two seconds later");
    await begin(editor, trim, 2, "end");
    await trim.by(-12);
    await trim.end();
    for (const [before, now] of [
      [0, 0],
      [35, 35],
      [48, 36],
      [60, 48],
      [72, 60],
      [119, 107],
    ] as const) {
      await editor.goToFrame(now);
      const is = await look(`frame ${now} after`);
      film.isSame(is, was.get(before) as Seen, `frame ${before}`);
    }
    await editor.exportSize("720p");
    expect(await editor.exportPictures({ from: 105, to: 107 })).toHaveLength(3);
    expect(await editor.refusedPart("105f", "108f"), "there are no more").not.toBe("");
  });

  test("it counts the sounds and the markers that went along, and they are heard there", async ({
    editor,
    page,
  }) => {
    const trim = new TodayTrim(page);
    await shots(editor);
    for (const [name, frame, goes] of [
      ["film", 12, "the film"],
      ["second", 60, "the shot there"],
      ["third", 84, "the shot there"],
    ] as const) {
      await editor.addSound(tone(`${name}.wav`, 0.25), frame);
      await editor.chooseSound(name);
      await editor.pick("Goes along with", goes);
      await editor.goToFrame(frame);
      await editor.key("m");
      await editor.pick("Goes along with", goes);
    }
    const heard = async () => {
      const wave = hear(await editor.exportSound());
      const is: number[] = [];
      for (let n = 0; n < wave.seconds * 4; n++)
        if (wave.loud(n / 4 + 0.03, n / 4 + 0.22) > 0.05) is.push(n / 4);
      return { is, seconds: Math.round(wave.seconds * 100) / 100 };
    };
    expect(await heard()).toEqual({ is: [0.5, 2.5, 3.5], seconds: 5 });
    await editor.enter("join");
    await begin(editor, trim, 2, "end");
    await trim.by(-12);
    await trim.settles();
    expect(await trim.says()).toContain("2 sounds and 2 markers went along");
    await trim.goTo(3);
    await trim.take("beginning");
    await trim.by(-6);
    await trim.settles();
    expect(await trim.says()).toContain("1 sound and 1 marker went along");
    await trim.end();
    expect(await heard()).toEqual({ is: [0.5, 2, 3.25], seconds: 4.75 });
    expect((await editor.markers()).map(({ when }) => when)).toEqual([
      "00:00:00:12",
      "00:00:02:00",
      "00:00:03:06",
    ]);
  });
});

test.describe("In the example", () => {
  onlyInExample();
  test.describe.configure({ timeout: 300_000 });

  test("the first thing somebody tries: T, [ and a few times the comma", async ({
    editor,
    page,
  }) => {
    covers("trim.start", "trim.side", "trim.by", "trim.go");
    const trim = new TodayTrim(page);
    await editor.stopIfPlaying();
    await editor.enter("join");
    const was = await editor.project();
    await editor.goToFrame(400);
    await trim.start();
    expect(await trim.cut()).toEqual([2, 5]);
    await trim.take("end");
    await trim.by(-4);
    expect(await trim.says()).toContain("4 frames earlier");
    expect(await lengths(editor)).toEqual([356, 240, 300, 480]);
    await trim.goTo(3);
    await trim.take("both");
    await trim.by(20);
    await trim.end();
    expect(await lengths(editor)).toEqual([356, 260, 280, 480]);
    await editor.undo();
    await editor.undo();
    expect((await editor.project()) === was).toBe(true);
  });
});
