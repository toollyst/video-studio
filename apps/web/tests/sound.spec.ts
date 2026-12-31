import { execFileSync } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { expect, type FileChooser, type Locator, type Page, test } from "@playwright/test";
import { canLook, listen, made, on, pictures } from "./help/film.ts";
import { call, disk } from "./help/kept.ts";

listen();
test.use({ viewport: { width: 1600, height: 1100 } });

/** So many bytes stand before the samples of a file with 24 bits, and of each moment. */
const [HEAD, STEP] = [104, 6];

/** Two channels with another number at every moment, in 24 bits. */
function noise(seconds: number, seed: number, rate = 48_000): Buffer {
  const count = Math.round(seconds * rate);
  const file = Buffer.alloc(44 + count * STEP);
  file.write("RIFF");
  file.writeUInt32LE(36 + count * STEP, 4);
  file.write("WAVEfmt ", 8);
  file.writeUInt32LE(16, 16);
  file.writeUInt16LE(1, 20);
  file.writeUInt16LE(2, 22);
  file.writeUInt32LE(rate, 24);
  file.writeUInt32LE(rate * STEP, 28);
  file.writeUInt16LE(STEP, 32);
  file.writeUInt16LE(24, 34);
  file.write("data", 36);
  file.writeUInt32LE(count * STEP, 40);
  let is = seed;
  for (let at = 0; at < count * 2; at++) {
    is = (is * 48_271) % 2_147_483_647;
    file.writeIntLE((is % 2_000_000) - 1_000_000, 44 + at * 3, 3);
  }
  return file;
}

async function open(page: Page) {
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles("tests/projects/two-shots");
  await expect(page.getByRole("status").first()).toHaveText("Two shots");
  await page.locator("[data-room=sound]").click();
}

const blocks = (page: Page) => page.locator("[data-sound]");
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const choice = (page: Page, name: string) => page.getByRole("combobox", { name, exact: true });
const undo = (page: Page) => page.keyboard.press("ControlOrMeta+z");

/** Draws the pictures of the next files as quickly as possible, where only what is heard matters. */
async function plain(page: Page) {
  await page.getByLabel("Quality of the pictures").selectOption("own");
  for (const [name, is] of [
    ["Edges", "1"],
    ["Corners", "0"],
  ] as const) {
    const field = page.locator('input[data-do="export.how"]').and(page.getByLabel(name));
    await field.fill(is);
    await field.press("Enter");
  }
}

/** Puts a file where frame `n` of the film is. */
async function add(page: Page, name: string, buffer: Buffer, n = 0) {
  await field(page, "Frame").fill(`${n}`);
  await field(page, "Frame").blur();
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Add a sound file" }).click();
  await (await chooser).setFiles({ name, mimeType: "audio/wav", buffer });
}

/** Where something is in its line: where it begins and ends, in seconds of a film of 4. */
async function place(block: Locator) {
  return block.evaluate((block) => {
    const [is, line] = [block, block.parentElement ?? block].map((one) =>
      one.getBoundingClientRect(),
    );
    if (!is || !line) return [];
    return [is.left, is.right].map((x) => Math.round(((x - line.left) / line.width) * 400) / 100);
  });
}

/** Takes hold of something and lets go so many seconds later. */
async function drag(page: Page, what: Locator, seconds: number, before?: () => Promise<unknown>) {
  await what.scrollIntoViewIfNeeded();
  const line = await page.locator(".lane").first().boundingBox();
  const box = await what.boundingBox();
  if (!box || !line) throw new Error("it is not there");
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  // A hand goes 4 pixels before it counts.
  const by = (seconds / 4) * line.width + Math.sign(seconds) * 4;
  await page.mouse.move(x + by, y, { steps: 5 });
  await before?.();
  await page.mouse.up();
}

test("a file goes onto a track, and a hand moves it and takes away from its ends", async ({
  page,
}) => {
  await open(page);
  await add(page, "door.wav", noise(1, 1), 24);
  await expect(blocks(page)).toHaveCount(1);
  await expect(blocks(page)).toContainText("door");
  expect(await place(blocks(page))).toEqual([1, 2]);
  await expect(choice(page, "Goes along with")).toHaveValue("shot");
  // The track came with it, and so it goes with it.
  await undo(page);
  await expect(page.locator("[data-track]")).toHaveCount(0);
  await page.keyboard.press("ControlOrMeta+Shift+z");
  await expect(blocks(page)).toHaveCount(1);

  const [start, end] = ["start", "end"].map((end) => page.locator(`[data-end=${end}]`));
  if (!start || !end) throw new Error();
  await drag(page, blocks(page), 0.5, async () => {
    // It is seen before anybody lets go.
    await expect.poll(() => place(blocks(page))).toEqual([1.5, 2.5]);
  });
  await expect(field(page, "Begins")).toHaveValue("00:00:01:12");
  expect(await place(blocks(page))).toEqual([1.5, 2.5]);
  await drag(page, start, 0.25);
  await expect.poll(() => place(blocks(page))).toEqual([1.75, 2.5]);
  await expect(field(page, "Left out before")).toHaveValue("00:00:00:06");
  await drag(page, end, -0.25);
  await expect.poll(() => place(blocks(page))).toEqual([1.75, 2.25]);
  await expect(field(page, "Length")).toHaveValue("00:00:00:12");
  // There is nothing before the file.
  await drag(page, start, -1);
  await expect.poll(() => place(blocks(page))).toEqual([1.5, 2.25]);
  await drag(page, blocks(page), 1, () => page.keyboard.press("Escape"));
  await expect.poll(() => place(blocks(page))).toEqual([1.5, 2.25]);
  // Every time it was one step.
  for (const was of [
    [1.75, 2.25],
    [1.75, 2.5],
    [1.5, 2.5],
    [1, 2],
  ]) {
    await undo(page);
    await expect.poll(() => place(blocks(page))).toEqual(was);
  }
});

test("a sound goes along with its scene, a marker or a shot, and is heard with that", async ({
  page,
}) => {
  test.setTimeout(90_000);
  await open(page);
  await add(page, "door.wav", noise(1, 1), 24);
  await expect(blocks(page)).toHaveCount(1);
  await field(page, "Length").fill("12");
  await field(page, "Length").press("Enter");
  await expect.poll(() => place(blocks(page))).toEqual([1, 1.5]);
  const panel = page.locator("[data-panel=sounds]");
  const along = panel.getByRole("combobox", { name: "Goes along with", exact: true });
  await along.selectOption("the scene there");
  await expect(along).toHaveValue("scene");
  expect(await place(blocks(page))).toEqual([1, 1.5]);

  // Seen again it is heard again, and moved all of them are.
  const [shot, camera] = ["sh_01kdvdna0pe00800000000000p", "pl_01kdvdna0de00800000000000d"];
  await call(page, "shot.again", { id: "sh_01kdvdna0pe00800000000000z", shot, camera });
  await page.locator('[data-do="all.show"]').click();
  await expect(blocks(page)).toHaveCount(2);
  await expect(panel).toContainText("It is heard 2 times");
  const both = async () =>
    (await Promise.all([0, 1].map((n) => place(blocks(page).nth(n))))).flat();
  // The film is 6.5 seconds long now, and `place` counts as if it had 4.
  const at = (...all: number[]) => all.map((x) => Math.round((x / 6.5) * 400) / 100);
  await expect.poll(both).toEqual(at(1, 1.5, 3.5, 4));
  await drag(page, blocks(page).nth(1), 4 / 6.5);
  await expect.poll(both).toEqual(at(2, 2.5, 4.5, 5));
  for (const _ of [1, 2]) await undo(page);
  await expect(blocks(page)).toHaveCount(1);

  // On the sound itself it is chosen too.
  const film = "fi_01kdvdna01e008000000000001";
  await call(page, "marker.add", {
    id: "mk_01kdvdna0pe00800000000000p",
    film,
    name: "Knock",
    to: "film",
    t: 2 * 705_600_000,
  });
  await page.locator('[data-do="all.show"]').click();
  await blocks(page).getByRole("combobox").selectOption("the marker Knock");
  await expect(along.locator("option:checked")).toHaveText("the marker Knock");
  expect(await place(blocks(page))).toEqual([1, 1.5]);
  const flag = page.locator(".flags").getByRole("button", { name: "Knock" });
  await drag(page, flag, 1);
  await expect.poll(() => place(blocks(page))).toEqual([2, 2.5]);

  // Its shot goes away, and it goes along with nothing or goes away too.
  await blocks(page).getByRole("button").click();
  await along.selectOption("the shot there");
  await expect(panel).toContainText("after its first picture");
  await page.locator("[data-room=shoot]").click();
  await page.locator(`[data-shot="${shot}"]`).first().click();
  await choice(page, "Take out, and its sounds").selectOption("go too");
  await page.locator("[data-room=sound]").click();
  await expect(blocks(page)).toHaveCount(0);
  await expect(page.getByText("Not in the film as it is now")).toHaveCount(0);
  for (const _ of [1, 2]) await undo(page);
  await expect.poll(() => place(blocks(page))).toEqual([2, 2.5]);

  // Without its shot it waits, and gets a place where somebody is.
  await blocks(page).getByRole("button").click();
  await along.selectOption("the shot there");
  await expect(panel).toContainText("after its first picture");
  await call(page, "shot.delete", { shot });
  await page.locator('[data-do="all.show"]').click();
  await expect(blocks(page)).toHaveCount(0);
  const waits = page.getByText("Not in the film as it is now");
  await waits.getByRole("button", { name: "door" }).click();
  await expect(panel).toContainText("is not in the film");
  await field(page, "Frame").fill("6");
  await field(page, "Frame").blur();
  await along.selectOption("the film");
  await expect(blocks(page)).toHaveCount(1);
  await expect(waits).toHaveCount(0);
  await expect(field(page, "Begins")).toHaveValue("00:00:00:06");
});

/** What is in a WAV file of ours at these seconds of the film. */
const between = (file: Buffer, from: number, to: number) =>
  file.subarray(HEAD + from * 48_000 * STEP, HEAD + to * 48_000 * STEP);

/** All sounds of the film as one file. */
async function make(page: Page): Promise<Buffer> {
  const download = page.waitForEvent("download");
  await page.getByRole("button", { name: "Make a WAV file" }).click();
  const file = await download;
  expect(file.suggestedFilename()).toBe("Two shots.wav");
  return readFileSync(await file.path());
}

test("sounds that come right after each other go onto one track", async ({ page }) => {
  await open(page);
  // All of them are read at the same time.
  const choosers: FileChooser[] = [];
  for (let n = 0; n < 3; n++) {
    const chooser = page.waitForEvent("filechooser");
    await page.getByRole("button", { name: "Add a sound file" }).click();
    choosers.push(await chooser);
  }
  const file = (n: number) => ({ mimeType: "audio/wav", buffer: noise(1, n), name: `${n}.wav` });
  await Promise.all(choosers.map((chooser, n) => chooser.setFiles(file(n))));
  await expect(blocks(page)).toHaveCount(3);
  await expect(page.locator("[data-track]")).toHaveCount(1);
});

test("what is heard is in one file, and stays so with the project", async ({ page }, info) => {
  await open(page);
  const [door, steps] = [noise(1, 1), noise(0.5, 2)];
  await add(page, "door.wav", door, 24);
  await add(page, "steps.wav", steps, 72);
  await expect(blocks(page)).toHaveCount(2);
  const whole = await make(page);
  expect(whole.length).toBe(HEAD + 4 * 48_000 * STEP);
  expect(between(whole, 1, 2).equals(door.subarray(44))).toBe(true);
  expect(between(whole, 3, 3.5).equals(steps.subarray(44))).toBe(true);
  for (const [from, to] of [
    [0, 1],
    [2, 3],
    [3.5, 4],
  ] as const) {
    expect(between(whole, from, to).every((byte) => byte === 0)).toBe(true);
  }

  // A track that is off is in no file, and one that is listened to alone changes nothing there.
  await page.getByRole("button", { name: "+ Music" }).click();
  await expect(page.locator("[data-track]")).toHaveCount(2);
  await field(page, "Music: Only this").click();
  await expect(page.locator("[data-sound][data-quiet]")).toHaveCount(2);
  expect((await make(page)).equals(whole)).toBe(true);
  await choice(page, "Track").selectOption("Music");
  await field(page, "Effects: On").click();
  await expect(page.locator("[data-sound][data-quiet]")).toHaveCount(1);
  const music = await make(page);
  expect(between(music, 0, 3).every((byte) => byte === 0)).toBe(true);
  expect(between(music, 3, 4).equals(between(whole, 3, 4))).toBe(true);

  // After the page was closed, and in another folder too.
  await expect(page.locator("[data-saved]").first()).toHaveText("Saved");
  const kept = Object.values(await disk(page)).map((bytes) => bytes.length);
  expect(kept).toEqual(expect.arrayContaining([steps.length, door.length]));
  await page.reload();
  await page.locator("[data-room=sound]").click();
  await expect(blocks(page)).toHaveCount(2);
  expect((await make(page)).equals(music)).toBe(true);
  writeFileSync(info.outputPath("page.wav"), music);
  const zip = page.waitForEvent("download");
  await page.locator('[data-do="project.download"]').first().click();
  const folder = info.outputPath("Two shots");
  mkdirSync(folder, { recursive: true });
  await (await zip).saveAs(`${folder}.zip`);
  execFileSync("unzip", ["-q", `${folder}.zip`, "-d", folder]);
  await page.locator('[data-do="project.new"]').first().click();
  await expect(page.getByRole("status").first()).toContainText("Untitled");
  await page.getByLabel("Open a project folder").setInputFiles(folder);
  await expect(blocks(page)).toHaveCount(2);
  expect((await make(page)).equals(music)).toBe(true);

  // Without its file it is silent and says so, and the rest is there.
  const files = readdirSync(folder, { recursive: true }).map((name) => `${folder}/${name}`);
  const gone = files.filter((name) => statSync(name).size === steps.length);
  expect(gone).toHaveLength(1);
  for (const name of gone) rmSync(name);
  await page.getByLabel("Open a project folder").setInputFiles(folder);
  await expect(page.getByRole("status").first()).toHaveText("Two shots");
  await field(page, "Effects: On").click();
  const rest = await make(page);
  expect(between(rest, 1, 2).equals(door.subarray(44))).toBe(true);
  expect(between(rest, 3, 4).every((byte) => byte === 0)).toBe(true);
  await page.getByRole("button", { name: "Jobs" }).click();
  await expect(page.locator("[data-job] output").first()).toContainText("is missing");
});

/** What another program hears in a file: both sides, one after the other. */
function heard(file: string): Float32Array {
  const args = ["-v", "error", "-i", file, "-vn", "-f", "f32le", "-"];
  const all = execFileSync("ffmpeg", args, { maxBuffer: Number.POSITIVE_INFINITY });
  return new Float32Array(all.buffer.slice(all.byteOffset, all.byteOffset + all.length));
}

test("a film with pictures has its sounds in it, at the same moment", async ({ page }, info) => {
  // Two films of 96 pictures take long without a graphics card.
  test.setTimeout(120_000);
  await open(page);
  await add(page, "door.wav", noise(1, 1), 24);
  await add(page, "steps.wav", noise(0.5, 2, 44_100), 72);
  await expect(blocks(page)).toHaveCount(2);
  writeFileSync(info.outputPath("page.wav"), await make(page));
  await page.locator('[data-do="export.open"]').click();
  await page.locator('[data-do="export.size"]').selectOption("720");
  await plain(page);
  await page.getByRole("button", { name: "Jobs" }).click();
  await on(page).make.click();
  const film = await made(info, "Two shots.mp4", "film.mp4");
  const says = "96 frames, 4.000 s, H.264 and AAC, 2 sounds";
  await expect(on(page).says).toHaveText(says);
  test.skip(!canLook, "there is no ffmpeg");
  const what = "stream=codec_name,sample_rate,channels,duration";
  const args = ["-v", "error", "-select_streams", "a", "-show_entries", what, "-of", "json", film];
  expect(JSON.parse(`${execFileSync("ffprobe", args)}`).streams).toEqual([
    { codec_name: "aac", sample_rate: "48000", channels: 2, duration: "4.000000" },
  ]);
  expect(pictures(film)).toHaveLength(96);
  const [is, was] = [heard(film), heard(info.outputPath("page.wav"))];
  // How far off it is when it is taken to be so many samples late.
  const wrong = (late: number) => {
    let sum = 0;
    for (let at = 4; at < was.length - 4; at++) {
      sum += ((is[at + late * 2] ?? 0) - (was[at] ?? 0)) ** 2;
    }
    return sum;
  };
  const all = was.reduce((sum, x) => sum + x * x, 0);
  expect(was.length).toBe(4 * 96_000);
  expect(wrong(0)).toBeLessThan(all / 8);
  for (const late of [-1, 1]) expect(wrong(late)).toBeGreaterThan(all / 2);

  // Without its files the film is made all the same, and says what is not in it.
  await field(page, "Effects: On").click();
  await expect(page.locator("[data-sound][data-quiet]")).toHaveCount(2);
  await on(page).make.click();
  await made(info, "Two shots.mp4", "silent.mp4");
  await expect(on(page).says).toHaveText("96 frames, 4.000 s, H.264");
});

test("nothing is lost in a FLAC file, alone or with the pictures", async ({ page }, info) => {
  test.setTimeout(120_000);
  await open(page);
  await add(page, "door.wav", noise(1, 1), 24);
  await add(page, "steps.wav", noise(0.5, 2, 44_100), 30);
  await expect(blocks(page)).toHaveCount(2);
  await page.locator('[data-do="export.open"]').click();
  await call(page, "export.part", { what: "range", from: 20 * 29_400_000, to: 43 * 29_400_000 });
  const name = "Two shots frames 20-43";
  const files = [];
  for (const [button, end] of [
    ["Make a WAV file", "wav"],
    ["Make a FLAC file", "flac"],
  ] as const) {
    const file = made(info, `${name}.${end}`, `film.${end}`);
    await page.locator(".export").getByRole("button", { name: button }).click();
    files.push(await file);
  }
  await plain(page);
  await page.getByRole("combobox", { name: "Its sound", exact: true }).selectOption("FLAC");
  await page.getByRole("button", { name: "Jobs" }).click();
  const mp4 = made(info, `${name}.mp4`, "film.mp4");
  await on(page).make.click();
  files.push(await mp4);
  await expect(on(page).says).toHaveText("24 frames, 1.000 s, H.264 and FLAC, 2 sounds");
  test.skip(!canLook, "there is no ffmpeg");
  const all = files.map((file) => {
    const args = ["-v", "error", "-xerror", "-i", file, "-vn", "-f", "s24le", "-"];
    return execFileSync("ffmpeg", args, { maxBuffer: Number.POSITIVE_INFINITY });
  });
  expect(all.map((one) => one.length)).toEqual([288_000, 288_000, 288_000]);
  expect(all[1]?.equals(all[0] as Buffer)).toBe(true);
  expect(all[2]?.equals(all[0] as Buffer)).toBe(true);
});

test("a video is as large as was asked, and has the codec that was chosen", async ({
  page,
}, info) => {
  test.setTimeout(120_000);
  await open(page);
  await add(page, "door.wav", noise(4, 1));
  await expect(blocks(page)).toHaveCount(1);
  await page.locator('[data-do="export.open"]').click();
  await call(page, "export.part", { what: "range", from: 20 * 29_400_000, to: 43 * 29_400_000 });
  const [file, codec] = ["File", "Codec"].map((name) =>
    page.getByRole("combobox", { name, exact: true }),
  );
  if (!file || !codec) throw new Error("there are two lists");
  await plain(page);
  await expect(codec.locator("option")).toHaveText(["The first that works", "H.264", "VP9", "AV1"]);
  await page.getByRole("button", { name: "Jobs" }).click();
  /** How many bytes the pictures and the sounds of the next video have, and what they are. */
  const next = async (name: string) => {
    await on(page).make.click();
    const film = await made(info, "Two shots frames 20-43.mp4", `${name}.mp4`);
    if (!canLook) return { codecs: "", bytes: [0, 0] };
    const what = ["-show_entries", "packet=codec_type,size:stream=codec_name", "-of", "json", film];
    const said = JSON.parse(`${execFileSync("ffprobe", ["-v", "error", ...what])}`);
    type Packet = { codec_type: string; size: string };
    const bytes = ["video", "audio"].map((kind) =>
      (said.packets as Packet[])
        .filter(({ codec_type }) => codec_type === kind)
        .reduce((sum, { size }) => sum + Number(size), 0),
    );
    const codecs = said.streams.map(({ codec_name }: { codec_name: string }) => codec_name);
    return { codecs: codecs.slice(0, 2).join(), bytes };
  };
  const all = [];
  for (const quality of ["small", "normal", "large"]) {
    await file.selectOption(quality);
    all.push(await next(quality));
  }
  await codec.selectOption("VP9");
  const vp9 = await next("vp9");
  await expect(on(page).says).toHaveText("24 frames, 1.000 s, VP9 and AAC, 1 sound");
  test.skip(!canLook, "there is no ffmpeg");
  expect(vp9.codecs).toBe("vp9,aac");
  // Pictures as plain as these need fewer bits than any of the three would give them.
  const [small = 0, normal = 0, large = 0] = all.map(({ bytes }) => bytes[1]);
  expect(normal).toBeGreaterThan(small * 1.2);
  expect(large).toBeGreaterThan(normal * 1.2);
});

test("a sound stays with its picture when its shot is cut and the beginning goes", async ({
  page,
}) => {
  await open(page);
  const door = noise(0.5, 1);
  await add(page, "door.wav", door, 48);
  await expect(blocks(page)).toHaveCount(1);
  expect(between(await make(page), 2, 2.5).equals(door.subarray(44))).toBe(true);
  await field(page, "Frame").fill("24");
  await field(page, "Frame").blur();
  const shots = page.locator("[data-shot]");
  await expect(shots).toHaveCount(2);
  await page.keyboard.press("ControlOrMeta+b");
  await expect(shots).toHaveCount(3);
  // Nothing is heard elsewhere because of that.
  expect(between(await make(page), 2, 2.5).equals(door.subarray(44))).toBe(true);
  await shots.first().click();
  await page.keyboard.press("Delete");
  await expect(shots).toHaveCount(2);
  const file = await make(page);
  expect(between(file, 1, 1.5).equals(door.subarray(44))).toBe(true);
  expect(between(file, 1.5, 3).every((byte) => byte === 0)).toBe(true);
});

test("the film can be listened to on the page", async ({ page }) => {
  await open(page);
  await add(page, "door.wav", noise(1, 1));
  await expect(blocks(page)).toHaveCount(1);
  await page.getByRole("button", { name: "Listen" }).click();
  const player = page.locator("audio");
  await expect(player).toHaveCount(1);
  const ends = () => player.evaluate((player: HTMLAudioElement) => player.duration);
  await expect.poll(ends).toBe(4);
  const now = () => player.evaluate((player: HTMLAudioElement) => player.currentTime);
  await expect.poll(now).toBeGreaterThan(0.1);
  await expect(page.locator("[data-panel=sounds] output")).toHaveText("1 sound");
});

test("an MP3, a FLAC, an M4A, an OGG, an OPUS and what comes from a disc are heard as well", async ({
  page,
}, info) => {
  await open(page);
  const files = ["steady.mp3", "two.flac", "phone.m4a", "slow.ogg", "song.opus", "fine.flac"];
  for (const [i, name] of files.entries()) {
    await add(page, name, readFileSync(`tests/sounds/${name}`), 18 * i);
    await expect(blocks(page)).toHaveCount(i + 1);
  }
  // Each of them is silent for 3000 samples, and a third of a second long.
  await expect(blocks(page).getByRole("button")).toHaveText([
    "steady",
    "two",
    "phone",
    "slow",
    "song",
    "fine",
  ]);
  expect(await place(blocks(page).nth(1))).toEqual([0.75, 1.08]);
  const panel = page.locator("[data-panel=sounds]");
  await expect(panel).toContainText("Its first 31 ms are silent");
  await panel.getByRole("button", { name: "Cut them off" }).click();
  await expect(panel).not.toContainText("silent");
  expect(await place(blocks(page).nth(5))).toEqual([3.75, 4.05]);
  await undo(page);
  await expect(panel).toContainText("Its first 31 ms are silent");

  // On the desktop the same comes out of it, to the last bit.
  const made = await make(page);
  writeFileSync(info.outputPath("page.wav"), made);
  await expect(page.locator("[data-saved]").first()).toHaveText("Saved");
  const zip = page.waitForEvent("download");
  await page.locator('[data-do="project.download"]').first().click();
  await (await zip).saveAs(info.outputPath("project.zip"));
  const loud = (from: number) => {
    const all = between(made, from, from + 0.4);
    let at = 0;
    while (at < all.length && Math.abs(all.readInt16LE(at + 1)) < 1500) at += STEP;
    return at / STEP;
  };
  // What is packed small is a little unsure right before something loud.
  for (const [from, first, most] of [
    [0, 3265, 40],
    [0.75, 3265, 5],
    [1.5, 3265, 40],
    [2.25, 6531, 40],
    [3, 3000, 40],
    [3.75, 1500, 5],
  ] as const) {
    expect(Math.abs(loud(from) - first), `${from}`).toBeLessThanOrEqual(most);
  }
});

test("what cannot be heard says why", async ({ page }) => {
  await open(page);
  await add(page, "text.wav", Buffer.from("no sound at all"));
  await expect(page.getByRole("alert")).toContainText("text.wav");
  await expect(page.locator("[data-track]")).toHaveCount(0);

  await add(page, "door.wav", noise(1, 1), 24);
  await expect(blocks(page)).toHaveCount(1);
  // One that belongs to a shot is silent when that is not in the film any more.
  await call(page, "shot.setEnabled", { shot: "sh_01kdvdna0pe00800000000000p", enabled: false });
  await expect(blocks(page)).toHaveCount(0);
  await page.getByRole("button", { name: "door", exact: true }).click();
  await expect(page.locator("[data-panel=sounds]").getByRole("alert")).toContainText(
    "is not in the film",
  );
});

test("a locked track keeps its sounds as they are", async ({ page }) => {
  await open(page);
  await add(page, "door.wav", noise(1, 1), 24);
  await field(page, "Effects: Locked").click();
  await expect(page.locator("[data-end]")).toHaveCount(0);
  await drag(page, blocks(page), 1);
  expect(await place(blocks(page))).toEqual([1, 2]);
  await field(page, "Gain").fill("-6");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("alert")).toContainText("locked");
  await field(page, "Effects: Locked").click();
  await field(page, "Gain").fill("-6");
  await page.keyboard.press("Enter");
  await expect(page.locator("[data-unsent]")).toHaveCount(0);
  await expect(field(page, "Gain")).toHaveValue("-6");

  // The finder is about the chosen one, and so is the key that deletes. A shot stays.
  await page.keyboard.press("ControlOrMeta+k");
  const finder = page.getByRole("dialog", { name: "Find something to do" });
  for (const text of ["Change a sound", "gain", "-3"]) {
    await finder.locator("input").first().fill(text);
    await page.keyboard.press("Enter");
  }
  await expect(field(page, "Gain")).toHaveValue("-3");
  await page.locator("[data-shot]").first().click();
  await expect(field(page, "Gain")).toHaveCount(0);
  await blocks(page).getByRole("button").click();
  await page.keyboard.press("Delete");
  await expect(blocks(page)).toHaveCount(0);
  await expect(page.locator("[data-shot]")).toHaveCount(2);
});
