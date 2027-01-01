import { covers, expect, isAsLoud, onlyInNew, test } from "./bc-app.ts";
import { fieldTests } from "./bc-fields.ts";
import { hear, tone } from "./bc-files.ts";

const TONE = () => tone("tone.wav", 2, 0.25, 440);
/** What a tone of 0.25 has as its loudness. */
const LOUD = 0.25 / Math.SQRT2;

test.describe("Sounds", () => {
  onlyInNew();
  test.describe.configure({ timeout: 150_000 });

  test("a sound is heard from where it was put, as loud as it is, and undo takes it away", async ({
    editor,
  }) => {
    await editor.addSound(TONE(), 24);
    expect(await editor.sounds()).toEqual(["tone"]);
    const is = hear(await editor.exportSound());
    expect(is.seconds).toBeCloseTo(10, 2);
    isAsLoud(is.loud(0, 0.99), 0, "before it");
    isAsLoud(is.loud(1.05, 2.95), LOUD, "in it");
    isAsLoud(is.loud(3.05, 10), 0, "behind it");
    await editor.undo();
    expect(await editor.sounds()).toEqual([]);
    await editor.redo();
    expect(await editor.sounds()).toEqual(["tone"]);
  });

  test("Listen plays what the file of the export has", async ({ editor }) => {
    await editor.addSound(TONE(), 24);
    const [heard, file] = [hear(await editor.listen()), hear(await editor.exportSound())];
    expect(heard.seconds).toBeCloseTo(file.seconds, 1);
    for (const at of [0.2, 1.5, 2.5, 4])
      isAsLoud(heard.loud(at, at + 0.4), file.loud(at, at + 0.4), `at ${at} s`);
  });

  test("6 dB more is twice as loud, and 6 less half", async ({ editor }) => {
    await editor.addSound(TONE(), 0);
    for (const [gain, times] of [
      ["6", 1.995],
      ["-6", 0.501],
      ["0", 1],
    ] as const) {
      await editor.changeSound("tone", "gain", gain);
      isAsLoud(hear(await editor.exportSound()).loud(0.5, 1.5), LOUD * times, `${gain} dB`);
    }
  });

  test("a gain that nothing can have is refused with the reason", async ({ editor }) => {
    await editor.addSound(TONE(), 0);
    const was = await editor.aboutSound("tone");
    for (const gain of ["1000", "loud"]) {
      await editor.changeSound("tone", "gain", gain);
      expect(await editor.message(), gain).not.toBe("");
      expect(await editor.aboutSound("tone"), gain).toEqual(was);
    }
  });

  test("pulled by hand it begins later, in one step, and is heard there", async ({ editor }) => {
    await editor.addSound(TONE(), 24);
    const was = await editor.aboutSound("tone");
    await editor.dragSound("tone", 200);
    const is = await editor.aboutSound("tone");
    expect(is.begins).not.toBe(was.begins);
    expect(is.length).toBe(was.length);
    const [, s = 0, f = 0] = /(\d\d):(\d\d)$/.exec(is.begins)?.map(Number) ?? [];
    const from = s + f / 24;
    expect(from).toBeGreaterThan(1);
    const heard = hear(await editor.exportSound());
    isAsLoud(heard.loud(0, from - 0.05), 0, "before it");
    isAsLoud(heard.loud(from + 0.05, from + 1.9), LOUD, "in it");
    await editor.undo();
    expect(await editor.aboutSound("tone")).toEqual(was);
  });

  test("its beginning, what is left out and its length, typed", async ({ editor }) => {
    await editor.addSound(TONE(), 0);
    await editor.changeSound("tone", "begins", "3s");
    await editor.changeSound("tone", "leftOut", "12f");
    await editor.changeSound("tone", "length", "1s");
    const is = hear(await editor.exportSound());
    const from = (await editor.aboutSound("tone")).begins === "00:00:03:12" ? 3.5 : 3;
    isAsLoud(is.loud(0, from - 0.05), 0, "before it");
    isAsLoud(is.loud(from + 0.05, from + 0.95), LOUD, "in it");
    isAsLoud(is.loud(from + 1.05, 9), 0, "behind it");
  });

  test("its end pulled to the left makes it shorter", async ({ editor }) => {
    await editor.addSound(TONE(), 0);
    const was = await editor.aboutSound("tone");
    await editor.dragSoundEnd("tone", "end", -100);
    expect((await editor.aboutSound("tone")).begins).toBe(was.begins);
    const heard = hear(await editor.exportSound());
    isAsLoud(heard.loud(0.05, 0.15), LOUD, "its beginning");
    isAsLoud(heard.loud(1.8, 1.95), 0, "where its end was");
    await editor.undo();
    expect(await editor.aboutSound("tone")).toEqual(was);
  });

  test("it fades in and out", async ({ editor }) => {
    await editor.addSound(TONE(), 0);
    await editor.changeSound("tone", "fadeIn", "1s");
    await editor.changeSound("tone", "fadeOut", "12f");
    const is = hear(await editor.exportSound());
    const parts = [0, 0.25, 0.5, 0.75].map((at) => is.loud(at, at + 0.2));
    expect(
      parts.every((one, i) => i === 0 || one > (parts[i - 1] ?? 1)),
      parts.join(),
    ).toBe(true);
    isAsLoud(is.loud(1.05, 1.45), LOUD, "between the two");
    expect(is.loud(1.9, 2)).toBeLessThan(is.loud(1.55, 1.65) * 0.6);
  });

  test("another name and another track, and back", async ({ editor }) => {
    await editor.addTrack("Music");
    await editor.addTrack("Effects");
    await editor.addSound(TONE(), 0);
    const was = await editor.aboutSound("tone");
    const other = (await editor.tracks()).find((name) => name !== was.track) as string;
    await editor.changeSound("tone", "track", other);
    expect((await editor.aboutSound("tone")).track).toBe(other);
    await editor.changeSound("tone", "name", "Bell");
    expect(await editor.sounds()).toEqual(["Bell"]);
    await editor.undo();
    await editor.undo();
    expect(await editor.aboutSound("tone")).toEqual(was);
  });

  test("deleted it is not heard, and undo brings all of it back", async ({ editor }) => {
    await editor.addSound(TONE(), 0);
    await editor.changeSound("tone", "gain", "3");
    const was = await editor.aboutSound("tone");
    await editor.deleteSound("tone");
    expect(await editor.sounds()).toEqual([]);
    await editor.undo();
    expect(await editor.aboutSound("tone")).toEqual(was);
  });

  test("a sound stays where it is heard when the shot under it is cut", async ({ editor }) => {
    // #28, repaired
    await editor.addSound(TONE(), 0);
    await editor.goToFrame(12);
    await editor.cutHere();
    const is = hear(await editor.exportSound());
    isAsLoud(is.loud(0.05, 1.95), LOUD, "in it");
    isAsLoud(is.loud(2.05, 9), 0, "behind it");
  });

  test("a file that is no sound is refused with the reason", async ({ editor }) => {
    await editor.addSound({ name: "broken.wav", bytes: Buffer.from("RIFF this is none") }, 0);
    expect(await editor.sounds()).toEqual([]);
    expect(await editor.message()).not.toBe("");
    expect(await editor.canUndo()).toBe(false);
  });
});

test.describe("Tracks", () => {
  onlyInNew();
  test.describe.configure({ timeout: 150_000 });

  test("a track that is off is not heard", async ({ editor }) => {
    await editor.addSound(TONE(), 0);
    const [track = ""] = await editor.tracks();
    await editor.changeTrack(track, "on", false);
    isAsLoud(hear(await editor.exportSound()).loud(0, 2), 0, "the track that is off");
    isAsLoud(hear(await editor.listen()).loud(0, 2), 0, "the track that is off, with Listen");
    await editor.undo();
    isAsLoud(hear(await editor.exportSound()).loud(0.1, 1.9), LOUD, "on again");
  });

  test("Only this plays one track with Listen, and the export has all of them", async ({
    editor,
  }) => {
    await editor.addTrack("Effects");
    await editor.addTrack("Music");
    const [one = "", two = ""] = await editor.tracks();
    await editor.addSound(TONE(), 0);
    await editor.changeSound("tone", "track", one);
    await editor.addSound(tone("low.wav", 2, 0.25, 220), 96);
    await editor.changeSound("low", "track", two);
    await editor.changeTrack(two, "alone", true);
    const all = hear(await editor.exportSound());
    isAsLoud(all.loud(0.1, 1.9), LOUD, "the first, exported");
    isAsLoud(all.loud(4.1, 5.9), LOUD, "the second, exported");
    const heard = hear(await editor.listen());
    isAsLoud(heard.loud(4.1, 5.9), LOUD, "the second, with Listen");
    // #203, repaired
    isAsLoud(heard.loud(0.1, 1.9), 0, "the first, with Listen");
  });

  test("on a locked track nothing can be pulled", async ({ editor }) => {
    await editor.addSound(TONE(), 24);
    const was = await editor.aboutSound("tone");
    const [track = ""] = await editor.tracks();
    await editor.changeTrack(track, "locked", true);
    await editor.dragSound("tone", 200);
    expect(await editor.aboutSound("tone")).toEqual(was);
  });

  test("a new name for a track, and a track goes with its sounds", async ({ editor }) => {
    await editor.addSound(TONE(), 0);
    const [track = ""] = await editor.tracks();
    await editor.renameTrack(track, "Bells");
    expect(await editor.tracks()).toEqual(["Bells"]);
    await editor.renameTrack("Bells", "");
    expect(await editor.tracks(), "an empty name is none").toEqual(["Bells"]);
    await editor.deleteTrack("Bells");
    expect(await editor.tracks()).toEqual([]);
    expect(await editor.sounds()).toEqual([]);
    await editor.undo();
    expect(await editor.tracks()).toEqual(["Bells"]);
    expect(await editor.sounds()).toEqual(["tone"]);
  });

  for (const track of ["Dialogue", "Effects", "Ambience", "Music"] as const)
    test(`a new track for ${track}`, async ({ editor }) => {
      await editor.addTrack(track);
      expect(await editor.tracks()).toEqual([track]);
      await editor.undo();
      expect(await editor.tracks()).toEqual([]);
      await editor.redo();
      expect(await editor.tracks()).toEqual([track]);
    });
});

test.describe("The numbers of a sound", () => {
  onlyInNew();
  const none = ["abc", ""];
  fieldTests(
    [
      { label: "Begins", usual: "48f", refused: none },
      { label: "Left out before", usual: "12f", refused: [...none, "-00:00:00:05"] },
      { label: "Length", usual: "24f", refused: ["abc", "0"] },
      { label: "Gain", usual: "3", refused: none, ends: ["-60"] },
      { label: "Fade in", usual: "12f", refused: [...none, "-00:00:00:05"] },
      { label: "Fade out", usual: "12f", refused: [...none, "-00:00:00:05"] },
    ],
    async (editor) => {
      await editor.addSound(TONE(), 24);
      await editor.chooseSound("tone");
    },
  );

  test("Goes along with the shot: when the shot moves, it moves, and it can end with it", async ({
    editor,
  }) => {
    test.setTimeout(200_000);
    await editor.change(1, "length", "48f");
    await editor.addShot();
    await editor.addSound(TONE(), 60);
    await editor.chooseSound("tone");
    await editor.pick("Goes along with", "the shot there");
    const before = hear(await editor.exportSound());
    isAsLoud(before.loud(2.55, 4.45), LOUD, "where it was put");
    await editor.change(1, "length", "72f");
    const after = hear(await editor.exportSound());
    isAsLoud(after.loud(2.05, 3.45), 0, "a second later it is silent there");
    isAsLoud(after.loud(3.55, 5.45), LOUD, "it moved with its shot");
    await editor.change(2, "length", "36f");
    await editor.chooseSound("tone");
    await editor.pick("At the end of the shot", "it ends too");
    isAsLoud(hear(await editor.exportSound()).loud(4.55, 5.4), 0, "behind the end of the shot");
  });

  test("Listen again after a change plays the new sound", async ({ editor }) => {
    await editor.addSound(TONE(), 0);
    isAsLoud(hear(await editor.listen()).loud(0.1, 1.9), LOUD, "first");
    await editor.changeSound("tone", "gain", "-6");
    isAsLoud(hear(await editor.listen()).loud(0.1, 1.9), LOUD * 0.501, "after -6 dB");
  });

  test("Delete takes the chosen sound away", async ({ editor }) => {
    covers("audio.deleteClip");
    await editor.addSound(TONE(), 0);
    await editor.chooseSound("tone");
    await editor.key("Delete");
    expect(await editor.sounds()).toEqual([]);
    expect(await editor.shots(), "and not the shot").toHaveLength(1);
  });

  test("what a track is for", async ({ editor }) => {
    await editor.addTrack("Effects");
    const all = await editor.choices("for");
    expect(all.length).toBeGreaterThan(2);
    for (const [i, name] of all.entries()) {
      if (name === (await editor.chosen("for"))) continue;
      await editor.pick("for", i);
      expect(await editor.chosen("for")).toBe(name);
    }
  });
});
