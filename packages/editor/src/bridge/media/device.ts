import type { Heard } from "../messages.ts";
import { Value } from "../watch.ts";

/** So often the engine hears what the sound device counts. */
const TELLS = 100;
/** A device that still counts nothing after so long is none. */
const PATIENCE = 500;

/**
 * What the sound device of this computer counts, for the clock by which a film plays. Only a page
 * can ask one, and only after somebody pressed something. It plays silence, because some count
 * nothing while there is no sound.
 */
export class Device {
  /** Whether it counts. Nobody knows at first. */
  readonly counts = new Value<boolean | undefined>(undefined);
  #tell: (heard: Heard) => void;
  #context: AudioContext | undefined;
  #timer: ReturnType<typeof setInterval> | undefined;
  /** What it counted last, and since when that is so. */
  #last = 0;
  #since = 0;

  constructor(tell: (heard: Heard) => void) {
    this.#tell = tell;
  }

  begin(): void {
    if (this.#timer !== undefined) return;
    this.#context ??= open();
    this.#context?.resume().catch(() => {});
    [this.#last, this.#since] = [Number.NaN, performance.now()];
    this.#timer = setInterval(() => this.#look(), TELLS);
  }

  stop(): void {
    if (this.#timer === undefined) return;
    clearInterval(this.#timer);
    this.#timer = undefined;
    // Otherwise it would keep the computer awake.
    this.#context?.suspend().catch(() => {});
    this.#tell({ do: "heard", device: null, at: here(performance.now()) });
  }

  close(): void {
    this.stop();
    this.#context?.close().catch(() => {});
    this.#context = undefined;
  }

  #look(): void {
    const now = performance.now();
    const { device, at } = (this.#context && read(this.#context, now)) ?? { device: null, at: now };
    if (device !== null && device !== this.#last) [this.#last, this.#since] = [device, now];
    // One that was taken away can go on to say that it runs.
    const isDead = device === null || now - this.#since > PATIENCE;
    if (!isDead) this.#says(true);
    else if (now - this.#since > PATIENCE) this.#says(false);
    this.#tell({ do: "heard", device: isDead ? null : device, at: here(at) });
  }

  #says(counts: boolean): void {
    if (this.counts.value !== counts) this.counts.value = counts;
  }
}

/** The clock of a page and that of a worker begin at different times. */
const here = (at: number) => performance.timeOrigin + at;

function open(): AudioContext | undefined {
  if (typeof AudioContext === "undefined") return undefined;
  try {
    const context = new AudioContext({ latencyHint: "playback" });
    const [silence, off] = [new ConstantSourceNode(context), new GainNode(context, { gain: 0 })];
    silence.connect(off).connect(context.destination);
    silence.start();
    return context;
  } catch {
    // There can be too many, or none at all.
    return undefined;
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
