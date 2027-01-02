import { expect, type Page, test } from "@playwright/test";
import { call } from "./help/kept.ts";

test.use({ viewport: { width: 1600, height: 1100 } });

const RATE = 48_000;
/** The film of the project is so long, and so many samples belong to a frame. */
const [FILM, FRAME] = [4 * RATE, 2000];
/** So many samples a beginning takes to become as loud as it is. */
const SOFT = 240;

/** A WAV file with one channel of 16 bits in which no two places are alike. */
function noise(seconds: number): { file: Buffer; samples: Float32Array } {
  const count = seconds * RATE;
  const file = Buffer.alloc(44 + count * 2);
  file.write("RIFF");
  file.writeUInt32LE(36 + count * 2, 4);
  file.write("WAVEfmt ", 8);
  file.writeUInt32LE(16, 16);
  file.writeUInt16LE(1, 20);
  file.writeUInt16LE(1, 22);
  file.writeUInt32LE(RATE, 24);
  file.writeUInt32LE(RATE * 2, 28);
  file.writeUInt16LE(2, 32);
  file.writeUInt16LE(16, 34);
  file.write("data", 36);
  file.writeUInt32LE(count * 2, 40);
  const samples = new Float32Array(count);
  let is = 7;
  for (let at = 0; at < count; at++) {
    is = (is * 48_271) % 2_147_483_647;
    // Never silent, so that a hole is seen.
    const one = (is % 6000) + 1000;
    file.writeInt16LE(one, 44 + at * 2);
    samples[at] = one / 32_768;
  }
  return { file, samples };
}

/** Writes down everything that goes to the sound device, and lets a test reach that. */
async function record(page: Page) {
  await page.addInitScript(() => {
    const code = `registerProcessor("recorder", class extends AudioWorkletProcessor {
      process([from]) {
        if (from[0]) this.port.postMessage({ at: currentFrame, left: from[0].slice() });
        return true;
      }
    });`;
    const url = URL.createObjectURL(new Blob([code], { type: "text/javascript" }));
    const { addModule } = AudioWorklet.prototype;
    AudioWorklet.prototype.addModule = async function (...args) {
      await addModule.call(this, url);
      return addModule.apply(this, args);
    };
    const connect = AudioNode.prototype.connect as (...args: unknown[]) => AudioNode;
    AudioNode.prototype.connect = function (this: AudioNode, ...args: unknown[]) {
      const { context } = this;
      if (this instanceof AudioWorkletNode) {
        const recorder = new AudioWorkletNode(context, "recorder");
        const heard: [number, Float32Array][] = [];
        recorder.port.onmessage = ({ data }) => heard.push([data.at, data.left]);
        connect.call(this, recorder);
        connect.call(recorder, context.destination);
        Object.assign(window, { context, heard });
      }
      return connect.apply(this, args);
    } as typeof AudioNode.prototype.connect;
  });
}

/** What went to the device so far, from the first sample on that is not silent. */
async function heard(page: Page): Promise<{ at: number; samples: Float32Array }> {
  const { at, text } = await page.evaluate(() => {
    const all = Reflect.get(window, "heard") as [number, Float32Array][];
    const from = all.findIndex(([, left]) => left.some((x) => x !== 0));
    const these = from < 0 ? [] : all.slice(from);
    const [first = 0] = these[0] ?? [];
    const last = (these.at(-1)?.[0] ?? 0) + 128;
    const samples = new Float32Array(these.length ? last - first : 0);
    for (const [at, left] of these) samples.set(left, at - first);
    const bytes = new Uint8Array(samples.buffer);
    let text = "";
    for (let n = 0; n < bytes.length; n += 8192) {
      text += String.fromCharCode(...bytes.subarray(n, n + 8192));
    }
    return { at: first, text: btoa(text) };
  });
  const bytes = Buffer.from(text, "base64");
  const samples = new Float32Array(
    bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.length),
  );
  const begins = Math.max(
    0,
    samples.findIndex((x) => x !== 0),
  );
  return { at: at + begins, samples: samples.subarray(begins) };
}

async function open(page: Page, file: Buffer) {
  await record(page);
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles("tests/projects/two-shots");
  await expect(page.getByRole("status").first()).toHaveText("Two shots");
  await page.locator("[data-room=sound]").click();
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Add a sound file" }).click();
  await (await chooser).setFiles({ name: "noise.wav", mimeType: "audio/wav", buffer: file });
  await expect(page.locator("[data-sound]")).toHaveCount(1);
}

async function play(page: Page, name: "Play" | "Stop") {
  await page.getByRole("button", { name, exact: true }).click();
  await page.waitForFunction(() => "context" in window);
}

/** The frame that is on screen, as often as the screen shows something, and what is heard then. */
async function look(page: Page, milliseconds: number): Promise<[frame: number, heard: number][]> {
  return page.evaluate(async (milliseconds) => {
    const context = Reflect.get(window, "context") as AudioContext;
    const field = document.querySelector<HTMLInputElement>("[role=spinbutton][aria-label=Frame]");
    const all: [number, number][] = [];
    for (const end = performance.now() + milliseconds; performance.now() < end; ) {
      await new Promise(requestAnimationFrame);
      const { contextTime = 0, performanceTime = 0 } = context.getOutputTimestamp();
      const passed = (performance.now() - performanceTime) / 1000;
      all.push([Number(field?.value), (contextTime + passed) * context.sampleRate]);
    }
    return all;
  }, milliseconds);
}

/** Where it is something else than it should be, and what it is there. */
function unlike(is: Float32Array, should: Float32Array): string[] {
  const all: string[] = [];
  const isRight = (n: number, by = 0) => is[n] === (should[n + by] ?? 0);
  const many = [...Array(40).keys()];
  for (let n = SOFT; n < is.length; n++) {
    if (isRight(n)) continue;
    const from = n;
    // One sample can be right by chance.
    while (n < is.length && !many.every((more) => isRight(n + more))) n++;
    const these = is.subarray(from, n);
    const late = [...Array(19_200).keys()]
      .map((by) => by - 9600)
      .find((by) => many.every((more) => isRight(from + SOFT + more, by)));
    const what = these.every((x) => x === 0) ? "silent" : `${-(late ?? Number.NaN)} samples late`;
    all.push(`${from} to ${n}: ${what}`);
  }
  return all;
}

test("a film that plays is heard as its file is, and its pictures go along", async ({ page }) => {
  const { file, samples } = noise(3);
  await open(page, file);
  await play(page, "Play");
  const seen = await look(page, 3000);
  await expect(page.getByRole("button", { name: "Play", exact: true })).toBeVisible();
  const is = await heard(page);
  // All of it from its first sample on, each at its place, and then nothing more.
  expect(unlike(is.samples, samples)).toEqual([]);
  expect(is.samples.length).toBeGreaterThan(samples.length);
  // A machine that draws without a card is late with some, but never with all of them.
  const off = seen
    .filter(([, at]) => at > is.at + FRAME * 10)
    .map(([frame, at]) => Math.abs(frame + 0.5 - (at - is.at) / FRAME))
    .sort((a, b) => a - b);
  test.info().annotations.push({ type: "frames off", description: `${off[off.length >> 1]}` });
  expect(off[off.length >> 2]).toBeLessThan(1.5);
  expect(off[off.length >> 1]).toBeLessThan(3);
});

test("it goes on again and again without a hole, also while the engine is busy", async ({
  page,
}) => {
  const { file, samples } = noise(3);
  await open(page, file);
  await page.getByRole("button", { name: "Again and again" }).click();
  await play(page, "Play");
  await expect.poll(async () => (await heard(page)).samples.length).toBeGreaterThan(RATE / 2);
  const engine = page.workers().find((worker) => worker.url().includes("/worker-"));
  for (let n = 0; n < 6; n++) {
    await engine?.evaluate(() => {
      for (const end = performance.now() + 1000; performance.now() < end; );
    });
    await page.waitForTimeout(200);
  }
  const is = await heard(page);
  expect(is.samples.length).toBeGreaterThan(6 * RATE);
  const wrong = [];
  for (let n = SOFT; n < is.samples.length; n++) {
    // Where it begins anew it comes softly, so that it does not click.
    if (n % FILM < SOFT) continue;
    if (is.samples[n] !== (samples[n % FILM] ?? 0)) wrong.push(n);
  }
  expect(wrong.slice(0, 5)).toEqual([]);
});

test("what somebody does while it plays is heard at once", async ({ page }) => {
  const { file, samples } = noise(3);
  await open(page, file);
  await page.getByRole("button", { name: "Again and again" }).click();
  // Only what has a sound, so that it is never silent by itself.
  await call(page, "play.setRange", { film: "fi_01kdvdna01e008000000000001", to: 2_000_000_000 });
  await play(page, "Play");
  // A device that stood still for a moment is another one by now, and nothing was heard of it.
  const isLoud = async () => ((await heard(page)).samples.at(-1) ?? 0) !== 0;
  await expect.poll(isLoud).toBe(true);
  const forget = () =>
    page.evaluate(() => {
      (Reflect.get(window, "heard") as unknown[]).length = 0;
    });
  /** When it became silent or loud after this was pressed, in milliseconds. */
  const takes = async (press: () => Promise<unknown>, toSilence: boolean) => {
    const from = await page.evaluate(() => {
      const context = Reflect.get(window, "context") as AudioContext;
      addEventListener(
        "pointerdown",
        () => Object.assign(window, { pressed: context.currentTime * context.sampleRate }),
        { once: true, capture: true },
      );
      return 0;
    });
    await press();
    await expect.poll(isLoud, { intervals: [50] }).toBe(!toSilence);
    const pressed = await page.evaluate(() => Reflect.get(window, "pressed") as number);
    const { at, samples } = await heard(page);
    let n = Math.round(pressed - at) + from;
    while (n < samples.length && (samples[n] === 0) !== toSilence) n++;
    return ((n + at - pressed) / RATE) * 1000;
  };
  const off = page.getByRole("checkbox", { name: /: On$/ });
  const [silent, loud] = [
    await takes(() => off.click(), true),
    await takes(() => off.click(), false),
  ];
  test.info().annotations.push({ type: "milliseconds", description: `${silent}, ${loud}` });
  expect(Math.max(silent, loud)).toBeLessThan(400);

  // Elsewhere in the film it is heard from there on.
  const at = (is: Float32Array) => {
    const end = is.length - 400;
    const [a, b, c] = is.subarray(end);
    return samples.findIndex((x, n) => x === a && samples[n + 1] === b && samples[n + 2] === c);
  };
  await play(page, "Stop");
  await expect.poll(isLoud).toBe(false);
  await call(page, "play.seek", { film: "fi_01kdvdna01e008000000000001", t: 1_411_200_000 });
  await play(page, "Play");
  // It begins softly, so the first of it is not as it is in the file.
  let from = -1;
  await expect
    .poll(async () => {
      from = at((await heard(page)).samples);
      return from;
    })
    .not.toBe(-1);
  expect(from).toBeGreaterThan(2 * RATE);

  // Nobody hears it, and it plays all the same.
  const sound = page.getByRole("button", { name: "Sound", exact: true }).last();
  await expect(sound).toHaveAttribute("aria-pressed", "true");
  await sound.click();
  await expect(sound).toHaveAttribute("aria-pressed", "false");
  await expect(page.getByRole("button", { name: "Stop", exact: true })).toBeVisible();
  await sound.click();

  // The browser does not let it sound, until somebody pressed something.
  await page.evaluate(() => (Reflect.get(window, "context") as AudioContext).suspend());
  await forget();
  await expect.poll(isLoud, { timeout: 5000 }).toBe(true);

  // The device goes away in the middle, and another one comes.
  await page.evaluate(() => (Reflect.get(window, "context") as AudioContext).close());
  await forget();
  await expect.poll(isLoud, { timeout: 5000 }).toBe(true);
});

test("the film and its player are never heard together, and silent stays silent", async ({
  page,
}) => {
  await open(page, noise(3).file);
  await page.getByRole("button", { name: "Listen" }).click();
  const player = page.getByLabel("The film", { exact: true });
  const isPaused = () => player.evaluate((is: HTMLAudioElement) => is.paused);
  await expect.poll(isPaused).toBe(false);
  await play(page, "Play");
  await expect.poll(isPaused).toBe(true);
  await player.evaluate((is: HTMLAudioElement) => is.play());
  await expect(page.getByRole("button", { name: "Play", exact: true })).toBeVisible();
  expect(await isPaused()).toBe(false);

  const sound = page.locator('[data-do="play.setSound"][aria-pressed]');
  const isOn = (is: string) => expect(sound).toHaveAttribute("aria-pressed", is);
  await isOn("true");
  await sound.click();
  await isOn("false");
  await page.reload();
  await isOn("false");
});
