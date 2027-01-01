import type { Page } from "@playwright/test";
import type { File } from "./bc-editor.ts";
import { tone } from "./bc-files.ts";

const RATE = 48_000;
/** Every quarter of a second of the long sound is higher than the one before, by so much. */
const [PART, LOWEST, STEP] = [0.25, 200, 48];

/** Ten seconds in which every quarter of a second has its own height, so that it says where it is. */
export function ladder(name = "ladder.wav", loud = 0.2): File {
  const parts = 40;
  const file = tone(name, parts * PART, 0);
  const long = (file.bytes.length - 44) / parts;
  // Each has whole waves only, so that nothing clicks between them.
  for (let i = 0; i < parts; i++)
    tone(name, PART, loud, LOWEST + STEP * i).bytes.copy(file.bytes, 44 + i * long, 44);
  return file;
}

/** What was heard in a twentieth of a second: where in the long sound that is, and how loud. */
export type Moment = { place: number | undefined; loud: number };
export type Recording = {
  moments: Moment[];
  /** The places one after the other, without what is silent. */
  places: number[];
  /** Silences between sounds, in milliseconds. */
  holes: number[];
  /** The greatest step from one sample to the next. A click is a great one. */
  clicks: number;
};

/** Writes down everything that goes to the sound device. Before the page is opened. */
export async function record(page: Page) {
  await page.addInitScript(() => {
    const code = `registerProcessor("ears", class extends AudioWorkletProcessor {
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
    const fed = new WeakSet<AudioNode>();
    const connect = AudioNode.prototype.connect as (...args: unknown[]) => AudioNode;
    AudioNode.prototype.connect = function (this: AudioNode, ...args: unknown[]) {
      const [to] = args;
      if (this instanceof AudioWorkletNode && to instanceof AudioNode) fed.add(to);
      // Behind what makes it silent, so that this has what somebody hears.
      if (fed.has(this) && to === this.context.destination) {
        const ears = new AudioWorkletNode(this.context, "ears");
        const heard: [number, Float32Array][] = [];
        ears.port.onmessage = ({ data }) => heard.push([data.at, data.left]);
        connect.call(this, ears);
        connect.call(ears, to);
        Object.assign(window, { heard });
      }
      return connect.apply(this, args);
    } as typeof AudioNode.prototype.connect;
  });
}

/** What is heard of a film that plays. */
export class Ears {
  constructor(private readonly page: Page) {}

  /** What was heard before does not count any more. */
  listen = () =>
    this.page.evaluate(() => {
      const heard = Reflect.get(window, "heard") as unknown[] | undefined;
      heard?.splice(0);
    });

  /** Everything since then. `speed` is how fast the film played, because it is higher then. */
  async heard(speed = 1): Promise<Recording> {
    const text = await this.page.evaluate(() => {
      const all = (Reflect.get(window, "heard") ?? []) as [number, Float32Array][];
      const first = all[0]?.[0] ?? 0;
      const samples = new Float32Array(all.length ? (all.at(-1)?.[0] ?? 0) + 128 - first : 0);
      for (const [at, left] of all) samples.set(left, at - first);
      const bytes = new Uint8Array(samples.buffer);
      let text = "";
      for (let n = 0; n < bytes.length; n += 8192)
        text += String.fromCharCode(...bytes.subarray(n, n + 8192));
      return btoa(text);
    });
    const bytes = Buffer.from(text, "base64");
    const all = new Float32Array(new Uint8Array(bytes).buffer);
    const moments: Moment[] = [];
    const long = RATE / 20;
    for (let n = 0; n + long <= all.length; n += long)
      moments.push(moment(all.subarray(n, n + long), speed));
    const holes: number[] = [];
    let [silent, clicks, began] = [0, 0, false];
    for (let n = 0; n < all.length; n++) {
      const is = all[n] ?? 0;
      if (n) clicks = Math.max(clicks, Math.abs(is - (all[n - 1] ?? 0)));
      if (Math.abs(is) < 1e-6) silent++;
      else {
        // Two samples of a wave can be 0, and that is none.
        if (began && silent > RATE / 1000) holes.push(Math.round((silent / RATE) * 1000));
        [silent, began] = [0, true];
      }
    }
    const places = moments.flatMap(({ place }) => (place === undefined ? [] : [place]));
    return { moments, places, holes, clicks };
  }

  private get sound() {
    // The room has the same name.
    return this.page
      .locator("[data-panel=timeline]")
      .getByRole("button", { name: "Sound", exact: true });
  }
  /** Whether a film that plays is heard. */
  isOn = async () => (await this.sound.getAttribute("aria-pressed")) === "true";
  switch = () => this.sound.click();

  private get player() {
    return this.page.locator("[data-panel=sounds] audio");
  }
  /** Presses "Listen" and waits until it is heard. */
  async pressListen() {
    await this.page
      .locator("[data-panel=sounds]")
      .getByRole("button", { name: "Listen", exact: true })
      .click();
    for (let i = 0; i < 100 && !(await this.listens()); i++) await this.page.waitForTimeout(200);
  }
  listens = async () =>
    (await this.player.count()) > 0 &&
    this.player.evaluate((one) => one instanceof HTMLAudioElement && !one.paused);

  /** Opens or closes what makes up for speakers that are late. */
  foldSpeakers = () => this.page.getByText("Match my speakers", { exact: true }).click();
  later = (by: "+ 10" | "− 10") =>
    this.page.getByRole("button", { name: by, exact: true }).first().click();
  howLate = async () =>
    /[-−]?\d+ ms later/.exec(await this.page.locator("[data-panel=sounds]").innerText())?.[0];
}

function moment(samples: Float32Array, speed: number): Moment {
  const loud = Math.sqrt(samples.reduce((sum, x) => sum + x * x, 0) / samples.length);
  // Where it begins or ends nobody can say how high it is.
  const silent = samples.filter((x) => Math.abs(x) < 1e-6).length;
  if (loud < 0.004 || silent > RATE / 500) return { place: undefined, loud };
  // From the first to the last time that it goes up through 0.
  let [first, last, waves] = [0, 0, -1];
  for (let n = 1; n < samples.length; n++) {
    const [a, b] = [samples[n - 1] ?? 0, samples[n] ?? 0];
    if (a >= 0 || b < 0) continue;
    last = n - b / (b - a);
    if (waves++ < 0) first = last;
  }
  if (waves < 2) return { place: undefined, loud };
  const high = (waves * RATE) / (last - first) / speed;
  return { place: ((high - LOWEST) / STEP) * PART, loud };
}
