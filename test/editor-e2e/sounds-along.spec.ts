// A sound goes along with the film, a shot, a moment of a scene or a marker. Whatever happens to the
// shots, it is heard at its picture, and the right part of it. bc-markers.spec.ts has the first steps.
import { expect, onlyInNew, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";
import { hear } from "./bc-files.ts";
import { closely, partsIn, stairs } from "./sounds-along-files.ts";

const ALL = "12345678";
const WITH = {
  film: "the film",
  shot: "the shot there",
  scene: "the scene there",
  marker: "the marker Marker 1",
} as const;
type With = keyof typeof WITH;

/** What is heard in a film of so many quarters of a second, with parts that begin at these. */
function film(long: number, ...sounds: [from: number, parts?: string][]) {
  let all = "0".repeat(long);
  for (const [from, parts = ALL] of sounds)
    all = (all.slice(0, from) + parts + all.slice(from + parts.length)).slice(0, long);
  return all;
}
const heard = async (editor: FilmEditor) => partsIn(await editor.listen());

/** Three shots that show one scene from 0 to 2, from 2 to 5 and from 5 to 10 seconds. */
async function three(editor: FilmEditor) {
  await editor.enter("join");
  for (const frame of [48, 120]) {
    await editor.goToFrame(frame);
    await editor.cutHere();
  }
  expect((await editor.shots()).map(({ frames }) => frames)).toEqual([48, 72, 120]);
}
/** And a sound that begins at 3 seconds, in the second shot. */
async function ready(editor: FilmEditor, to: With) {
  await three(editor);
  if (to === "marker") {
    await editor.goToFrame(72);
    await editor.key("m");
    // A new one goes along with the film.
    await editor.pick("Goes along with", WITH.scene);
  }
  await editor.addSound(stairs(), 72);
  await editor.chooseSound("stairs");
  await editor.pick("Goes along with", WITH[to]);
  expect(await heard(editor), "the control").toBe(film(40, [12]));
}

test.describe("A sound stays at its picture", () => {
  onlyInNew();
  test.describe.configure({ timeout: 360_000 });

  type Change = { what: string; do: (editor: FilmEditor) => Promise<void> } & Record<With, string>;
  const at = (long: number, ...from: number[]) => film(long, ...from.map((one): [number] => [one]));
  const gone = at(28);
  const CHANGES: Change[] = [
    {
      what: "the shot before it gets a second longer",
      do: (e) => e.change(1, "length", "72f"),
      ...{ film: at(44, 12), shot: at(44, 16), scene: at(44, 16), marker: at(44, 16) },
    },
    {
      what: "its shot at half the speed",
      do: (e) => e.change(2, "speed", "50"),
      ...{ film: at(52, 12), shot: at(52, 16), scene: at(52, 16), marker: at(52, 16) },
    },
    {
      what: "its shot to the front",
      do: (e) => e.dragShot(2, -440),
      ...{ film: at(40, 12), shot: at(40, 4), scene: at(40, 4), marker: at(40, 4) },
    },
    {
      what: "its shot twice",
      do: (e) => e.double(2),
      ...{ film: at(52, 12), shot: at(52, 12), scene: at(52, 12, 24), marker: at(52, 12, 24) },
    },
    {
      what: "its shot is not in the film",
      do: (e) => e.change(2, "inFilm", false),
      ...{ film: at(28, 12), shot: gone, scene: gone, marker: gone },
    },
    {
      what: "its shot is taken out",
      do: (e) => e.takeOut(2),
      ...{ film: at(28, 12), shot: gone, scene: gone, marker: gone },
    },
  ];
  for (const to of Object.keys(WITH) as With[])
    test(`along with the ${to}`, async ({ editor }) => {
      await ready(editor, to);
      const was = await editor.project();
      for (const change of CHANGES)
        await test.step(change.what, async () => {
          await change.do(editor);
          expect(await heard(editor), change.what).toBe(change[to]);
          await editor.undo();
          expect((await editor.project()) === was, `${change.what}: undo`).toBe(true);
        });
      expect(await heard(editor), "after all of it").toBe(at(40, 12));
    });

  for (const to of ["shot", "scene"] as const)
    test(`a cut in the middle of it is not heard, along with the ${to}`, async ({ editor }) => {
      await ready(editor, to);
      const was = closely(await editor.listen());
      await editor.enter("join");
      await editor.goToFrame(96);
      await editor.cutHere();
      expect(await editor.shots()).toHaveLength(4);
      const is = closely(await editor.listen());
      expect(is).toHaveLength(was.length);
      const most = Math.max(...is.map((loud, i) => Math.abs(loud - (was[i] ?? 0))));
      expect(most, "it is the same sound all the time").toBeLessThan(0.002);
    });

  test("where a shot begins in the middle of it, its middle is heard", async ({ editor }) => {
    await ready(editor, "scene");
    await editor.enter("join");
    await editor.goToFrame(96);
    await editor.cutHere();
    await editor.takeOut(2);
    expect((await editor.shots()).map(({ frames }) => frames)).toEqual([48, 24, 120]);
    expect(await heard(editor)).toBe(film(32, [8, "5678"]));
  });

  test("a shot that runs backwards has it once", async ({ editor }) => {
    await ready(editor, "shot");
    await editor.change(2, "speed", "-100");
    const shot = hear(await editor.listen());
    expect(shot.loud(2, 2.05), "with the shot, at its beginning").toBeLessThan(0.001);
    expect(shot.loud(4.1, 4.15), "with the shot, when its picture came").toBeGreaterThan(0.02);
    await editor.chooseSound("stairs");
    await editor.undo();
    await editor.pick("Goes along with", WITH.scene);
    await editor.change(2, "speed", "-100");
    const scene = hear(await editor.listen());
    expect(scene.loud(4.1, 4.15), "with the scene, when its picture came").toBeGreaterThan(0.02);
    // #261, repaired
    expect(scene.loud(2, 2.05), "with the scene, at its beginning").toBeLessThan(0.001);
  });
});

test.describe("Where a sound ends", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });

  test("at the end of its shot: it goes on, ends too, or ends with the next shot", async ({
    editor,
  }) => {
    await three(editor);
    await editor.change(3, "length", "12f");
    await editor.addShot();
    // From 4 seconds: the shot ends after one more, the next one after one and a half.
    await editor.addSound(stairs(), 96);
    await editor.chooseSound("stairs");
    await editor.pick("Goes along with", WITH.shot);
    const long = Math.round(hear(await editor.listen()).seconds * 4);
    expect(long, "the control: there is more film than sound").toBeGreaterThanOrEqual(24);
    for (const [how, parts] of [
      ["it ends too", "1234"],
      ["it ends with the next shot", "123456"],
      ["it goes on", ALL],
    ] as const) {
      await editor.chooseSound("stairs");
      await editor.pick("At the end of the shot", how);
      expect(await heard(editor), how).toBe(film(long, [16, parts]));
    }
  });

  test("with its scene it goes on over the cuts of the scene, also when it ends with it", async ({
    editor,
  }) => {
    await ready(editor, "scene");
    for (const how of ["it ends too", "it ends with the next shot", "it goes on"]) {
      await editor.chooseSound("stairs");
      await editor.changeSound("stairs", "begins", "00:00:04:00");
      await editor.pick("When its scene is over", how);
      expect(await heard(editor), how).toBe(film(40, [16]));
    }
  });
});

test.describe("What a sound goes along with is chosen", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });

  for (const [track, to, end] of [
    ["Dialogue", WITH.scene, "it goes on"],
    ["Effects", WITH.shot, "it goes on"],
    ["Ambience", WITH.scene, "it ends too"],
    ["Music", WITH.film, undefined],
  ] as const)
    test(`a new one on ${track} goes along with ${to}`, async ({ editor }) => {
      await editor.addTrack(track);
      await editor.addSound(stairs(), 72);
      await editor.chooseSound("stairs");
      expect(await editor.chosen("Goes along with")).toBe(to);
      if (end)
        expect(
          await editor.chosen(
            to === WITH.scene ? "When its scene is over" : "At the end of the shot",
          ),
        ).toBe(end);
    });

  test("it is never moved by the choice, and undo, redo and a reload keep it", async ({
    editor,
  }) => {
    await ready(editor, "marker");
    for (const to of ["scene", "shot", "film", "marker"] as const) {
      await editor.chooseSound("stairs");
      await editor.pick("Goes along with", WITH[to]);
      expect(await editor.chosen("Goes along with")).toBe(WITH[to]);
      expect(await heard(editor), WITH[to]).toBe(film(40, [12]));
    }
    await editor.undo();
    await editor.chooseSound("stairs");
    expect(await editor.chosen("Goes along with"), "undo").toBe(WITH.film);
    await editor.redo();
    await editor.reload();
    await editor.chooseSound("stairs");
    expect(await editor.chosen("Goes along with"), "after a reload").toBe(WITH.marker);
    expect(await heard(editor), "after a reload").toBe(film(40, [12]));
  });

  test("pulled by hand or typed it has another moment, and still goes along", async ({
    editor,
  }) => {
    await ready(editor, "shot");
    await editor.changeSound("stairs", "begins", "00:00:00:12");
    expect(await heard(editor), "half a second after its shot").toBe(film(40, [10]));
    await editor.change(1, "length", "72f");
    expect(await heard(editor), "and with it").toBe(film(44, [14]));
  });

  test("its marker is deleted: it is heard where it was, and goes along with the scene", async ({
    editor,
  }) => {
    await ready(editor, "marker");
    await editor.pressFlag("Marker 1");
    await editor.press("Delete the marker");
    expect(await heard(editor)).toBe(film(40, [12]));
    await editor.chooseSound("stairs");
    expect(await editor.chosen("Goes along with")).toBe(WITH.scene);
    await editor.undo();
    await editor.chooseSound("stairs");
    expect(await editor.chosen("Goes along with"), "undo").toBe(WITH.marker);
  });

  test("one whose shot is gone is given to the shot before", async ({ editor }) => {
    await ready(editor, "shot");
    await editor.enter("join");
    await editor.goToFrame(24);
    await editor.cutHere();
    await editor.enter("shoot");
    await editor.chooseShot(3);
    await editor.pick("Take out, and its sounds", "go along with the shot before");
    expect((await editor.shots()).map(({ frames }) => frames)).toEqual([24, 24, 120]);
    expect(await heard(editor), "it stays at its time").toBe(film(28, [12]));
    await editor.change(1, "length", "12f");
    expect(await heard(editor), "and goes with the shot before").toBe(film(26, [10]));
  });

  test("one whose shot is gone gets a new place, whatever it went along with", async ({
    editor,
  }) => {
    await ready(editor, "shot");
    await editor.takeOut(2);
    expect(await heard(editor), "the control").toBe(film(28));
    const was = await editor.project();
    for (const to of ["scene", "film", "shot"] as const) {
      await editor.enter("sound");
      await editor.goToFrame(24);
      // It is listed with those that are not in the film.
      if (!(await editor.isPressed("stairs"))) await editor.press("stairs");
      await editor.pick("Goes along with", WITH[to]);
      expect(await heard(editor), WITH[to]).toBe(film(28, [4]));
      await editor.undo();
      expect((await editor.project()) === was, `${WITH[to]}: undo`).toBe(true);
    }
  });

  test("in a second film it goes along with the scene there, and the first has none of it", async ({
    editor,
  }) => {
    await ready(editor, "scene");
    const [first = ""] = await editor.films();
    await editor.newFilm();
    while ((await editor.shots()).length < 2) await editor.addShot();
    await editor.change(1, "length", "48f");
    await editor.change(2, "length", "144f");
    expect(await editor.sounds(), "a sound belongs to its film").toEqual([]);
    await editor.addSound(stairs("other.wav"), 72);
    await editor.chooseSound("other");
    await editor.pick("Goes along with", WITH.scene);
    // Both shots show the scene from its beginning, and so both show its moment.
    expect(await heard(editor)).toBe(film(32, [4], [12]));
    await editor.chooseFilm(first);
    expect(await editor.sounds()).toEqual(["stairs"]);
    expect(await heard(editor), "the first film").toBe(film(40, [12]));
  });

  test("a marker of the scene, pulled in a second film, goes where the hand is", async ({
    editor,
  }) => {
    await editor.goToFrame(72);
    await editor.key("m");
    await editor.pressFlag("Marker 1");
    await editor.pick("Goes along with", WITH.scene);
    const frame = async () => {
      await editor.enter("join");
      const when = (await editor.markers()).find(({ name }) => name === "Marker 1")?.when ?? "";
      expect(when, JSON.stringify(await editor.markers())).toMatch(/^\d\d:/);
      const [hours = 0, minutes = 0, seconds = 0, frames = 0] = when
        .slice(0, 11)
        .split(":")
        .map(Number);
      return ((hours * 60 + minutes) * 60 + seconds) * 24 + frames;
    };
    expect(await frame()).toBe(72);
    const [first = ""] = await editor.films();
    await editor.newFilm();
    await editor.addShot();
    await editor.change(1, "length", "96f");
    await expect.poll(frame, "a new shot begins at the moment that is on screen").toBe(0);
    await editor.pullFlag("Marker 1", 24);
    const is = await frame();
    expect(Math.abs(is - 24), `one second later: ${is}`).toBeLessThan(2);
    await editor.chooseFilm(first);
    expect(await frame(), "the same moment of the scene").toBe(is + 72);
    await editor.undo();
    expect(await frame(), "Undo").toBe(72);
  });
});
