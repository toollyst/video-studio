// What a shot shows and where it stands are moved, and what comes before or after is dropped.
import { changes, covers, expect, film, onlyInNew, type Seen, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";
import { hear, tone, unzip } from "./bc-files.ts";
import { ALL_SPEEDS, expected, lengths, type Shot, shots, shown, THREE } from "./film-of-shots.ts";
import { type Drop, TodaySlip } from "./slip-today.ts";
import { TodayTrim } from "./trim-today.ts";

const count = (all: Shot[]) => all.reduce((sum, { frames }) => sum + frames, 0);
const copy = (all: Shot[]) => all.map((shot) => ({ ...shot }));

/** A shot shows what is so many frames of the film later. One that stands still goes by frames. */
function slipped(all: Shot[], shot: number, by: number) {
  const now = copy(all);
  const is = now[shot - 1] as Shot;
  is.from += by * (is.speed || 1);
  return now;
}
/** A shot comes later between its neighbours, of which one frame is left. */
function slid(all: Shot[], shot: number, by: number): [shots: Shot[], by: number] {
  const now = copy(all);
  const [front, back] = [now[shot - 2] as Shot, now[shot] as Shot];
  const to = Math.max(Math.min(by, back.frames - 1), 1 - front.frames);
  front.frames += to;
  back.frames -= to;
  back.from += to * back.speed;
  return [now, to];
}
/** What comes before or after this frame of the film is dropped. */
function dropped(all: Shot[], what: Drop, frame: number) {
  const now = copy(all);
  let first = 0;
  for (const is of now) {
    const before = frame - first;
    first += is.frames;
    if (before < 0 || before >= is.frames) continue;
    const start = what === "before" || (what === "shorter" && before <= is.frames - before);
    if (start) {
      is.from += before * is.speed;
      is.frames -= before;
    } else is.frames = before;
    break;
  }
  return now;
}
/** Undo until it is as before, in no more steps than that. */
async function back(editor: FilmEditor, was: string, steps = 1) {
  for (let i = 0; i < steps; i++) await editor.undo();
  expect((await editor.project()) === was, "Undo brings back every byte").toBe(true);
}

const isIn = (all: Shot[], frame: number) => {
  let first = 0;
  for (const { frames } of all) {
    if (frame < first + frames) return { first, frames };
    first += frames;
  }
  throw new Error(`the film has no frame ${frame}`);
};
const number = (shot: number) => `001-00${shot + 1}0`;
const frames = (by: number) => `${Math.abs(by)} frame${Math.abs(by) === 1 ? "" : "s"}`;

/** The film of these shots, and one trims. */
async function trims(editor: FilmEditor, trim: TodayTrim, all: Shot[]) {
  const made = await shots(editor, all);
  await editor.goToFrame(0);
  await trim.start();
  return made;
}

test.describe("A hand moves what a shot shows, or where it stands", () => {
  onlyInNew();
  test.describe.configure({ timeout: 560_000 });

  for (const by of [-12, -1, 1, 12])
    test(`what it shows, ${by} to the right, with shots of every speed`, async ({
      editor,
      page,
    }) => {
      covers("shot.slip");
      const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
      await trims(editor, trim, ALL_SPEEDS);
      const was = await editor.project();
      for (let shot = 1; shot <= ALL_SPEEDS.length; shot++)
        await test.step(`shot ${shot}`, async () => {
          await editor.goToFrame(0);
          const says = await slip.pull("shows", shot, by, count(ALL_SPEEDS));
          // #325: which word it is for a shot that runs backwards has a test of its own.
          const way =
            ALL_SPEEDS[shot - 1]?.speed === -1 ? "(earlier|later)" : by < 0 ? "later" : "earlier";
          const words = `^${number(shot)}: shows what is ${frames(by)} ${way}$`;
          expect.soft(says).toMatch(new RegExp(words));
          expect.soft(await slip.saysOfHand(), "nothing is said any more").toBe("");
          expect.soft(await shown(editor)).toEqual(expected(slipped(ALL_SPEEDS, shot, -by)));
          await back(editor, was);
        });
    });

  test("of a shot that runs backwards it says what is true in the scene", async ({
    editor,
    page,
  }) => {
    covers("shot.slip");
    const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
    await trims(editor, trim, ALL_SPEEDS);
    const before = (await shown(editor))[2]?.first ?? 0;
    await editor.goToFrame(0);
    const says = await slip.pull("shows", 3, 12, count(ALL_SPEEDS));
    expect((await shown(editor))[2]?.first).toBe(before + 12);
    expect(says).toContain("12 frames");
    // #325, repaired
    expect(says).not.toContain("earlier");
  });

  for (const by of [-60, -12, -1, 1, 12, 60])
    test(`where it stands, ${by}, with shots of every speed`, async ({ editor, page }) => {
      covers("shot.slide");
      const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
      await trims(editor, trim, ALL_SPEEDS);
      const was = await editor.project();
      for (let shot = 2; shot < ALL_SPEEDS.length; shot++)
        await test.step(`shot ${shot}`, async () => {
          const [should, went] = slid(ALL_SPEEDS, shot, by);
          const says = await slip.pull("stands", shot, by, count(ALL_SPEEDS));
          const way = went < 0 ? "earlier" : "later";
          expect.soft(says).toBe(`${number(shot)}: comes ${frames(went)} ${way}`);
          expect.soft(await shown(editor)).toEqual(expected(should));
          if (went) await back(editor, was);
          else expect((await editor.project()) === was).toBe(true);
        });
    });

  test("the first and the last one stay where they are, and it says why", async ({
    editor,
    page,
  }) => {
    const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
    await trims(editor, trim, THREE);
    const was = await editor.project();
    for (const shot of [1, 3]) {
      const says = await slip.pull("stands", shot, 12, 120);
      const why = await editor.message();
      expect(says).toContain(number(shot));
      expect(why).toContain("the first and the last shot of a film have nothing to slide along");
      expect((await editor.project()) === was).toBe(true);
    }
  });
});

test.describe("What is before or after is dropped", () => {
  onlyInNew();
  test.describe.configure({ timeout: 560_000 });

  for (const what of ["before", "after", "shorter"] as Drop[])
    test(`${what}, at the first, a middle and the last frame of shots of every speed`, async ({
      editor,
      page,
    }) => {
      covers("shot.trimTo");
      const slip = new TodaySlip(page);
      await shots(editor, ALL_SPEEDS);
      await editor.lastShotGrows(false);
      const was = await editor.project();
      for (const frame of [
        0, 10, 24, 25, 47, 48, 55, 71, 72, 100, 119, 120, 130, 143, 144, 145, 150, 192,
      ])
        await test.step(`frame ${frame}`, async () => {
          const { first, frames } = isIn(ALL_SPEEDS, frame);
          const start = what === "before" || (what === "shorter" && frame - first <= frames / 2);
          await editor.goToFrame(frame);
          if (what === "shorter" || frame % 2) await slip.drop(what);
          else await slip.pressDrop(what);
          const why = await editor.message();
          const now = await editor.frame();
          if (frame === first) {
            // Before the first frame there is nothing, and after it would be all of the shot.
            if (what === "after") expect.soft(why).toContain("would have no frame left");
            expect.soft((await editor.project()) === was, "nothing is left out").toBe(true);
            return;
          }
          const should = dropped(ALL_SPEEDS, what, frame);
          const end = frame === count(ALL_SPEEDS) - 1 ? frame - 1 : frame;
          expect
            .soft(now, "the frame on screen")
            .toBe(start ? first : Math.min(end, count(should) - 1));
          expect.soft(await shown(editor)).toEqual(expected(should));
          await back(editor, was);
        });
    });
});

test.describe("The chosen cut comes here", () => {
  onlyInNew();
  test.describe.configure({ timeout: 560_000 });
  test("at all cuts, and where a shot would have no frame left", async ({ editor, page }) => {
    covers("shot.rollTo");
    const slip = new TodaySlip(page);
    await shots(editor, ALL_SPEEDS);
    await editor.lastShotGrows(false);
    const was = await editor.project();
    const cuts = [48, 72, 120, 144, 145];
    for (const [i, cut] of cuts.entries())
      for (const by of [-30, -23, -5, -1, 0, 1, 5, 23, 47]) {
        if (cut + by >= 193) continue;
        const [front, back_] = [ALL_SPEEDS[i] as Shot, ALL_SPEEDS[i + 1] as Shot];
        await new TodayTrim(page).pressJoint(i + 1);
        await editor.goToFrame(cut + by);
        await slip.cutComes();
        const why = await editor.message();
        const can = by > -front.frames && by < back_.frames;
        const should = copy(ALL_SPEEDS);
        if (can) {
          (should[i] as Shot).frames += by;
          const b = should[i + 1] as Shot;
          b.frames -= by;
          b.from += by * b.speed;
        }
        const is = await shown(editor);
        if (!can) expect.soft(why).toContain("would have no frame left");
        expect.soft(is, `${cut} ${by}`).toEqual(expected(should));
        if (can && by) await back(editor, was);
      }
    await editor.key("Escape");
    await editor.goToFrame(50);
    await slip.cutComes();
    expect((await editor.project()) === was, "without a chosen cut nothing happens").toBe(true);
  });
});

test.describe("While somebody pulls", () => {
  onlyInNew();
  test.describe.configure({ timeout: 560_000 });
  test.beforeEach(() => covers("shot.slip", "shot.slide"));

  test("it shows what the shot will show, and where the cut will be", async ({ editor, page }) => {
    const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
    await trims(editor, trim, THREE);
    await slip.take(2, 10, 120);
    expect(await editor.frame(), "the first picture of the shot").toBe(48);
    await slip.letGo();
    expect(await editor.frame()).toBe(48);
    await editor.undo();
    await editor.goToFrame(60);
    await slip.take(2, 10, 120);
    expect(await editor.frame(), "the one in it that was there").toBe(60);
    await slip.letGo();
    await editor.undo();
    await slip.alt(true);
    await slip.take(2, 10, 120);
    await slip.alt(false);
    expect(await editor.frame(), "the last one of the shot before it").toBe(57);
    await slip.letGo();
    expect(await editor.frame()).toBe(60);
    expect(await lengths(editor), "Alt counts when it is taken").toEqual([58, 24, 38]);
  });

  test("Esc is as if nothing had been, and one goes on trimming", async ({ editor, page }) => {
    const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
    await trims(editor, trim, THREE);
    const was = await editor.project();
    for (const stands of [false, true]) {
      await slip.alt(stands);
      await slip.take(2, 10, 120);
      await page.keyboard.press("Escape");
      await slip.rest(300);
      expect(await slip.saysOfHand()).toBe("");
      await slip.letGo();
      await slip.alt(false);
      expect(await trim.isOn()).toBe(true);
      expect((await editor.project()) === was).toBe(true);
    }
    // There and back again, or only pressed, is nothing either.
    await slip.take(2, 10, 120);
    await slip.pullBack(2);
    expect(await slip.saysOfHand()).toContain("0 frames");
    await slip.letGo();
    await trim.pressShot(2);
    await slip.rest(500);
    expect((await editor.project()) === was).toBe(true);
  });

  for (const key of ["Control+z", "Alt+[", ",", "t", "Space"])
    test(`${key} meanwhile does nothing`, async ({ editor, page }) => {
      const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
      await trims(editor, trim, THREE);
      await slip.take(2, 10, 120);
      await page.keyboard.press(key);
      await slip.rest(600);
      expect(await editor.isPlaying()).toBe(false);
      await slip.letGo();
      expect(await trim.isOn()).toBe(true);
      expect(await shown(editor)).toEqual(expected(slipped(THREE, 2, -10)));
    });

  test("the film plays on, and it is the same", async ({ editor, page }) => {
    const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
    await trims(editor, trim, THREE);
    await editor.key("Space");
    await slip.rest(300);
    await slip.pull("shows", 2, 10, 120);
    expect(await editor.isPlaying()).toBe(true);
    await editor.stopIfPlaying();
    expect(await shown(editor)).toEqual(expected(slipped(THREE, 2, -10)));
  });

  test("far before the beginning of the scene, and in a film of one shot", async ({
    editor,
    page,
  }) => {
    const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
    const one: Shot[] = [{ from: 24, frames: 48, speed: 1 }];
    await trims(editor, trim, one);
    await slip.pull("shows", 1, 40, 48);
    expect(await shown(editor)).toEqual(expected(slipped(one, 1, -40)));
    await editor.undo();
    await trim.end();
    await editor.goToFrame(47);
    await slip.drop("before");
    expect(await shown(editor)).toEqual([{ frames: 1, first: 71, last: 71 }]);
    await editor.undo();
    await editor.goToFrame(1);
    await slip.drop("after");
    expect(await shown(editor)).toEqual([{ frames: 1, first: 24, last: 24 }]);
    await slip.drop("after");
    expect(await editor.message()).toContain("would have no frame left");
  });

  test("when nobody trims, a shot goes to another place among the others", async ({
    editor,
    page,
  }) => {
    const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
    await shots(editor);
    await slip.pull("shows", 2, -40, 120);
    const moved = [THREE[1], THREE[0], THREE[2]] as Shot[];
    expect(await shown(editor)).toEqual(expected(moved));
    await editor.undo();
    await editor.goToFrame(0);
    await trim.start();
    await slip.pull("shows", 2, -40, 120);
    expect(await shown(editor)).toEqual(expected(slipped(THREE, 2, 40)));
  });
});

test.describe("While the film plays", () => {
  onlyInNew();
  test.describe.configure({ timeout: 560_000 });
  const LONG = [24, 300, 24].map((from) => ({ from, frames: 240, speed: 1 }));

  for (const what of ["before", "after", "shorter"] as Drop[])
    test(`${what}: it is the frame that one sees, and it plays on`, async ({ editor, page }) => {
      covers("shot.trimTo");
      const slip = new TodaySlip(page);
      await shots(editor, LONG);
      await editor.lastShotGrows(false);
      const was = await editor.project();
      for (const from of [0, 200, 250, 500])
        await test.step(`from ${from}`, async () => {
          await editor.goToFrame(from);
          await editor.key("Space");
          await slip.rest(800);
          const at = await slip.dropNow(what);
          // Of the last shot nothing is left that could be played.
          const goesOn = what !== "after" || at < 480;
          expect(await editor.isPlaying()).toBe(goesOn);
          const there = await editor.frame();
          await slip.rest(500);
          if (goesOn) expect(await editor.frame(), "it goes on").toBeGreaterThan(there);
          await editor.stopIfPlaying();
          const is = await shown(editor);
          // The page can hear of one more frame, before it shows its number.
          const can = [at, at + 1, at + 2].map((n) =>
            JSON.stringify(expected(dropped(LONG, what, n))),
          );
          expect(can, `at ${at}`).toContain(JSON.stringify(is));
          await back(editor, was);
        });
    });

  test("the cut comes to what one sees, and it plays on", async ({ editor, page }) => {
    covers("shot.rollTo");
    const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
    await shots(editor, LONG);
    await editor.lastShotGrows(false);
    await trim.pressJoint(1);
    await editor.goToFrame(150);
    await editor.key("Space");
    await slip.rest(800);
    await slip.cutComes();
    expect(await editor.isPlaying()).toBe(true);
    await editor.stopIfPlaying();
    const [front = 0, second = 0, third] = await lengths(editor);
    expect(front).toBeGreaterThan(155);
    expect(front).toBeLessThan(200);
    expect([front + second, third]).toEqual([480, 240]);
  });

  test("what is around a cut is repeated: dropped there, it goes on", async ({ editor, page }) => {
    covers("shot.trimTo");
    const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
    await trims(editor, trim, THREE);
    await trim.goTo(3);
    await trim.around();
    await slip.dropNow("after");
    const all: number[] = [];
    for (let i = 0; i < 20; i++) {
      await slip.rest(300);
      all.push(await editor.frame());
    }
    expect(await editor.isPlaying()).toBe(true);
    expect(all.filter((n, i) => n < (all[i - 1] ?? 0)).length, "it begins anew").toBeGreaterThan(0);
  });
});

test.describe("What goes along, and what stays", () => {
  onlyInNew();
  test.describe.configure({ timeout: 560_000 });

  /** Where one begins to hear something, in frames. */
  async function heard(editor: FilmEditor) {
    const wave = hear(await editor.exportSound());
    const loud = (n: number) => wave.loud(n / 24 + 0.004, (n + 1) / 24 - 0.004) > 0.03;
    await editor.enter("join");
    return Array.from({ length: Math.round(wave.seconds * 24) }, (_, n) => n).filter(
      (n) => loud(n) && !loud(n - 1),
    );
  }
  const time = (frame: number) =>
    `00:00:0${Math.floor(frame / 24)}:${`${frame % 24}`.padStart(2, "0")}`;

  // The shots show 24 to 71, 48 to 71 and 24 to 71. The film has a sound at 54, the second shot
  // one in its picture 60, and the scene one at its moment 66, which is in all three.
  for (const { what, act, hears, markers } of [
    { what: "nothing", act: async () => {}, hears: [42, 54, 60, 66, 114], markers: [42, 54, 60] },
    {
      what: "what is 6 frames earlier",
      act: async (slip: TodaySlip) => void (await slip.pull("shows", 2, 6, 120)),
      hears: [42, 54, 66, 114],
      markers: [42, 54, 66],
    },
    {
      what: "what is 6 frames later",
      act: async (slip: TodaySlip) => void (await slip.pull("shows", 2, -6, 120)),
      hears: [42, 54, 60, 114],
      markers: [42, 54, 54],
    },
    {
      what: "it comes 6 frames later",
      act: async (slip: TodaySlip) => void (await slip.pull("stands", 2, 6, 120)),
      hears: [42, 54, 66, 72, 114],
      markers: [42, 54, 66],
    },
    {
      what: "it comes 6 frames earlier",
      act: async (slip: TodaySlip) => void (await slip.pull("stands", 2, -6, 120)),
      hears: [54, 60, 114],
      markers: [54, 54, 60],
    },
    {
      what: "what is before 57 is dropped",
      act: async (slip: TodaySlip, editor: FilmEditor) => {
        await editor.goToFrame(57);
        await slip.drop("before");
      },
      hears: [42, 51, 54, 57, 105],
      markers: [42, 51, 54],
    },
    {
      what: "what is after 63 is dropped",
      act: async (slip: TodaySlip, editor: FilmEditor) => {
        await editor.goToFrame(63);
        await slip.drop("after");
      },
      hears: [42, 54, 60, 105],
      markers: [42, 54, 60],
    },
    {
      what: "the cut comes to 63",
      act: async (slip: TodaySlip, editor: FilmEditor, trim: TodayTrim) => {
        await trim.end();
        await trim.pressJoint(1);
        await editor.goToFrame(63);
        await slip.cutComes();
      },
      hears: [42, 54, 60, 66, 114],
      // The picture of the last one is in no shot any more.
      markers: [42, 54, undefined],
    },
  ])
    test(`sounds and markers: ${what}`, async ({ editor, page }) => {
      covers("shot.slip", "shot.slide", "shot.trimTo", "shot.rollTo");
      const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
      await shots(editor);
      await editor.lastShotGrows(false);
      for (const [name, frame, goes] of [
        ["film", 54, "the film"],
        ["shot", 60, "the shot there"],
        ["scene", 66, "the scene there"],
      ] as const) {
        await editor.addSound(tone(`${name}.wav`, 0.04), frame);
        await editor.chooseSound(name);
        await editor.pick("Goes along with", goes);
        await editor.goToFrame(frame);
        await editor.key("m");
        await editor.pick("Goes along with", goes);
      }
      await editor.enter("join");
      await editor.goToFrame(0);
      await trim.start();
      await act(slip, editor, trim);
      expect(await heard(editor)).toEqual(hears);
      const are = (await editor.markers()).map(({ when }) => when);
      expect(are).toEqual(markers.map((frame) => (frame === undefined ? "" : time(frame))));
    });

  test("the other film stays as it is, byte for byte in its shots", async ({ editor, page }) => {
    const slip = new TodaySlip(page);
    await shots(editor);
    await editor.lastShotGrows(false);
    await editor.newFilm();
    const [first = "", second = ""] = await editor.films();
    await editor.chooseFilm(second);
    await editor.addShot();
    await editor.goToFrame(10);
    await slip.drop("before");
    const own = await lengths(editor);
    await editor.chooseFilm(first);
    expect(await shown(editor)).toEqual(expected(THREE));
    await editor.goToFrame(60);
    await slip.drop("after");
    expect(await lengths(editor)).toEqual([48, 12, 48]);
    await editor.chooseFilm(second);
    expect(await lengths(editor)).toEqual(own);
  });

  test("the exported pictures are those of before, at other places", async ({
    editor,
    page,
    lookAtFile,
  }) => {
    const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
    await editor.makeBox("Red", "#d01010");
    await editor.moveOver("Red", 96, [0.1, 0.9]);
    await editor.lastShotGrows(false);
    await editor.setFormat({ width: "320", height: "180" });
    await shots(editor);
    expect(await shown(editor)).toEqual(expected(THREE));
    const pictures = async (from: number, to: number) => {
      const all: Seen[] = [];
      for (const file of await editor.exportPictures({ from, to }))
        all.push(await lookAtFile(file));
      await editor.enter("join");
      return all;
    };
    // The scene from 24 to 71, and the second shot from 48 on.
    const scene = await pictures(0, 47);
    const at = (moment: number) => scene[moment - 24] as Seen;
    film.isOther(at(38), at(48), "ten frames");
    const are = async (from: number, ...moments: number[]) => {
      const is = await pictures(from, from + moments.length - 1);
      for (const [i, moment] of moments.entries())
        film.isSame(is[i] as Seen, at(moment), `frame ${from + i} and the moment ${moment}`);
    };
    await are(46, 70, 71, 48, 49);
    await editor.goToFrame(0);
    await trim.start();
    await slip.pull("shows", 2, 10, 120);
    await are(46, 70, 71, 38, 39);
    await are(70, 60, 61, 24, 25);
    await editor.goToFrame(0);
    if (!(await trim.isOn())) await trim.start();
    await slip.pull("stands", 2, -5, 120);
    await are(41, 65, 66, 38, 39);
    await trim.end();
    await editor.goToFrame(50);
    await slip.drop("before");
    await are(41, 65, 66, 45, 46);
  });
});

test.describe("Quick, and on other keyboards", () => {
  onlyInNew();
  test.describe.configure({ timeout: 560_000 });

  test("one after another, as fast as somebody can", async ({ editor, page }) => {
    covers("shot.trimTo", "shot.rollTo");
    const slip = new TodaySlip(page);
    await shots(editor);
    await editor.lastShotGrows(false);
    const was = await editor.project();
    for (const [at, keys, should, frame] of [
      [10, ["Alt+[", "Alt+["], [38, 24, 48], 0],
      [10, ["Alt+]", "Alt+]"], [10, 24, 48], 10],
      [10, ["Alt+[", "Alt+]"], [38, 24, 48], 0],
      [10, ["Alt+[", "ArrowRight", "ArrowRight", "Alt+["], [36, 24, 48], 0],
      [60, ["ArrowLeft", "ArrowLeft", "ArrowLeft", "Alt+]"], [48, 9, 48], 57],
      [20, ["Control+b", "Alt+["], [20, 28, 24, 48], 20],
      [10, ["Alt+[", "Control+z"], [48, 24, 48], 0],
      [10, ["ArrowDown", "ArrowRight", "ArrowRight", "Alt+]"], [48, 2, 48], 50],
      [20, ["Alt+[", "Alt+\\"], [28, 24, 48], 0],
    ] as const)
      await test.step(`${at}: ${keys.join(" ")}`, async () => {
        await editor.goToFrame(at);
        await slip.quick(...keys);
        expect.soft(await lengths(editor)).toEqual(should);
        expect.soft(await editor.frame()).toBe(frame);
        for (let i = 0; i < 4 && (await editor.project()) !== was; i++) await editor.undo();
        expect((await editor.project()) === was).toBe(true);
      });
  });

  test("a button pressed twice at once drops once", async ({ editor, page }) => {
    covers("shot.trimTo");
    const slip = new TodaySlip(page);
    await shots(editor);
    await editor.lastShotGrows(false);
    await editor.goToFrame(10);
    await slip.pressDropTwiceAtOnce("after");
    expect(await lengths(editor)).toEqual([10, 24, 48]);
    await editor.undo();
    await editor.goToFrame(10);
    await slip.pressDropTwiceAtOnce("before");
    const is = await lengths(editor);
    expect(is[0], "something was dropped").toBeLessThan(39);
    // #324, repaired
    expect(is).toEqual([38, 24, 48]);
  });

  test("the keys are at the same places with other letters, and a field keeps them", async ({
    editor,
    page,
  }) => {
    const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
    await shots(editor);
    await editor.lastShotGrows(false);
    const was = await editor.project();
    for (const [what, key, should] of [
      // What Alt writes there on a Mac, a Korean keyboard, a German one, and a key for accents.
      ["before", "\u201c", [38, 24, 48]],
      ["after", "\u2018", [10, 24, 48]],
      ["shorter", "\u20a9", [38, 24, 48]],
      ["before", "\u00fc", [38, 24, 48]],
      ["before", "Dead", [38, 24, 48]],
    ] as const) {
      await editor.goToFrame(10);
      await slip.dropForeign(what, key);
      expect(await lengths(editor), key).toEqual(should);
      await back(editor, was);
    }
    for (const key of ["\u314c", "X"]) {
      await trim.pressJoint(1);
      await editor.goToFrame(40);
      await slip.cutComes(key);
      expect(await lengths(editor), key).toEqual([40, 32, 48]);
      await back(editor, was);
    }
    await editor.goToFrame(10);
    const field = page.getByLabel("Timecode", { exact: true }).first();
    await field.click();
    await page.keyboard.press("Alt+[");
    await page.keyboard.press("Shift+X");
    await page.keyboard.press("Escape");
    await slip.rest(500);
    expect((await editor.project()) === was).toBe(true);
  });

  test("while one trims, and what was trimmed right before counts", async ({ editor, page }) => {
    const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
    await shots(editor);
    await editor.lastShotGrows(false);
    await editor.goToFrame(48);
    await trim.start();
    await trim.take("end");
    await trim.keys(",", ",");
    // The film has 118 frames now, and this is the middle of the second shot.
    await editor.pressRuler(58.5 / 118);
    const at = await editor.frame();
    await slip.drop("before");
    await trim.settles();
    expect(await lengths(editor)).toEqual([46, 24 - (at - 46), 48]);
    expect(await trim.isOn()).toBe(true);
  });

  for (const rate of ["23.976", "29.97", "60"])
    test(`with ${rate} frames a second`, async ({ editor, page }) => {
      const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
      await shots(editor);
      await editor.lastShotGrows(false);
      await editor.setFormat({ rate });
      await editor.enter("join");
      const [a = 0, b = 0, c = 0] = await lengths(editor);
      const was = await editor.project();
      const gives = async (...should: number[]) => {
        expect(await lengths(editor)).toEqual(should);
        await back(editor, was);
        await editor.enter("join");
      };
      await editor.goToFrame(7);
      await slip.drop("before");
      await gives(a - 7, b, c);
      await editor.goToFrame(7);
      await slip.drop("after");
      await gives(7, b, c);
      await trim.pressJoint(1);
      await editor.goToFrame(a + 7);
      await slip.cutComes();
      await gives(a + 7, b - 7, c);
      await editor.goToFrame(0);
      await trim.start();
      expect(await slip.pull("stands", 2, 7, a + b + c)).toContain("7 frames later");
      await gives(a + 7, b, c - 7);
    });

  test("Redo, a reload and the file have it too", async ({ editor, page }) => {
    const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
    await shots(editor);
    await editor.lastShotGrows(false);
    await editor.goToFrame(0);
    await trim.start();
    for (const [what, act] of [
      ["shows", () => slip.pull("shows", 2, 6, 120)],
      ["stands", () => slip.pull("stands", 2, 6, 120)],
    ] as const)
      await changes(editor, what, act);
    await slip.pull("shows", 2, 6, 120);
    await slip.pull("stands", 2, 6, 120);
    await trim.end();
    await editor.goToFrame(10);
    await slip.drop("before");
    const [is, was] = [await shown(editor), await editor.project()];
    const [should] = slid(slipped(THREE, 2, -6), 2, 6);
    expect(is).toEqual(expected(dropped(should, "before", 10)));
    await editor.waitUntilSaved();
    await editor.comeBack();
    expect((await editor.project()) === was, "after a reload").toBe(true);
    const files = unzip(await editor.download());
    await editor.newProject();
    await editor.openFolder(files);
    expect(await shown(editor), "opened again").toEqual(is);
  });

  test("in the window of the timeline, and the first window shows it", async ({ editor, page }) => {
    await shots(editor);
    await editor.lastShotGrows(false);
    const two = await editor.second("timeline");
    const there = page
      .context()
      .pages()
      .find((one) => one !== page);
    if (!there) throw new Error("no second window");
    const [slip, trim] = [new TodaySlip(there), new TodayTrim(there)];
    await two.goToFrame(10);
    await slip.drop("before");
    await two.goToFrame(0);
    await trim.start();
    await slip.pull("shows", 2, 6, 110);
    await slip.pull("stands", 2, 6, 110);
    await trim.end();
    await two.close();
    await editor.enter("join");
    const first = dropped(THREE, "before", 10);
    const [should] = slid(slipped(first, 2, -6), 2, 6);
    expect(await shown(editor)).toEqual(expected(should));
  });
});

test.describe("What is not in the film, and a scene alone", () => {
  onlyInNew();
  test.describe.configure({ timeout: 560_000 });

  test("a shot slides along those that are in the film", async ({ editor, page }) => {
    covers("shot.slide");
    const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
    const all = [...THREE, { from: 24, frames: 48, speed: 1 }];
    await shots(editor, all);
    await editor.lastShotGrows(false);
    await editor.change(3, "inFilm", false);
    await editor.enter("join");
    await editor.goToFrame(0);
    await trim.start();
    await slip.pull("stands", 2, 6, 120);
    const [should] = slid([THREE[0], THREE[1], THREE[2]] as Shot[], 2, 6);
    const is = await shown(editor);
    expect(is.filter(({ frames }) => frames)).toEqual(expected(should));
  });

  test("nothing is dropped of a film that is not on screen", async ({ editor, page }) => {
    covers("shot.trimTo", "shot.rollTo");
    const [slip, trim] = [new TodaySlip(page), new TodayTrim(page)];
    await shots(editor);
    await editor.lastShotGrows(false);
    await editor.goToFrame(10);
    await trim.pressJoint(1);
    const was = await editor.project();
    await editor.showScene("001 Scene 1");
    await slip.drop("before");
    await slip.drop("after");
    await slip.cutComes();
    expect((await editor.project()) === was).toBe(true);
  });
});
