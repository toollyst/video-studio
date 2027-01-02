// More time in the middle of a scene, or a part of it taken out. All that comes later goes along.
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
import { hear, tone, unzip } from "./bc-files.ts";
import { TodayTime } from "./time-today.ts";

const RED = "#d01010";
const SECOND = 705_600_000;
const FPS = 24;
const at = (frame: number) => Math.round((frame * SECOND) / FPS);

/** Closes the panel again, because a long answer leaves the picture no room. */
async function command(editor: FilmEditor, name: string, args: object = {}) {
  const answer = (await editor.command(name, args)) as Any;
  await editor.press("All commands");
  return answer;
}
/** As above, for what has to be done and not only asked. */
async function does(editor: FilmEditor, name: string, args: object) {
  expect(JSON.stringify(await editor.command(name, args)), name).toContain("Done");
}
let made = 0;
/** An id of its own kind that is not there yet. */
const id = (kind: string) =>
  `${kind}_01kdvd${String(Date.now() * 1000 + made++).padStart(20, "0")}`;
async function ids(editor: FilmEditor) {
  const all = await command(editor, "project.outline");
  const camera = all.entities.find((one: Any) => one.kind === "camera").id;
  return {
    film: all.films[0].id as string,
    scene: all.scenes[0].id as string,
    shots: all.shots.map((one: Any) => one.id) as string[],
    camera: all.placements.find((one: Any) => one.entity === camera).id as string,
    placed: (name: string): string => {
      const entity = all.entities.find((one: Any) => one.name === name).id;
      return all.placements.find((one: Any) => one.entity === entity).id;
    },
  };
}
const lengths = async (editor: FilmEditor) => (await editor.shots()).map(({ frames }) => frames);

/** A red box that goes to the left until frame 48 and to the right until 96, in a film of 120. */
async function moving(editor: FilmEditor) {
  await editor.makeBox("Red", RED);
  await editor.moveOver("Red", 48, [0.25, 0.8]);
  await editor.moveOver("Red", 96, [0.8, 0.8]);
  await editor.change(1, "length", "120f");
  await editor.chooseNothing();
  await editor.enter("join");
}
async function part(editor: FilmEditor, from: number, to: number) {
  await editor.goToFrame(from);
  await editor.partFromHere();
  await editor.goToFrame(to);
  await editor.partToHere();
}
/** What the page promises has to be what happens. Gives by how many frames the films change. */
const promised = (words: string) => {
  const [, count, more] = /, (\d+) frames? (more|less) in all films\.$/.exec(words) ?? [];
  return count ? Number(count) * (more === "more" ? 1 : -1) : 0;
};

test.describe("More time", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });
  test.beforeEach(() => covers("scene.insertTime", "scene.timeEffect"));

  test("it says what it does, does just that, and Undo brings all back", async ({
    editor,
    page,
  }) => {
    const time = new TodayTime(page);
    await moving(editor);
    await editor.goToFrame(24);
    expect(await time.seconds("1")).toBe("1");
    expect(await time.saysOfAdding()).toBe("1 shot changes, 24 frames more in all films.");
    await changes(
      editor,
      "Add time here",
      () => time.add(),
      async () => {
        expect(await lengths(editor)).toEqual([144]);
        expect(await editor.framesOf("Red")).toEqual([0, 24, 72, 120]);
        expect(await editor.frame(), "it stays where it is").toBe(24);
      },
    );
  });

  test("up to that moment every picture stays, and after the next point too", async ({
    editor,
    page,
    look,
  }) => {
    const time = new TodayTime(page);
    await moving(editor);
    const was = new Map<number, Seen>();
    for (const n of [0, 12, 24, 36, 48, 72, 96, 119]) {
      await editor.goToFrame(n);
      was.set(n, await look(`frame ${n} before`));
    }
    film.isOther(was.get(0) as Seen, was.get(24) as Seen, "the picture a second later");
    await editor.goToFrame(24);
    await time.seconds("1");
    await time.add();
    const isSame = async (before: number, now: number) => {
      await editor.goToFrame(now);
      film.isSame(await look(`frame ${now} after`), was.get(before) as Seen, `frame ${before}`);
    };
    for (const n of [0, 12, 24]) await isSame(n, n);
    for (const n of [48, 72, 96, 119]) await isSame(n, n + 24);
    // On its way it only takes longer: nowhere it is where it was not before.
    await editor.goToFrame(36);
    const red = film.redIsAt(await look("frame 36 after"));
    expect(red.x).toBeLessThan(film.redIsAt(was.get(24) as Seen).x);
    expect(red.x).toBeGreaterThan(film.redIsAt(was.get(48) as Seen).x);

    // The same part taken out again: every picture is the one from the start.
    await part(editor, 24, 47);
    await time.takeOut();
    expect(await lengths(editor)).toEqual([120]);
    for (const n of was.keys()) await isSame(n, n);
  });

  for (const { where, frame, seconds, becomes } of [
    { where: "at the first frame", frame: 0, seconds: "1", becomes: [96, 72] },
    { where: "in the first shot", frame: 24, seconds: "1", becomes: [96, 72] },
    { where: "at the last frame of a shot", frame: 71, seconds: "1", becomes: [96, 48] },
    { where: "at the first frame of the next one", frame: 72, seconds: "1", becomes: [96, 72] },
    { where: "at the last frame", frame: 119, seconds: "1", becomes: [96, 72] },
    { where: "one frame", frame: 24, seconds: "1/24", becomes: [73, 49] },
    { where: "a whole day", frame: 24, seconds: "86400", becomes: [2_073_672, 2_073_648] },
  ])
    test(`${seconds} s ${where}, and two shots show the same moments`, async ({ editor, page }) => {
      const time = new TodayTime(page);
      await editor.change(1, "length", "72f");
      // The second one begins anew with the scene, so it shows the same moments again.
      const { film: of, scene, camera } = await ids(editor);
      const second = { id: id("sh"), film: of, scene, camera, length: at(48), t: 0 };
      await does(editor, "shot.add", second);
      await editor.enter("join");
      expect(await lengths(editor)).toEqual([72, 48]);
      await editor.goToFrame(frame);
      await time.seconds(seconds);
      const more = (becomes[0] as number) + (becomes[1] as number) - 120;
      expect(promised(await time.saysOfAdding())).toBe(more);
      const was = await editor.project();
      await time.add();
      expect(await lengths(editor)).toEqual(becomes);
      await editor.undo();
      expect((await editor.project()) === was).toBe(true);
    });

  test("less than half a frame moves the points, and the shot stays as long as it is", async ({
    editor,
    page,
  }) => {
    const time = new TodayTime(page);
    await moving(editor);
    const red = (await ids(editor)).placed("Red");
    const points = async () =>
      (await command(editor, "motion.legs", { placement: red })).points.map((one: Any) => one.t);
    await editor.goToFrame(24);
    await time.seconds("0.014");
    expect(await time.saysOfAdding()).toBe(
      "1 shot changes, and the films stay as long as they are.",
    );
    await changes(
      editor,
      "0.014 s",
      () => time.add(),
      async () => {
        expect(await lengths(editor)).toEqual([120]);
        const more = 0.014 * SECOND;
        expect(await points()).toEqual([0, at(24), at(48) + more, at(96) + more]);
      },
    );
  });

  test("after the end of everything there is nothing to do, and no step for Undo", async ({
    editor,
    page,
  }) => {
    const time = new TodayTime(page);
    await editor.change(1, "length", "72f");
    const { scene } = await ids(editor);
    const was = await editor.project();
    const late = { scene, t: 50 * SECOND, d: SECOND };
    expect(await command(editor, "scene.timeEffect", late)).toEqual({
      shots: 0,
      frames: 0,
      gone: [],
    });
    await command(editor, "scene.insertTime", { ...late, seed: id("sd") });
    expect((await editor.project()) === was).toBe(true);
    await editor.undo();
    expect(await lengths(editor), "Undo takes back what was before it").not.toEqual([72]);
    expect(await time.canTakeOut()).toBe("");
  });

  test("what is no time for it is refused with the reason", async ({ editor, page }) => {
    const time = new TodayTime(page);
    await time.seconds("2");
    for (const text of ["0", "-1", "abc", "", "0.0005", "86401", "1e9", "1,5"])
      await refuses(editor, `"${text}"`, async () =>
        expect(await time.seconds(text), "the last good one stays").toBe("2"),
      );
    expect(Number(await time.seconds("0.5+0.5")), "it calculates").toBe(1);
  });

  test("while the film plays it says nothing, and can still be done", async ({ editor, page }) => {
    const time = new TodayTime(page);
    await moving(editor);
    await time.seconds("1");
    await editor.play();
    expect(await time.saysOfAdding()).toBe("");
    await time.add();
    expect(await editor.isPlaying(), "it goes on").toBe(true);
    await editor.stopIfPlaying();
    expect(await lengths(editor)).toEqual([144]);
    await editor.undo();
    expect(await lengths(editor)).toEqual([120]);
  });

  test("it is there again after coming back, and in the file", async ({ editor, page, look }) => {
    const time = new TodayTime(page);
    await moving(editor);
    await editor.goToFrame(24);
    await time.seconds("1");
    await time.add();
    await editor.goToFrame(60);
    const was = await look("before");
    const project = await editor.project();
    const isAll = async (how: string) => {
      await editor.enter("join");
      expect(await lengths(editor), how).toEqual([144]);
      expect(await editor.framesOf("Red"), how).toEqual([0, 24, 72, 120]);
      await editor.goToFrame(60);
      film.isSame(await look(how), was, how);
    };
    await editor.waitUntilSaved();
    await editor.comeBack();
    expect((await editor.project()) === project, "the same after coming back").toBe(true);
    await isAll("after coming back");
    const files = unzip(await editor.download());
    await editor.newProject();
    await editor.openFolder(files);
    await isAll("from the file");
  });

  test("the exported pictures are those of the page", async ({ editor, page, lookAtFile }) => {
    const time = new TodayTime(page);
    await moving(editor);
    await editor.exportSize("720p");
    const files = async (from: number, to: number) => {
      const all = [];
      for (const file of await editor.exportPictures({ from, to }))
        all.push(await lookAtFile(file));
      return all;
    };
    const [early, late] = [await files(22, 24), await files(96, 98)];
    film.isOther(early[0] as Seen, late[0] as Seen, "another moment");
    await editor.goToFrame(24);
    await time.seconds("1");
    await time.add();
    for (const [i, seen] of (await files(22, 24)).entries())
      film.isSame(seen, early[i] as Seen, `frame ${22 + i}`);
    for (const [i, seen] of (await files(120, 122)).entries())
      film.isSame(seen, late[i] as Seen, `frame ${96 + i}`);
  });
});

test.describe("A part taken out", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });
  test.beforeEach(() => covers("scene.removeTime", "scene.timeEffect"));

  test("without a part it says how to choose one", async ({ editor, page }) => {
    const time = new TodayTime(page);
    await moving(editor);
    expect(await time.canTakeOut()).toBe("");
    expect(await time.whyNot()).toContain('Choose the part with "Part from here"');
    await part(editor, 10, 19);
    expect(await time.canTakeOut()).toBe("Take the part out");
    await editor.wholeFilm();
    expect(await time.canTakeOut()).toBe("");
  });

  for (const { from, to, way } of [
    { from: 60, to: 83, way: "between two points" },
    { from: 0, to: 23, way: "from the first frame on" },
    { from: 96, to: 119, way: "up to the end" },
    { from: 50, to: 50, way: "one frame" },
  ])
    test(`${way}: ${from} to ${to}`, async ({ editor, page }) => {
      const time = new TodayTime(page);
      await moving(editor);
      await part(editor, from, to);
      const less = to - from + 1;
      expect(promised(await time.saysOfTakingOut())).toBe(-less);
      await changes(
        editor,
        "Take the part out",
        () => time.takeOut(),
        async () => {
          expect(await lengths(editor)).toEqual([120 - less]);
          const points = await editor.framesOf("Red");
          for (const was of [0, 48, 96]) {
            if (was < from) expect(points, "before it").toContain(was);
            if (was > to) expect(points, "after it").toContain(was - less);
          }
          expect(await editor.part(), "nothing is chosen any more").toBeUndefined();
          expect(await time.canTakeOut()).toBe("");
        },
      );
    });

  test("a shot of which nothing is left goes only when the button says so", async ({
    editor,
    page,
  }) => {
    const time = new TodayTime(page);
    await moving(editor);
    for (const n of [48, 72]) {
      await editor.goToFrame(n);
      await editor.cutHere();
    }
    await editor.enter("join");
    expect(await lengths(editor)).toEqual([48, 24, 48]);
    await part(editor, 40, 79);
    expect(await time.canTakeOut()).toBe("Take the part and these shots out");
    expect(await time.saysOfTakingOut()).toContain("Nothing is left of 001-0020.");
    await changes(
      editor,
      "the second shot too",
      () => time.takeOut(),
      async () => expect(await lengths(editor)).toEqual([40, 40]),
    );
    const was = await editor.project();
    await part(editor, 0, 119);
    await time.takeOut();
    expect(await editor.shots(), "the whole film").toEqual([]);
    await editor.undo();
    expect((await editor.project()) === was).toBe(true);
  });

  test("a part in which the shots do not go on with each other is refused", async ({
    editor,
    page,
  }) => {
    const time = new TodayTime(page);
    await editor.change(1, "length", "72f");
    const { film: of, scene, camera } = await ids(editor);
    await does(editor, "shot.add", { id: id("sh"), film: of, scene, camera, length: at(48), t: 0 });
    await editor.enter("join");
    await part(editor, 60, 80);
    expect(await time.canTakeOut()).toBe("");
    expect(await time.whyNot()).toContain("do not go on with each other");
  });

  test("pressed twice at once it takes out only what was chosen", async ({ editor, page }) => {
    const time = new TodayTime(page);
    await moving(editor);
    await part(editor, 10, 19);
    await time.takeOutTwiceAtOnce();
    const is = await lengths(editor);
    expect(is[0], "something was taken out").toBeLessThanOrEqual(110);
    // #309, repaired
    expect(is).toEqual([110]);
  });

  test("before the part everything is where it was, and the page says what turns", async ({
    editor,
    page,
  }) => {
    const time = new TodayTime(page);
    await editor.makeBox("Red", RED);
    await editor.moveOver("Red", 48, [0.7, 0.9]);
    await editor.moveOver("Red", 120, [0.2, 0.6]);
    await editor.enter("move");
    await editor.chooseNamed("Red");
    await editor.pick("Looks", "Where it goes");
    const red = (await ids(editor)).placed("Red");
    const where = async (frame: number) =>
      command(editor, "where", { placement: red, t: at(frame) });
    const frames = [0, 12, 24, 30, 33, 35];
    const was: Any[] = [];
    for (const n of frames) was.push(await where(n));
    await editor.chooseNothing();
    await editor.enter("join");
    await part(editor, 36, 71);
    await time.takeOut();
    const turned = [];
    for (const [i, n] of frames.entries()) {
      const is = await where(n);
      expect(Math.hypot(...is.p.map((x: number, k: number) => x - was[i].p[k]))).toBeLessThan(1e-6);
      const cos = is.facing.reduce(
        (sum: number, x: number, k: number) => sum + x * was[i].facing[k],
        0,
      );
      turned.push((Math.acos(Math.min(1, cos)) * 180) / Math.PI);
    }
    // #305: it looks ahead on its way, and that is another one now. The page says how much.
    const most = Math.max(...turned);
    expect(most, "degrees").toBeGreaterThan(1);
    const said = page.getByRole("status").filter({ hasText: "it looks where it goes" });
    // #326, repaired: it says what is after the part as well.
    await expect(said).toHaveText(
      /up to \d+° otherwise before that too, from [\d.]+ s on, and up to \d+° otherwise after that$/,
    );
    const number = Number(/up to (\d+)°/.exec((await said.textContent()) ?? "")?.[1]);
    expect(Math.abs(number - most), `${number} and ${most}`).toBeLessThan(5);
  });
});

test.describe("After the last point of a path", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });

  test("what looks where it goes looks as before, or the page says that it does not", async ({
    editor,
    page,
  }) => {
    covers("scene.removeTime");
    const time = new TodayTime(page);
    await editor.makeBox("Red", RED);
    await editor.change(1, "length", "200f");
    const red = (await ids(editor)).placed("Red");
    const layer = { take: id("tk"), layer: id("ly") };
    for (const [n, p] of [
      [0, [-3, 0.5, 0]],
      [48, [0, 0.5, 1]],
      [96, [2, 0.5, -1]],
    ] as const)
      await does(editor, "motion.setPointAt", {
        ...{ placement: red, t: at(n), p, point: id("pt"), start: id("pt") },
        ...layer,
      });
    await editor.press("All commands");
    await editor.enter("move");
    await editor.chooseNamed("Red");
    await editor.pick("Looks", "Where it goes");
    await editor.chooseNothing();
    const looks = async (frame: number) =>
      (await command(editor, "where", { placement: red, t: at(frame) })).facing as number[];
    const was = await looks(119);
    await part(editor, 48, 95);
    await time.takeOut();
    expect(await lengths(editor)).toEqual([152]);
    const is = await looks(71);
    const cos = is.reduce((sum, x, i) => sum + x * (was[i] ?? 0), 0);
    const turned = (Math.acos(Math.min(1, cos)) * 180) / Math.PI;
    const said = page.getByRole("status").filter({ hasText: "it looks where it goes" });
    const says = (await said.allTextContents()).join();
    // #326, repaired
    expect(turned < 0.1 || / after /.test(says), `${turned} degrees, and "${says}"`).toBe(true);
  });
});

test.describe("Shots of the scene", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });
  test.beforeEach(() => covers("scene.insertTime", "scene.removeTime", "scene.timeEffect"));

  for (const { speed, frames, more } of [
    { speed: "200", frames: 48, more: 12 },
    { speed: "50", frames: 192, more: 48 },
    { speed: "-100", frames: 96, more: 24 },
    { speed: "-200", frames: 48, more: 12 },
  ])
    test(`at ${speed} % it shows all that it showed, and the new time`, async ({
      editor,
      page,
    }) => {
      const time = new TodayTime(page);
      await editor.change(1, "length", "96f");
      await editor.change(1, "speed", speed);
      await editor.enter("join");
      expect(await lengths(editor)).toEqual([frames]);
      const { film: of } = await ids(editor);
      const shown = async () => {
        const all: number[] = [];
        const [long = 0] = await lengths(editor);
        for (let n = 0; n < long; n += 4)
          all.push((await command(editor, "film.at", { film: of, T: at(n) })).t / SECOND);
        return all;
      };
      const was = await shown();
      const { scene } = await ids(editor);
      const args = { scene, t: 2 * SECOND, d: SECOND };
      const effect = await command(editor, "scene.timeEffect", args);
      expect(effect).toEqual({ shots: 1, frames: more, gone: [] });
      await does(editor, "scene.insertTime", { ...args, seed: id("sd") });
      await editor.enter("join");
      expect(await lengths(editor)).toEqual([frames + more]);
      const is = await shown();
      // Without the new time it shows the same moments in the same order.
      const old = is.filter((t) => t <= 2 || t >= 3).map((t) => (t > 2 ? t - 1 : t));
      for (const t of was)
        expect(Math.min(...old.map((x) => Math.abs(x - t))), `the moment ${t}`).toBeLessThan(0.35);
      expect(Math.min(...old)).toBeCloseTo(Math.min(...was), 1);
      const back = { scene, from: 2 * SECOND, to: 3 * SECOND, seed: id("sd") };
      await does(editor, "scene.removeTime", back);
      expect(await shown(), "the same as at the start").toEqual(was);
      expect(await time.saysOfAdding()).not.toBe("");
    });

  test("a shot that stands still keeps its picture and its length", async ({ editor, page }) => {
    const time = new TodayTime(page);
    await moving(editor);
    const { film: of, scene, camera } = await ids(editor);
    const still = id("sh");
    const args = { id: still, film: of, scene, camera, length: at(24), t: at(60) };
    await does(editor, "shot.add", args);
    await does(editor, "shot.setTimeMap", { shot: still, rate: [0, 1], keep: "length" });
    await editor.enter("join");
    expect(await lengths(editor)).toEqual([120, 24]);
    const shows = async (n: number) => (await command(editor, "film.at", { film: of, T: at(n) })).t;
    expect(await shows(130)).toBe(at(60));
    await editor.goToFrame(24);
    await time.seconds("1");
    await time.add();
    expect(await lengths(editor)).toEqual([144, 24]);
    expect(await shows(154), "the same moment, which is later now").toBe(at(84));
  });

  test("those of a second film go along, and other scenes stay", async ({ editor, page }) => {
    const time = new TodayTime(page);
    await editor.change(1, "length", "96f");
    const { scene, camera } = await ids(editor);
    const [two, other, their] = [id("fi"), id("sc"), id("pl")];
    await does(editor, "film.create", { id: two, name: "Second" });
    await does(editor, "shot.add", {
      ...{ id: id("sh"), film: two, scene, camera },
      ...{ length: at(48), t: at(24) },
    });
    const sky = { kind: "day" };
    await does(editor, "scene.create", { id: other, name: "Other", newLocation: id("lo"), sky });
    const entity = (await command(editor, "project.outline")).entities.find(
      (one: Any) => one.kind === "camera",
    ).id;
    await does(editor, "placement.drop", { id: their, scene: other, entity, p: [0, 1.6, 8] });
    await does(editor, "shot.add", {
      ...{ id: id("sh"), film: two, scene: other, camera: their },
      ...{ length: at(24), t: 0 },
    });
    const both = async () => {
      const all = [];
      for (const name of ["Film", "Second"]) {
        await editor.chooseFilm(name);
        all.push(await lengths(editor));
      }
      return all;
    };
    await editor.enter("join");
    expect(await both()).toEqual([[96], [48, 24]]);
    await editor.chooseFilm("Film");
    await editor.goToFrame(36);
    await time.seconds("1");
    expect(await time.saysOfAdding()).toBe("2 shots change, 48 frames more in all films.");
    await time.add();
    expect(await both()).toEqual([[120], [72, 24]]);
    await editor.undo();
    // The other scene is on screen now.
    await editor.chooseFilm("Second");
    await editor.goToFrame(60);
    expect(await time.saysOfAdding()).toBe("1 shot changes, 24 frames more in all films.");
    await time.add();
    expect(await both()).toEqual([[96], [48, 48]]);
  });

  test("a shot that is not in the film goes along, and is not counted", async ({
    editor,
    page,
  }) => {
    const time = new TodayTime(page);
    await editor.change(1, "length", "72f");
    await editor.addShot();
    await editor.change(2, "length", "48f");
    await editor.change(2, "inFilm", false);
    await editor.enter("join");
    await editor.goToFrame(24);
    await time.seconds("1");
    const says = await time.saysOfAdding();
    await time.add();
    const { film: of } = await ids(editor);
    const { frames } = await command(editor, "film.frames", { film: of });
    expect(frames).toBe(96);
    const { shots } = await command(editor, "project.outline");
    expect(shots.map(({ length }: Any) => length)).toEqual([at(96), at(72)]);
    // #310, repaired
    expect(promised(says)).toBe(24);
  });

  test("a scene that is seen alone gets it at its own moment", async ({ editor, page }) => {
    const time = new TodayTime(page);
    await moving(editor);
    const name = (await editor.choices("Show")).find((one) => one.includes("Scene 1")) as string;
    await editor.showScene(name);
    await editor.goToTime("00:00:01:00");
    await time.seconds("1");
    expect(await time.saysOfAdding()).toBe("1 shot changes, 24 frames more in all films.");
    expect(await time.canTakeOut()).toBe("");
    await time.add();
    await editor.showFilm();
    expect(await lengths(editor)).toEqual([144]);
    expect(await editor.framesOf("Red")).toEqual([0, 24, 72, 120]);
  });

  test("a part added and taken out again leaves the other shots as they were", async ({
    editor,
    page,
  }) => {
    const time = new TodayTime(page);
    await editor.change(1, "length", "48f");
    await editor.addShot();
    await editor.change(2, "length", "48f");
    await editor.change(2, "speed", "200");
    await editor.enter("join");
    const was = await lengths(editor);
    expect(was).toEqual([48, 24]);
    for (let i = 0; i < 2; i++) {
      await editor.goToFrame(24);
      await time.seconds("1/24");
      await time.add();
      expect((await lengths(editor))[0]).toBe(49);
      await part(editor, 25, 25);
      await time.takeOut();
      expect((await lengths(editor))[0]).toBe(48);
    }
    // #308, repaired
    expect(await lengths(editor)).toEqual(was);
  });

  test("so does a time that is no whole number of frames", async ({ editor, page }) => {
    const time = new TodayTime(page);
    await editor.change(1, "length", "48f");
    await editor.addShot();
    await editor.change(2, "length", "48f");
    await editor.change(2, "speed", "200");
    await editor.enter("join");
    for (let i = 0; i < 2; i++) {
      await editor.goToFrame(24);
      await time.seconds("0.7");
      await time.add();
      expect((await lengths(editor))[0], "16.8 frames are 17").toBe(65);
      await part(editor, 24, 40);
      await time.takeOut();
      expect((await lengths(editor))[0]).toBe(48);
    }
    // #327, repaired
    expect(await lengths(editor)).toEqual([48, 24]);
  });

  for (const shots of [2, 3])
    test(`${shots} shots of a camera that moves: all of them keep their pictures`, async ({
      editor,
      page,
    }) => {
      const time = new TodayTime(page);
      const { film: of, camera } = await ids(editor);
      const keep = { take: id("tk"), layer: id("ly"), start: id("pt") };
      for (const [i, n] of [0, 48, 96, 192].entries())
        await does(editor, "motion.setPointAt", {
          ...{ placement: camera, t: at(n), p: [i, 1.6, 8], point: id("pt") },
          ...keep,
        });
      for (const n of [48, 96].slice(0, shots - 1))
        await does(editor, "shot.split", { id: id("sh"), film: of, t: at(n) });
      await editor.enter("join");
      const was = await lengths(editor);
      const grown = [(was[0] as number) + 24, ...was.slice(1)];
      await editor.goToFrame(36);
      await time.seconds("1");
      await time.add();
      // #306: the time is for the whole scene, so nobody is asked about its shots.
      expect(await time.asks()).toBe("");
      expect(await lengths(editor)).toEqual(grown);
    });
});

/** The first time at which each marker and sound is there, in frames of the film. */
async function places(editor: FilmEditor) {
  const { film: of } = await ids(editor);
  const { markers } = await command(editor, "film.markers", { film: of });
  const { sounds } = await command(editor, "film.sounds", { film: of });
  const frame = (t: number | undefined) => (t === undefined ? -1 : Math.round((t / SECOND) * FPS));
  return Object.fromEntries([
    ...markers.map((one: Any) => [one.name, frame(one.at[0])]),
    ...sounds.map((one: Any) => [one.name, frame(one.start)]),
  ]) as Record<string, number>;
}

test.describe("Markers and sounds", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });
  test.beforeEach(() => covers("scene.insertTime", "scene.removeTime"));

  async function marked(editor: FilmEditor, frame: number, goes: string) {
    await editor.goToFrame(frame);
    await editor.key("m");
    await editor.pick("Goes along with", goes);
  }

  test("markers of the scene and of a shot go along, those of the film stay", async ({
    editor,
    page,
  }) => {
    const time = new TodayTime(page);
    await editor.change(1, "length", "120f");
    await editor.enter("join");
    await marked(editor, 24, "the scene there"); // 1
    await marked(editor, 72, "the scene there"); // 2
    await marked(editor, 30, "the shot there"); // 3
    await marked(editor, 80, "the shot there"); // 4
    await marked(editor, 84, "the film"); // 5
    const names = [1, 2, 3, 4, 5].map((n) => `Marker ${n}`);
    const all = async () => {
      const is = await places(editor);
      return names.map((name) => is[name]);
    };
    expect(await all()).toEqual([24, 72, 30, 80, 84]);
    await editor.goToFrame(48);
    await time.seconds("1");
    await time.add();
    expect(await all()).toEqual([24, 96, 30, 104, 84]);
    await part(editor, 48, 71);
    await time.takeOut();
    expect(await all(), "the same part taken out").toEqual([24, 72, 30, 80, 84]);
    // What is inside of the part comes to where that begins.
    await part(editor, 60, 83);
    await time.takeOut();
    expect(await all()).toEqual([24, 60, 30, 60, 84]);
  });

  test("a marker that goes along with another one stays as far from it", async ({
    editor,
    page,
  }) => {
    const time = new TodayTime(page);
    await editor.change(1, "length", "120f");
    await editor.enter("join");
    await marked(editor, 72, "the scene there");
    await marked(editor, 24, "the marker Marker 1");
    await marked(editor, 48, "the scene there");
    await marked(editor, 96, "the marker Marker 3");
    await editor.goToFrame(60);
    await time.seconds("1");
    await time.add();
    const is = await places(editor);
    expect([is["Marker 1"], is["Marker 3"]]).toEqual([96, 48]);
    // #307: what goes along with a marker stays as far from that as it was.
    expect([is["Marker 2"], is["Marker 4"]]).toEqual([48, 96]);
  });

  test("a point that goes along with a marker moves once, and not twice", async ({
    editor,
    page,
  }) => {
    const time = new TodayTime(page);
    await moving(editor);
    await editor.enter("move");
    await editor.goToFrame(48);
    await editor.chooseNamed("Red");
    await editor.key("m");
    await editor.pick("Goes along with", "the scene there");
    await editor.chooseNamed("Red");
    await editor.press("Choose point 2");
    await editor.pick("Goes with", "Marker 1");
    await editor.chooseNothing();
    await editor.enter("join");
    await editor.goToFrame(24);
    await time.seconds("1");
    await time.add();
    expect(await editor.framesOf("Red")).toEqual([0, 24, 72, 120]);
    expect((await places(editor))["Marker 1"]).toBe(72);
  });

  test("sounds of the scene and of the shot are heard later, that of the film is not", async ({
    editor,
    page,
  }) => {
    const time = new TodayTime(page);
    await editor.change(1, "length", "120f");
    for (const [name, frame, goes] of [
      ["scene", 72, "the scene there"],
      ["shot", 96, "the shot there"],
      ["film", 12, "the film"],
    ] as const) {
      await editor.addSound(tone(`${name}.wav`, 0.5), frame);
      await editor.chooseSound(name);
      await editor.pick("Goes along with", goes);
    }
    const heard = async () => {
      const wave = hear(await editor.exportSound());
      const is: number[] = [];
      for (let n = 0; n < wave.seconds * 2 - 0.1; n++)
        if (wave.loud(n / 2 + 0.05, n / 2 + 0.45) > 0.05) is.push(n / 2);
      return { is, seconds: Math.round(wave.seconds * 100) / 100 };
    };
    expect(await heard()).toEqual({ is: [0.5, 3, 4], seconds: 5 });
    await editor.enter("join");
    await editor.goToFrame(48);
    await time.seconds("1");
    await time.add();
    expect(await heard()).toEqual({ is: [0.5, 4, 5], seconds: 6 });
    await editor.undo();
    expect(await heard()).toEqual({ is: [0.5, 3, 4], seconds: 5 });
  });

  test("with a sound of the scene on a locked track nothing changes at all", async ({
    editor,
    page,
  }) => {
    const time = new TodayTime(page);
    await editor.change(1, "length", "120f");
    await editor.addSound(tone("beep.wav", 0.5), 72);
    await editor.chooseSound("beep");
    await editor.pick("Goes along with", "the scene there");
    await editor.changeTrack("Effects", "locked", true);
    await editor.enter("join");
    await editor.goToFrame(48);
    await refuses(editor, "a locked track", () => time.add());
    expect(await editor.message()).toContain("locked");
    expect(await lengths(editor)).toEqual([120]);
  });
});

/** All numbers in an answer that say what is there, and not when something begins or ends. */
function numbers(is: Any): number[] {
  if (typeof is === "number") return [is];
  if (Array.isArray(is)) return is.flatMap(numbers);
  if (!is || typeof is !== "object") return [];
  const when = [
    "t",
    "T",
    "keys",
    "spans",
    "from",
    "to",
    "begins",
    "ends",
    "start",
    "end",
    "own",
    "len",
  ];
  return Object.entries(is).flatMap(([name, one]) => (when.includes(name) ? [] : numbers(one)));
}

test.describe("Everything that changes with time", () => {
  onlyInNew();
  test.describe.configure({ timeout: 400_000 });
  test.beforeEach(() => covers("scene.insertTime", "scene.removeTime"));

  test("paths, followers, values, camera, focus, sky, fog: as before, and then later", async ({
    editor,
  }) => {
    const { scene, camera } = await ids(editor);
    const own = () => ({ take: id("tk"), layer: id("ly") });
    const all: Record<string, string> = {};
    const box = async (name: string, p: number[]) => {
      const [entity, placement] = [id("en"), id("pl")];
      const body = { shape: "box", params: { size: [0.6, 0.6, 0.6] } };
      await does(editor, "entity.create", { id: entity, name, kind: "shape", body });
      await does(editor, "placement.drop", { id: placement, scene, entity, p });
      all[name] = placement;
      return placement;
    };
    const key = async (of: string, field: string, keys: [number, unknown][]) => {
      const layer = own();
      for (const [t, v] of keys)
        await does(editor, "motion.setValueKey", { of, field, t: t * SECOND, v, ...layer });
    };
    const way = async (placement: string, points: [number, number[]][]) => {
      const layer = own();
      for (const [t, p] of points)
        await does(editor, "motion.setPointAt", {
          ...{ placement, t: t * SECOND, p, point: id("pt"), start: id("pt") },
          ...layer,
        });
    };
    const red = await box("red", [-3, 0.5, 0]);
    await way(red, [
      [0, [-3, 0.5, 0]],
      [2, [0, 0.5, 1]],
      [4, [2, 0.5, -1]],
    ]);
    const follower = await box("follower", [-3, 1.5, 0]);
    await does(editor, "camera.follow", {
      ...{ placement: follower, target: red, offset: [0, 1, 0], soft: 0.5 },
      ...own(),
    });
    const child = await box("child", [-3, 1, 1]);
    await does(editor, "placement.setParent", { placement: child, parent: red });
    await key(child, "place.y", [
      [1, 1],
      [3, 2],
      [5, 1],
    ]);
    const size = await box("size", [3, 0.5, -2]);
    await key(size, "at.s", [
      [1, [1, 1, 1]],
      [3, [2, 2, 2]],
    ]);
    const looks = await box("looks", [3, 0.5, 2]);
    await does(editor, "motion.setFacing", { placement: looks, kind: "at", target: red, ...own() });
    const fast = await box("fast", [-3, 0.5, 3]);
    await way(fast, [
      [0, [-3, 0.5, 3]],
      [3, [0, 0.5, 3]],
      [6, [0, 0.5, 5]],
    ]);
    await does(editor, "motion.stretch", { placement: fast, rate: 2 });
    for (const args of [
      { target: red, t: SECOND, blend: SECOND / 2 },
      { distance: 5, t: 3 * SECOND, blend: SECOND },
    ])
      await does(editor, "camera.setFocus", { camera, ...args, ...own() });
    await does(editor, "camera.addSpan", {
      ...{ placement: camera, level: "head", kind: "look", target: red },
      ...{ t: 1.5 * SECOND, len: 2 * SECOND, blend: SECOND / 2 },
      ...own(),
    });
    await key(camera, "body.lens", [
      [0, 35],
      [5, 70],
    ]);
    await does(editor, "scene.setHour", { scene, time: 36_000, t: 0 });
    await does(editor, "scene.setHour", { scene, time: 64_800, haze: 3, t: 4 * SECOND });
    await does(editor, "scene.setFog", { scene, density: 0.01, t: SECOND });
    await does(editor, "scene.setFog", { scene, density: 0.1, t: 3 * SECOND });

    const now = async (second: number) => {
      const t = Math.round(second * SECOND);
      const is: Record<string, number[]> = {};
      for (const [name, placement] of Object.entries(all)) {
        const { p, facing } = (await editor.command("where", { placement, t })) as Any;
        is[name] = [...p, ...facing];
      }
      for (const [name, question, args] of [
        ["values", "value.overTime", { of: size }],
        ["focus", "camera.focus", { camera }],
        ["sky", "scene.sky", { scene }],
        ["fog", "scene.fog", { scene }],
      ] as const)
        is[name] = numbers(await editor.command(question, { ...args, t }));
      const seen = (await editor.command("camera.explain", { placement: camera, t })) as Any;
      is.camera = numbers([seen.p, seen.pan, seen.tilt, seen.lens]);
      return is;
    };
    const isSame = (is: Record<string, number[]>, was: Record<string, number[]>, what: string) => {
      for (const [name, before] of Object.entries(was)) {
        const after = is[name] ?? [];
        expect(after.length, `${what}: ${name}`).toBe(before.length);
        const most = Math.max(0, ...before.map((x, i) => Math.abs(x - (after[i] as number))));
        expect(most, `${what}: ${name}`).toBeLessThan(1e-3);
      }
    };
    const moments = [0, 0.75, 1.25, 1.75, 2.75, 3.5, 6, 7];
    const was = [];
    for (const t of moments) was.push(await now(t));
    // Without this the comparison would say nothing.
    for (const name of Object.keys(was[0] as object).filter((one) => one !== "size"))
      expect(JSON.stringify(was[2]?.[name]) !== JSON.stringify(was[6]?.[name]), name).toBe(true);
    const more = { scene, t: 1.25 * SECOND, d: SECOND, seed: id("sd") };
    await does(editor, "scene.insertTime", more);
    for (const [i, t] of moments.entries()) {
      if (t <= 1.25) isSame(await now(t), was[i] as Record<string, number[]>, `${t} s`);
      // After the last point of all of them nothing is on its way any more.
      if (t >= 6) isSame(await now(t + 1), was[i] as Record<string, number[]>, `${t} s, later`);
    }
    const less = { scene, from: 1.25 * SECOND, to: 2.25 * SECOND, seed: id("sd") };
    await does(editor, "scene.removeTime", less);
    for (const [i, t] of moments.entries())
      isSame(await now(t), was[i] as Record<string, number[]>, `${t} s, taken out again`);
  });
});

test.describe("In the example", () => {
  onlyInExample();
  test.describe.configure({ timeout: 300_000 });

  test("time in the second shot, and taken out again: every picture is the same", async ({
    editor,
    page,
    look,
  }) => {
    covers("scene.insertTime", "scene.removeTime", "scene.timeEffect");
    const time = new TodayTime(page);
    await editor.stopIfPlaying();
    await editor.enter("join");
    expect(await lengths(editor)).toEqual([360, 240, 300, 480]);
    const was = new Map<number, Seen>();
    for (const n of [0, 200, 400, 480, 1379]) {
      await editor.goToFrame(n);
      was.set(n, await look(`frame ${n} before`));
    }
    const isSame = async (before: number, now: number) => {
      await editor.goToFrame(now);
      film.isSame(await look(`frame ${before} after`), was.get(before) as Seen, `frame ${before}`);
    };
    await editor.goToFrame(480);
    await time.seconds("1");
    expect(await time.saysOfAdding()).toBe("3 shots change, 60 frames more in all films.");
    await time.add();
    expect(await lengths(editor)).toEqual([360, 300, 300, 480]);
    for (const n of [0, 200, 400, 480]) await isSame(n, n);
    await part(editor, 480, 539);
    await time.takeOut();
    expect(await lengths(editor)).toEqual([360, 240, 300, 480]);
    for (const n of was.keys()) await isSame(n, n);
  });
});
