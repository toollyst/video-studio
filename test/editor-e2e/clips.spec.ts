// Video files as material. The page cannot show one: a shot shows a scene, and a thing has pictures
// that stand still. It says so, and what is heard in such a file can be used like any other sound.
import { deflateSync } from "node:zlib";
import { covers, expect, film, onlyInNew, refuses, type Seen, test } from "./bc-app.ts";
import type { File, FilmEditor } from "./bc-editor.ts";
import { hear, unzip } from "./bc-files.ts";
import { type Place, TodayClips } from "./clips-today.ts";
import { partsIn, stairs } from "./sounds-along-files.ts";

const ALL = "12345678";
/** What is heard in so many quarters of a second, when these begin there. */
const heard = (long: number, from: number, parts = ALL) =>
  ("0".repeat(from) + parts + "0".repeat(long)).slice(0, long);

/**
 * A video of two seconds, made by the page itself, in which something else is heard in each quarter
 * of a second. Without sound there is none in the file.
 */
async function clip(
  editor: FilmEditor,
  { sound = true, rate = 24 }: { sound?: boolean; rate?: number } = {},
): Promise<File> {
  // A small one is made sooner.
  await editor.setFormat({ width: "320", height: "180" });
  if (rate !== 24) await editor.setFormat({ rate: String(rate) });
  if (sound) await editor.addSound(stairs(), 0);
  await editor.change(1, "length", "2s");
  const { bytes } = await editor.exportVideo();
  await editor.newProject();
  return { name: "clip.mp4", bytes };
}

/** The beginning of a file of this kind, which is enough to see that it is none that can be read. */
const starts = (name: string, ...parts: (string | number[])[]): File => ({
  name,
  bytes: Buffer.concat([...parts.map((one) => Buffer.from(one as string)), Buffer.alloc(4000)]),
});
const OTHERS: File[] = [
  starts("clip.webm", [0x1a, 0x45, 0xdf, 0xa3, 0x9f, 0x42, 0x86, 0x81, 1], "webm"),
  starts("clip.mov", [0, 0, 0, 20], "ftypqt  ", [0, 0, 2, 0], "qt  "),
  starts("clip.avi", "RIFF", [0, 16, 0, 0], "AVI LIST"),
  starts("moving.gif", "GIF89a", [64, 0, 64, 0, 0xf0, 0, 0]),
];

const CRC = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let i = 0; i < 8; i++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});
/** A PNG whose picture is red first and blue half a second later, and so on. */
function movingPng(): File {
  const part = (name: string, ...all: Buffer[]) => {
    const data = Buffer.concat([Buffer.from(name), ...all]);
    let crc = 0xffffffff;
    for (const byte of data) crc = (CRC[(crc ^ byte) & 255] as number) ^ (crc >>> 8);
    const [long, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
    long.writeUInt32BE(data.length - 4);
    sum.writeUInt32BE((crc ^ 0xffffffff) >>> 0);
    return Buffer.concat([long, data, sum]);
  };
  const number = (...all: number[]) => {
    const bytes = Buffer.alloc(4 * all.length);
    all.forEach((one, i) => void bytes.writeUInt32BE(one, 4 * i));
    return bytes;
  };
  const row = (...color: number[]) =>
    Buffer.from([0, ...Array.from({ length: 64 }, () => color).flat()]);
  const picture = (...color: number[]) =>
    deflateSync(Buffer.concat(Array.from({ length: 64 }, () => row(...color))));
  const shown = (n: number) =>
    part("fcTL", number(n, 64, 64, 0, 0), Buffer.from([0, 1, 0, 2, 0, 0]));
  const bytes = Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 13, 10, 26, 10]),
    part("IHDR", number(64, 64), Buffer.from([8, 2, 0, 0, 0])),
    part("acTL", number(2, 0)),
    ...[shown(0), part("IDAT", picture(220, 0, 0))],
    ...[shown(1), part("fdAT", number(2), picture(0, 0, 220))],
    part("IEND"),
  ]);
  return { name: "moving.png", bytes };
}

test.describe("A video where a picture is asked for", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });

  for (const place of ["a thing", "the sky"] as Place[])
    test(`${place}: it says that a video is no picture, and nothing changes`, async ({
      editor,
      page,
      look,
    }) => {
      covers("picture.add");
      const clips = new TodayClips(page);
      const own = await clip(editor);
      await editor.makeBox("Red", "#d01010");
      await editor.enter("place");
      await editor.chooseNamed("Red");
      const before = await look("before");
      for (const file of [own, ...OTHERS]) {
        await refuses(editor, file.name, () => clips.give(place, file));
        expect(await editor.message()).toContain(`${file.name}: this is no PNG`);
      }
      film.isSame(await look("after all of them"), before);
    });

  test("a picture that moves stands still: its first one is there all the time", async ({
    editor,
    page,
    lookAtFile,
  }) => {
    const clips = new TodayClips(page);
    await editor.makeBox("White", "#ffffff");
    await editor.exportSize("720p");
    await editor.enter("place");
    await editor.chooseNamed("White");
    await clips.give("a thing", movingPng(), "image/png");
    const seen: Seen[] = [];
    for (const frame of [0, 15, 40]) {
      const [file] = await editor.exportPictures({ from: frame, to: frame });
      if (!file) throw new Error("no picture");
      seen.push(await lookAtFile(file));
    }
    const [first, ...others] = seen;
    if (!first) throw new Error("no picture");
    expect(film.redIsAt(first).size, "its first picture is red").toBeGreaterThan(0.005);
    for (const other of others) film.isSame(other, first);
  });
});

test.describe("What is heard in a video", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });

  for (const rate of [24, 30])
    test(`of ${rate} frames a second: all of it is heard when it was, and it stays so`, async ({
      editor,
    }) => {
      covers("sound.add");
      const own = await clip(editor, { rate });
      await editor.addSound(own, 72);
      const now = () => editor.exportSound().then(partsIn);
      expect(await editor.sounds()).toEqual(["clip.mp4"]);
      expect(await editor.aboutSound("clip.mp4")).toMatchObject({
        begins: "00:00:03:00",
        leftOut: "00:00:00:00",
        length: "00:00:02:00",
      });
      expect(await now()).toBe(heard(40, 12));
      const wave = hear(await editor.exportSound());
      expect(wave.loud(2.9, 2.998), "just before it").toBeLessThan(0.002);
      expect(wave.loud(3.002, 3.02), "its very beginning").toBeGreaterThan(0.02);
      expect(wave.loud(4.97, 4.998), "its very end").toBeGreaterThan(0.2);
      expect(wave.loud(5.002, 5.1), "just behind it").toBeLessThan(0.002);
      await editor.undo();
      expect(await editor.sounds()).toEqual([]);
      await editor.redo();
      await editor.waitUntilSaved();
      await editor.comeBack();
      expect(await now(), "after a reload").toBe(heard(40, 12));
      const files = unzip(await editor.download());
      await editor.newProject();
      await editor.openFolder(files);
      expect(await now(), "opened again").toBe(heard(40, 12));
    });

  test("a video without sound is refused with the reason", async ({ editor, page }) => {
    const clips = new TodayClips(page);
    const own = await clip(editor, { sound: false });
    await editor.enter("sound");
    await refuses(editor, "a video without sound", () => clips.give("a sound", own));
    expect(await editor.message()).toBe("clip.mp4: it is an MP4 without any sound");
    for (const file of OTHERS) await refuses(editor, file.name, () => clips.give("a sound", file));
    expect(await editor.sounds()).toEqual([]);
  });

  test("twice the same one: each has its own part and loudness, and the file is kept once", async ({
    editor,
  }) => {
    const own = await clip(editor);
    await editor.addSound(own, 24);
    await editor.changeSound("clip.mp4", "name", "first");
    await editor.addSound(own, 120);
    await editor.changeSound("clip.mp4", "leftOut", "1s");
    await editor.changeSound("first", "length", "1s");
    // The first second of the one and the last one of the other, where they were heard before.
    const all = "0000123400000000000000005678000000000000";
    expect(partsIn(await editor.exportSound())).toBe(all);
    await editor.changeSound("first", "gain", "-6.0206");
    const wave = hear(await editor.exportSound());
    const [one, other] = [wave.loud(1.78, 1.97), wave.loud(6.03, 6.22)];
    expect(one, "the first one is half as loud").toBeCloseTo((4 * 0.05) / 2 / Math.SQRT2, 2);
    expect(other, "and the other one as before").toBeCloseTo((5 * 0.05) / Math.SQRT2, 2);
    const kept = unzip(await editor.download()).filter(({ name }) => name.startsWith("assets/"));
    expect(kept.map(({ bytes }) => bytes.equals(own.bytes))).toEqual([true]);
  });
});

test.describe("The sound of a clip ends where its file ends", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });

  test("pulled at its beginning: what was left out comes back, and no more than there is", async ({
    editor,
  }) => {
    covers("audio.trimClip");
    const own = await clip(editor);
    await editor.addSound(own, 72);
    const was = await editor.aboutSound("clip.mp4");
    await editor.dragSoundEnd("clip.mp4", "start", -200);
    expect(await editor.aboutSound("clip.mp4")).toEqual(was);
    await editor.dragSoundEnd("clip.mp4", "start", 60);
    const less = await editor.aboutSound("clip.mp4");
    expect(less.leftOut, "less of it").not.toBe(was.leftOut);
    await editor.dragSoundEnd("clip.mp4", "start", -300);
    expect(await editor.aboutSound("clip.mp4")).toEqual(was);
    expect(partsIn(await editor.exportSound())).toBe(heard(40, 12));
  });

  for (const how of ["pulled", "typed"])
    test(`${how} longer than its file: nothing more is heard, and it fades out where the file ends`, async ({
      editor,
    }) => {
      const own = await clip(editor);
      await editor.addSound(own, 72);
      await editor.changeSound("clip.mp4", "fadeOut", "1s");
      const was = hear(await editor.exportSound());
      const shape = (is: typeof was) =>
        Array.from({ length: 80 }, (_, i) => is.loud(i / 8, (i + 1) / 8).toFixed(3));
      expect(was.loud(4.9, 4.99), "the control: it fades out").toBeLessThan(0.06);
      if (how === "pulled") await editor.dragSoundEnd("clip.mp4", "end", 200);
      else await editor.changeSound("clip.mp4", "length", "4s");
      expect((await editor.aboutSound("clip.mp4")).length, "it is longer").not.toBe("00:00:02:00");
      expect(shape(hear(await editor.exportSound()))).toEqual(shape(was));
      await editor.undo();
      expect((await editor.aboutSound("clip.mp4")).length).toBe("00:00:02:00");
    });
});

test.describe("In a shot with another speed", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });

  // The shot shows the scene from 2 to 5 seconds, and the sound begins at 3.
  const SHOT = "the shot there";
  const SCENE = "the scene there";
  for (const [speed, frames, along] of [
    ["200", 36, { [SHOT]: heard(34, 10), [SCENE]: heard(34, 10) }],
    ["50", 144, { [SHOT]: heard(52, 16), [SCENE]: heard(52, 16) }],
    ["-100", 72, { [SHOT]: heard(40, 16), [SCENE]: heard(40, 16) }],
    // A picture that stands never comes to where the sound begins.
    ["0", 72, { [SHOT]: heard(40, 12), [SCENE]: heard(40, 0, "") }],
  ] as [string, number, Record<string, string>][])
    for (const [to, all] of Object.entries(along))
      test(`${speed} %, along with ${to}: it begins at its picture, and is as fast as before`, async ({
        editor,
      }) => {
        const own = await clip(editor);
        await editor.enter("join");
        for (const frame of [48, 120]) {
          await editor.goToFrame(frame);
          await editor.cutHere();
        }
        await editor.addSound(own, 72);
        await editor.chooseSound("clip.mp4");
        await editor.pick("Goes along with", to);
        expect(partsIn(await editor.exportSound()), "the control").toBe(heard(40, 12));
        await editor.change(2, "speed", speed);
        expect((await editor.shots()).map((shot) => shot.frames)).toEqual([48, frames, 120]);
        expect(partsIn(await editor.exportSound())).toBe(all);
        await editor.undo();
        expect(partsIn(await editor.exportSound()), "after Undo").toBe(heard(40, 12));
      });
});
