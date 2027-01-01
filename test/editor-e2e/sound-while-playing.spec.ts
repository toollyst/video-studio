// A film that plays is heard: its sounds are where its pictures are, whatever somebody does
// meanwhile. What is heard is written down right before it goes to the sound device.
import { readFileSync } from "node:fs";
import { test as base, expect, onlyInNew } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";
import { hear } from "./bc-files.ts";
import { Ears, ladder, type Recording, record } from "./sound-while-playing-ears.ts";

const test = base.extend<{ ears: Ears }>({
  page: async ({ page }, use) => {
    await record(page);
    await use(page);
  },
  ears: ({ page }, use) => use(new Ears(page)),
});
/** What is heard of a tone of 0.2. */
const LOUD = 0.2 / Math.SQRT2;
/** Two samples of the highest tone are not further apart than that. Between two sounds it can be a little more. */
const CLICK = 0.09;

/** Ten seconds of film with ten seconds of sound, which goes along with the film. */
async function ready(editor: FilmEditor) {
  await editor.addSound(ladder(), 0);
  await editor.chooseSound("ladder");
  await editor.pick("Goes along with", "the film");
  await editor.goToFrame(0);
}
async function halt(editor: FilmEditor) {
  if (await editor.isPlaying()) await editor.stop();
}
/** Each place is a little later than the one before, as often as the film plays so fast. */
function goesOn({ places }: Recording, speed = 1, what = "it goes on") {
  const steps = places.slice(1).map((is, i) => is - (places[i] ?? 0));
  const wrong = steps.filter((step) => step * Math.sign(speed) < -0.1 || Math.abs(step) > 0.6);
  expect(wrong, `${what}: ${places.map((is) => is.toFixed(1)).join(" ")}`).toEqual([]);
  const long = (places.length / 20) * speed;
  expect(Math.abs((places.at(-1) ?? 0) - (places[0] ?? 0) - long), what).toBeLessThan(0.7);
}

test.describe("A film that plays is heard", () => {
  onlyInNew();
  test.describe.configure({ timeout: 200_000 });

  test("from its first sample to its last one, without a hole, and then it is silent", async ({
    editor,
    ears,
    page,
  }) => {
    await ready(editor);
    await ears.listen();
    await editor.play();
    await expect.poll(() => editor.isPlaying(), { timeout: 60_000 }).toBe(false);
    await page.waitForTimeout(1000);
    const is = await ears.heard();
    expect(is.places[0], "its beginning").toBeLessThan(0.3);
    expect(is.places.at(-1), "its end").toBeGreaterThan(9.5);
    goesOn(is);
    expect(is.holes).toEqual([]);
    expect(is.clicks).toBeLessThan(CLICK);
    expect(is.moments.at(-1)?.loud, "behind its end").toBeLessThan(0.001);
  });

  test("it is where its picture is, and after Stop it goes on from there", async ({
    editor,
    ears,
    page,
  }) => {
    await ready(editor);
    await ears.listen();
    await editor.play();
    await page.waitForTimeout(4000);
    await halt(editor);
    await page.waitForTimeout(500);
    const first = await ears.heard();
    const at = (await editor.frame()) / 24;
    expect(Math.abs((first.places.at(-1) ?? 0) - at), "the sound and the picture").toBeLessThan(
      0.5,
    );
    expect(first.moments.at(-1)?.loud, "stopped").toBeLessThan(0.001);
    await ears.listen();
    await editor.play();
    await page.waitForTimeout(1500);
    await halt(editor);
    expect(Math.abs(((await ears.heard()).places[0] ?? 0) - at), "from there").toBeLessThan(0.5);
  });

  test('"Sound" makes it silent, and the film goes on meanwhile', async ({
    editor,
    ears,
    page,
  }) => {
    await ready(editor);
    await ears.listen();
    await editor.play();
    await page.waitForTimeout(2000);
    await ears.switch();
    expect(await ears.isOn()).toBe(false);
    await page.waitForTimeout(2000);
    await ears.switch();
    await page.waitForTimeout(2000);
    expect(await editor.isPlaying()).toBe(true);
    await halt(editor);
    const is = await ears.heard();
    goesOn({ ...is, places: is.places.slice(0, 20) }, 1, "before it");
    const silent = is.holes.filter((ms) => ms > 1000);
    expect(silent, "once it was silent").toHaveLength(1);
    const after = is.moments.at(-15)?.place ?? 0;
    expect(after, "it is where the film is, and not where it was silent").toBeGreaterThan(4);
  });

  test('"Sound" switched off is still off after a reload', async ({ editor, ears }) => {
    await ears.switch();
    await editor.reload();
    // #266, repaired
    expect(await ears.isOn()).toBe(false);
  });
});

test.describe("What somebody does while a film plays is heard at once", () => {
  onlyInNew();
  test.describe.configure({ timeout: 200_000 });

  test("a track off and on, and another one alone", async ({ editor, ears, page }) => {
    await editor.addTrack("Effects");
    await editor.addTrack("Music");
    await ready(editor);
    const [name = ""] = await editor.tracks();
    const other = (await editor.tracks()).find((one) => one !== name) ?? "";
    await editor.again(true);
    await editor.play();
    const isLoud = async () => {
      await ears.listen();
      await page.waitForTimeout(600);
      return ((await ears.heard()).moments.at(-1)?.loud ?? 0) > 0.05;
    };
    await expect.poll(isLoud, "the control").toBe(true);
    for (const [track, what, to, loud] of [
      [name, "on", false, false],
      [name, "on", true, true],
      [other, "alone", true, false],
      [other, "alone", false, true],
      [name, "alone", true, true],
    ] as const) {
      await editor.changeTrack(track, what, to);
      await expect.poll(isLoud, `${track}: ${what} ${to}`).toBe(loud);
      expect(await editor.isPlaying()).toBe(true);
    }
    await halt(editor);
  });

  test("12 dB less, and Undo", async ({ editor, ears, page }) => {
    await ready(editor);
    await editor.again(true);
    await editor.play();
    const loud = async () => {
      await ears.listen();
      await page.waitForTimeout(600);
      return (await ears.heard()).moments.at(-1)?.loud ?? 0;
    };
    await expect.poll(loud, "the control").toBeGreaterThan(LOUD * 0.9);
    await editor.changeSound("ladder", "gain", "-12");
    await expect.poll(loud, "-12 dB").toBeLessThan(LOUD * 0.3);
    expect(await loud()).toBeGreaterThan(LOUD * 0.2);
    await editor.undo();
    await expect.poll(loud, "Undo").toBeGreaterThan(LOUD * 0.9);
    expect(await editor.isPlaying()).toBe(true);
    await halt(editor);
  });

  test("a sound that is added is heard, and after Undo it is not", async ({
    editor,
    ears,
    page,
  }) => {
    await editor.enter("sound");
    await editor.again(true);
    await editor.play();
    const loud = async () => {
      await ears.listen();
      await page.waitForTimeout(600);
      return (await ears.heard()).moments.at(-1)?.loud ?? 0;
    };
    expect(await loud(), "the control").toBe(0);
    await editor.addSound(ladder(), 0);
    if (!(await editor.isPlaying())) await editor.play();
    await expect.poll(loud, "the new sound").toBeGreaterThan(LOUD * 0.9);
    await editor.undo();
    await expect.poll(loud, "Undo").toBe(0);
    expect(await editor.isPlaying(), "the film goes on").toBe(true);
    await halt(editor);
  });

  test("elsewhere in the film it is heard from there on", async ({ editor, ears, page }) => {
    await ready(editor);
    await editor.play();
    await page.waitForTimeout(1500);
    await editor.goToTime("00:00:07:00");
    await page.waitForTimeout(800);
    await ears.listen();
    await page.waitForTimeout(800);
    await halt(editor);
    const { places } = await ears.heard();
    expect(places[0], "it jumped").toBeGreaterThan(7);
  });

  test("backwards, and twice as fast", async ({ editor, ears, page }) => {
    await ready(editor);
    await editor.goToFrame(216);
    await ears.listen();
    await editor.playBackwards();
    await page.waitForTimeout(3000);
    await halt(editor);
    const back = await ears.heard();
    expect(back.places.length, "it is heard backwards").toBeGreaterThan(20);
    goesOn(back, -1, "backwards");

    await editor.goToFrame(0);
    await editor.play();
    await editor.playFaster();
    await page.waitForTimeout(500);
    await ears.listen();
    await page.waitForTimeout(1500);
    await halt(editor);
    const fast = await ears.heard(2);
    expect(fast.places.length, "it is heard twice as fast").toBeGreaterThan(10);
    goesOn(fast, 2, "twice as fast");
  });

  test("a part again and again, without a gap and without a click", async ({
    editor,
    ears,
    page,
  }) => {
    await ready(editor);
    // The wave is at its top at the one end, and at 0 at the other.
    await editor.goToFrame(25);
    await editor.partFromHere();
    await editor.goToFrame(59);
    await editor.partToHere();
    await editor.again(true);
    await editor.goToFrame(25);
    await ears.listen();
    await editor.play();
    await page.waitForTimeout(6000);
    await halt(editor);
    const is = await ears.heard();
    // Where both are in one twentieth of a second it is somewhere between them.
    const begins = is.places.filter((place, i) => place < (is.places[i - 1] ?? 0) - 0.3);
    expect(begins.length, "the control: it began anew").toBeGreaterThan(1);
    expect(Math.max(...is.places), "no more than the part").toBeLessThan(2.7);
    expect(Math.min(...is.places)).toBeGreaterThan(0.9);
    expect(is.holes, "no gap").toEqual([]);
    // #265, repaired
    expect(is.clicks, "no click").toBeLessThan(CLICK);
  });

  test("a new project makes it silent", async ({ editor, ears, page }) => {
    await ready(editor);
    await editor.play();
    await page.waitForTimeout(1500);
    await editor.newProject();
    await page.waitForTimeout(500);
    await ears.listen();
    await page.waitForTimeout(1000);
    expect(await editor.isPlaying()).toBe(false);
    expect((await ears.heard()).places).toEqual([]);
  });

  test("an export waits until the film stands, and neither of them has a hole", async ({
    editor,
    ears,
    page,
  }) => {
    await ready(editor);
    await editor.again(true);
    await ears.listen();
    await editor.play();
    await editor.beginExport("sound");
    await page.waitForTimeout(3000);
    expect(await editor.isPlaying()).toBe(true);
    await editor.openJobList();
    expect(await editor.isSaid("waiting: the film is playing"), "it says why it waits").toBe(true);
    const is = await ears.heard();
    expect(is.places.length, "the film was heard").toBeGreaterThan(10);
    expect(is.holes, "no hole").toEqual([]);
    const coming = page.waitForEvent("download", { timeout: 60_000 });
    await halt(editor);
    const file = hear(readFileSync(await (await coming).path()));
    expect(await editor.isSaid("waiting: the film is playing")).toBe(false);
    expect(file.seconds).toBeCloseTo(10, 1);
    for (const at of [0.1, 4, 9.4])
      expect(Math.abs(file.loud(at, at + 0.5) - LOUD), `the file at ${at} s`).toBeLessThan(0.01);
  });

  test('"Listen" and the film are not heard at the same time', async ({ editor, ears, page }) => {
    await ready(editor);
    await ears.pressListen();
    expect(await ears.listens(), "the control").toBe(true);
    await editor.play();
    await page.waitForTimeout(500);
    expect(await editor.isPlaying()).toBe(true);
    // #264, repaired
    expect(await ears.listens(), "it stops when the film begins").toBe(false);
  });

  test('"Match my speakers" opened and closed: the film goes on, and what was set is kept', async ({
    editor,
    ears,
    page,
  }) => {
    await ready(editor);
    await ears.listen();
    await editor.play();
    await page.waitForTimeout(1000);
    await ears.foldSpeakers();
    await page.waitForTimeout(1500);
    await ears.later("+ 10");
    await ears.later("+ 10");
    expect(await ears.howLate()).toBe("20 ms later");
    await ears.foldSpeakers();
    await page.waitForTimeout(2000);
    expect(await editor.isPlaying()).toBe(true);
    await halt(editor);
    goesOn(await ears.heard());
    await editor.reload();
    await editor.enter("sound");
    await ears.foldSpeakers();
    expect(await ears.howLate(), "after a reload").toBe("20 ms later");
  });
});
