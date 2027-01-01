import type { Heard, Speaks } from "../messages.ts";
import { Value } from "../watch.ts";
import { RATE } from "./course.ts";
import speaker from "./speaker.worklet.ts?worker&url";

/** So often the engine hears what the sound device counts. */
const TELLS = 100;
/** And so often as long as it does not count: a film waits for that. */
const SOON = 20;
/** A device that still counts nothing after so long is none. */
const PATIENCE = 500;
/** So long it is kept after a film stopped, because it takes its time to come back. */
const RESTS = 10_000;
/** When it broke, another one is tried after so long. */
const AGAIN = 1000;
/** Under this name the browser keeps how much later somebody hears than the device says. */
const KEPT = "kopfkino-late";
/** And under this one that nothing is to be heard. */
const SILENT = "kopfkino-silent";
/** Nobody hears that much later or earlier, in milliseconds. */
export const MOST_LATE = 300;

/** What somebody said about what they hear: whether, and how many milliseconds later. */
export const ears = new Value({ on: kept(SILENT) === 0, late: kept(KEPT) });

export function setEars({ on = ears.value.on, late = ears.value.late }): void {
  ears.value = { on, late: Math.round(late) };
  try {
    localStorage.setItem(KEPT, `${ears.value.late}`);
    localStorage.setItem(SILENT, on ? "0" : "1");
  } catch {
    // Then it counts as long as the page is open.
  }
}

/**
 * The sound device of this computer. It plays what comes from whoever mixes, and what it counts
 * is the clock by which a film plays. Only a page can ask one, and only after somebody pressed
 * something.
 */
export class Device {
  /** Whether it counts. Nobody knows at first. */
  readonly counts = new Value<boolean | undefined>(undefined);
  #tell: (says: Heard | Speaks, transfer?: Transferable[]) => void;
  #context: AudioContext | undefined;
  #loud: GainNode | undefined;
  #leave = ears.subscribe(() => this.#hears());
  #timer: ReturnType<typeof setTimeout> | undefined;
  #rest: ReturnType<typeof setTimeout> | undefined;
  #goes = false;
  /** What it counted last, and since when that is so. */
  #last = 0;
  #since = 0;
  /** Whether the engine knows that there is none. */
  #isSilent = true;
  /** When the last one was asked for. */
  #opened = 0;

  constructor(tell: (says: Heard | Speaks, transfer?: Transferable[]) => void) {
    this.#tell = tell;
  }

  /** Whether anything is heard. A film goes by the device all the same. */
  #hears(): void {
    const now = this.#context?.currentTime ?? 0;
    // Not at once, or it would click.
    this.#loud?.gain.setTargetAtTime(ears.value.on ? 1 : 0, now, 0.01);
  }

  begin(): void {
    clearTimeout(this.#rest);
    this.#rest = undefined;
    if (!this.#context) this.#open();
    this.#context?.resume().catch(() => {});
    if (this.#goes) return;
    this.#goes = true;
    [this.#last, this.#since] = [Number.NaN, performance.now()];
    this.#look();
  }

  stop(): void {
    if (!this.#goes) return;
    clearTimeout(this.#timer);
    this.#goes = false;
    // Otherwise it would keep the computer awake.
    this.#rest = setTimeout(() => this.#context?.suspend().catch(() => {}), RESTS);
    this.#says(null, performance.now());
  }

  close(): void {
    this.stop();
    this.#leave();
    clearTimeout(this.#rest);
    this.#context?.close().catch(() => {});
    this.#context = undefined;
  }

  /** Whoever mixes gets a way to it, without this page in between. */
  async connect(): Promise<void> {
    const context = this.#context;
    if (!context) return;
    try {
      await context.audioWorklet.addModule(speaker);
      if (context !== this.#context || context.state === "closed") return;
      const node = new AudioWorkletNode(context, "speaker", {
        ...{ numberOfInputs: 0, outputChannelCount: [2] },
      });
      const loud = new GainNode(context, { gain: ears.value.on ? 1 : 0 });
      this.#loud?.disconnect();
      this.#loud = loud;
      node.connect(loud).connect(context.destination);
      const { port1, port2 } = new MessageChannel();
      node.port.postMessage(port1, [port1]);
      this.#tell({ do: "speaks", speaker: port2 }, [port2]);
      if (this.#goes) this.#look();
    } catch {
      // It counts all the same, and the film is silent.
    }
  }

  /**
   * Clicks at the next whole seconds of the device, and says when each of them is heard, for
   * somebody who compares that with what they see. Gives how to stop it.
   */
  clicks(heard: () => void): () => void {
    this.begin();
    const context = this.#context;
    if (!context) return () => {};
    let next = Math.ceil(context.currentTime + 0.2);
    let waits: number[] = [];
    const timer = setInterval(() => {
      const now = performance.now();
      const at = read(context, now);
      if (!at) return;
      if (next < context.currentTime + 0.5) {
        const sound = new OscillatorNode(context, { frequency: 1000 });
        sound.connect(context.destination);
        sound.start(next);
        sound.stop(next + 0.01);
        waits.push(next++);
      }
      const is = at.device + (now - at.at - ears.value.late) / 1000;
      if (waits.some((one) => one <= is)) heard();
      waits = waits.filter((one) => one > is);
    }, 4);
    return () => {
      clearInterval(timer);
      this.stop();
    };
  }

  #open(): AudioContext | undefined {
    this.#opened = performance.now();
    if (typeof AudioContext === "undefined") return undefined;
    try {
      // The browser makes other samples of these when the device wants that, once and at the end.
      const context = new AudioContext({ latencyHint: "playback", sampleRate: RATE });
      // Some count nothing while there is no sound.
      const [silence, off] = [new ConstantSourceNode(context), new GainNode(context, { gain: 0 })];
      silence.connect(off).connect(context.destination);
      silence.start();
      this.#context = context;
      this.connect();
      return context;
    } catch {
      // There can be too many, or none at all.
      return undefined;
    }
  }

  #look(): void {
    clearTimeout(this.#timer);
    // A browser lets a film be heard only after somebody pressed something, and that can be while
    // it plays. Others take the sound away for a call.
    if (this.#context?.state !== "running" && navigator.userActivation?.hasBeenActive) {
      this.#context?.resume().catch(() => {});
    }
    const now = performance.now();
    const { device, at } = (this.#context && read(this.#context, now)) ?? { device: null, at: now };
    if (device !== null && device !== this.#last) [this.#last, this.#since] = [device, now];
    // One that was taken away can go on to say that it runs.
    const isDead = device === null || now - this.#since > PATIENCE;
    if (!isDead) this.#isThere(true);
    else if (now - this.#since > PATIENCE) this.#isThere(false);
    this.#says(isDead ? null : device, at);
    const isGone = this.#context?.state === "closed" || (isDead && this.counts.value === false);
    if (isGone && now - this.#opened > AGAIN) this.#openAgain();
    this.#timer = setTimeout(
      () => this.#look(),
      isDead && now - this.#since < PATIENCE ? SOON : TELLS,
    );
  }

  /** The one that was there is gone, and there can be another one by now. */
  #openAgain(): void {
    const before = this.#context;
    [this.#context, this.#loud] = [undefined, undefined];
    if (before && before.state !== "closed") before.close().catch(() => {});
    this.#open()
      ?.resume()
      .catch(() => {});
  }

  #says(device: number | null, at: number): void {
    const next = (this.#loud && this.#context?.currentTime) ?? null;
    const heard = device === null ? null : device - ears.value.late / 1000;
    // As long as there is nothing, that is said once.
    const isNothing = heard === null && next === null;
    if (isNothing && this.#isSilent) return;
    this.#isSilent = isNothing;
    this.#tell({ do: "heard", device: heard, at: performance.timeOrigin + at, next });
  }

  #isThere(counts: boolean): void {
    if (this.counts.value !== counts) this.counts.value = counts;
  }
}

function kept(name: string): number {
  try {
    const is = Number(localStorage.getItem(name));
    return Math.abs(is) <= MOST_LATE ? is : 0;
  } catch {
    return 0;
  }
}

/** Which of its seconds is heard, and when. */
function read(context: AudioContext, now: number): { device: number; at: number } | undefined {
  if (context.state !== "running") return undefined;
  const { contextTime = 0, performanceTime = 0 } = context.getOutputTimestamp();
  // Some versions of Safari count something else here.
  const isRight = Math.abs(contextTime - context.currentTime) < 1 && contextTime > 0;
  if (isRight && Math.abs(performanceTime - now) < 1000) {
    return { device: contextTime, at: performanceTime };
  }
  return { device: context.currentTime - (context.outputLatency || context.baseLatency), at: now };
}
