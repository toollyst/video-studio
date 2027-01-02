import { expect, film, isAsLoud, known, onlyInNew, test } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";
import { hear, sizeOfPng, tone } from "./bc-files.ts";

const RED = "#d01010";
/** A red box that goes to the left in 24 frames, in a film of 30. */
async function moving(editor: FilmEditor) {
  await editor.makeBox("Red", RED);
  await editor.moveOver("Red", 24, [0.2, 0.8]);
  await editor.change(1, "length", "30f");
  await editor.enter("join");
}

test.describe("Pictures", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });

  test("every one is the picture of the page at its frame", async ({
    editor,
    look,
    lookAtFile,
  }) => {
    await moving(editor);
    await editor.drawBest();
    const seen = new Map();
    for (const n of [9, 10, 11, 12]) {
      await editor.goToFrame(n);
      seen.set(n, await look(`frame ${n} on the page`));
    }
    // Without this the comparison would say nothing.
    film.isOther(seen.get(9), seen.get(12), "the picture three frames later");
    const files = await editor.exportPictures({ from: 9, to: 12 });
    expect(files).toHaveLength(4);
    expect(sizeOfPng(files[0] as (typeof files)[number])).toEqual([1920, 1080]);
    for (const [i, file] of files.entries())
      film.isSame(await lookAtFile(file), seen.get(9 + i), `frame ${9 + i}`);
  });

  test("only the chosen shot, and the names say which frames these are", async ({ editor }) => {
    await moving(editor);
    await editor.goToFrame(27);
    await editor.cutHere();
    await editor.exportSize("720p");
    await editor.chooseShot(2);
    const files = await editor.exportChosen();
    expect(files).toHaveLength(3);
    expect(sizeOfPng(files[0] as (typeof files)[number])).toEqual([1280, 720]);
    expect(new Set(files.map((file) => file.name)).size).toBe(3);
  });

  test("a part whose end is before its beginning is refused with the reason", async ({
    editor,
  }) => {
    await moving(editor);
    expect(await editor.refusedPart("20f", "5f")).toContain("comes after");
    expect(await editor.refusedPart("0f", "9999f")).toContain("goes from");
    expect(await editor.refusedPart("abc", "5f")).toContain("no time");
  });

  test("the size set in the film is the size of the files", async ({ editor }) => {
    // #10, repaired
    await moving(editor);
    await editor.setFormat({ width: "640" });
    await editor.setFormat({ height: "400" });
    const [file] = await editor.exportPictures({ from: 0, to: 0 });
    expect(file && sizeOfPng(file)).toEqual([640, 400]);
  });
});

test.describe("Video", () => {
  onlyInNew();
  test.describe.configure({ timeout: 400_000 });

  test("it is as long and as large as the film, and shows its frames", async ({
    editor,
    look,
    lookAtVideo,
    lengthOfVideo,
  }) => {
    await moving(editor);
    await editor.exportSize("720p");
    await editor.drawBest();
    const seen = new Map();
    for (const n of [2, 12, 15, 28]) {
      await editor.goToFrame(n);
      seen.set(n, await look(`frame ${n} on the page`));
    }
    film.isOther(seen.get(12), seen.get(15), "the picture three frames later");
    const video = await editor.exportVideo();
    const is = await lengthOfVideo(video);
    expect(is).toMatchObject({ width: 1280, height: 720 });
    expect(Math.abs(is.seconds - 30 / 24)).toBeLessThan(0.05);
    for (const n of [2, 12, 28]) {
      const there = await lookAtVideo(video, (n + 0.5) / 24);
      film.isNearly(there, seen.get(n), `frame ${n}`);
    }
    film.isOther(await lookAtVideo(video, 15.5 / 24), seen.get(12), "frame 15 beside frame 12");
  });

  test("its sound is the sound of the film", async ({ editor, hearVideo }) => {
    await moving(editor);
    await editor.addSound(tone("tone.wav", 0.5, 0.25, 440), 12);
    await editor.exportSize("720p");
    await editor.exportHow("Its sound", 1);
    const is = await hearVideo(await editor.exportVideo());
    isAsLoud(is.loud(0, 0.45), 0, "before the tone");
    isAsLoud(is.loud(0.55, 0.95), 0.25 / Math.SQRT2, "in the tone");
  });

  test("two films of one project get two names", async ({ editor }) => {
    await editor.change(1, "length", "4f");
    await editor.exportSize("720p");
    const one = await editor.exportVideo();
    await editor.newFilm();
    await editor.addShot();
    await editor.change(1, "length", "4f");
    await editor.exportSize("720p");
    const two = await editor.exportVideo();
    // Decided, and not made yet.
    known(49);
    expect(two.name).not.toBe(one.name);
  });
});

test.describe("Sound", () => {
  onlyInNew();
  test("WAV and FLAC say the same, and are as long as the film", async ({ editor, hearVideo }) => {
    await editor.addSound(tone("tone.wav", 2, 0.25, 440), 24);
    const wav = hear(await editor.exportSound());
    const flac = await hearVideo(await editor.exportFlac());
    expect(wav.seconds).toBeCloseTo(10, 2);
    expect(flac.seconds).toBeCloseTo(10, 2);
    for (const at of [0.2, 1.5, 3.5])
      isAsLoud(flac.loud(at, at + 0.4), wav.loud(at, at + 0.4), `${at} s`);
  });
});

test.describe("What is chosen in Export", () => {
  onlyInNew();
  test.describe.configure({ timeout: 200_000 });

  const numbers = [
    "Edges",
    "Corners",
    "How far for them",
    "Shadows",
    "Softest rim",
    "Shadows of a lamp",
    "Lamps end at",
    "Out of focus",
    "Largest circle",
    "Motion blur at",
    "Longest streak",
    "Pictures in a frame",
  ];
  for (const what of numbers)
    test(`${what}: typed, too much, nothing, and Escape`, async ({ editor }) => {
      // #99, #169, #184, #185, #186 and #187, repaired
      // They are there for a quality of one's own only.
      const all = await editor.exportChoices("Quality of the pictures");
      await editor.exportHow(
        "Quality of the pictures",
        all.findIndex((one) => one.name === "My own"),
      );
      const was = await editor.exportNumber(what);
      expect(await editor.typeForExport(what, "1000000"), "far too much").toBe(was);
      const [, min = Number.NaN, max = Number.NaN] = (
        /goes from ([\d.]+) to ([\d.]+)/.exec(await editor.message()) ?? []
      ).map(Number);
      expect(max, `it says how far it goes: ${await editor.message()}`).toBeGreaterThan(min);
      for (const end of [min, max])
        expect(Number(await editor.typeForExport(what, `${end}`)), `${end}`).toBe(end);
      await editor.typeForExport(what, was);
      for (const none of ["abc", "-5", ""]) {
        expect(await editor.typeForExport(what, none), `"${none}"`).toBe(was);
        if (none) expect(await editor.message(), `"${none}" says why`).not.toBe("");
      }
      // Also a sum, as in all other fields.
      const half = (min + max) / 2;
      const middle = Number.isInteger(min) && Number.isInteger(max) ? Math.round(half) : half;
      // Edges can only be 1 or 4, and not what is between them.
      const whole = what === "Edges" ? [min, max].find((one) => `${one}` !== was) : middle;
      if (whole === undefined) throw new Error("nothing else can be typed");
      expect(Number(await editor.typeForExport(what, `${whole}*2/2`)), "a sum").toBeCloseTo(
        whole,
        3,
      );
      await editor.typeForExport(what, was);
      expect(await editor.typeAndEscape(what, `${min}`), "Escape").toBe(was);
    });

  test("how long it takes is said before, for the whole film and for a part", async ({
    editor,
  }) => {
    const all = await editor.howLong();
    expect(all).toMatch(/^About .+ for 240 frames$/);
    await editor.change(1, "length", "24f");
    expect(await editor.howLong()).toMatch(/^About .+ for 24 frames$/);
  });

  for (const list of ["Size", "File", "Codec", "Its sound"])
    test(`each choice of ${list} can be taken, or says why not`, async ({ editor }) => {
      const all = await editor.exportChoices(list);
      expect(all.length).toBeGreaterThan(1);
      for (const [i, { name, off }] of all.entries()) {
        if (off) expect(name, "it says why").toContain(":");
        else {
          await editor.exportHow(list, i);
          expect(await editor.exportChosenOf(list), name).toBe(name);
        }
      }
    });
});

test.describe("Jobs", () => {
  onlyInNew();
  test.describe.configure({ timeout: 300_000 });

  test("an export is paused, goes on, and is stopped", async ({ editor }) => {
    await moving(editor);
    await editor.beginExport("pictures");
    const [name = ""] = await editor.jobs();
    await editor.job(name, "Pause");
    await expect.poll(() => editor.jobState(name), { timeout: 30_000 }).toBe("paused");
    const done = await editor.jobDone(name);
    await new Promise((yes) => setTimeout(yes, 3000));
    expect(await editor.jobDone(name), "it rests").toBe(done);
    await editor.job(name, "Resume");
    await expect.poll(() => editor.jobDone(name), { timeout: 60_000 }).toBeGreaterThan(done);
    await editor.job(name, "Cancel");
    expect(await editor.jobs()).toEqual([]);
  });

  test("the second one of the row changes places with the first", async ({ editor }) => {
    await moving(editor);
    // A sound is made so fast that it would not be there any more.
    await editor.beginExport("pictures");
    await editor.beginExport("video");
    await expect
      .poll(async () => (await editor.jobs()).length, { message: "both wait", timeout: 20_000 })
      .toBe(2);
    const was = await editor.jobs();
    const second = was[1] as string;
    await editor.job(second, "↑");
    await expect.poll(async () => (await editor.jobs())[0], { timeout: 20_000 }).toBe(second);
    for (const name of await editor.jobs()) await editor.job(name, "Cancel");
    expect(await editor.jobs()).toEqual([]);
  });

  test("leaving the page during an export asks first", async ({ editor }) => {
    // #2, repaired
    await moving(editor);
    await editor.beginExport("pictures");
    expect(await editor.asksBeforeLeaving()).toBe(true);
    for (const name of await editor.jobs()) await editor.job(name, "Cancel");
    // For a moment the page may still save, or wait for the engine, and then it is right to ask.
    await expect
      .poll(() => editor.asksBeforeLeaving(), { message: "when nothing runs any more" })
      .toBe(false);
  });
});
