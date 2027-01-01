// Mixes what is heard while a film plays, in the worker of its own that reads files too. So
// neither the page nor the engine can keep the sounds waiting.
import type { Live } from "../../../wasm/media.js";
import { type Course, isSame, RATE, stretches } from "./course.ts";
import { SOFT } from "./queue.ts";
import type { FromSpeaker, ToSpeaker } from "./speaker.worklet.ts";

/** What the engine says. Whatever is not in it stays as it was. */
export type ToLive = {
  /** All that is heard in the film, when something of it is new. */
  list?: Uint8Array<ArrayBuffer>;
  /** Files that it did not have yet, by their hashes. */
  files?: Map<string, Blob>;
  /** What is heard when. `null` when nothing is any more. */
  course?: Course | null;
  /** The way to the sound device, when there is another one. */
  speaker?: MessagePort;
};
/** What it says: everything is there for the beginning of this course. */
export type FromLive = { ready: string } | { why: string };

/** So many moments are mixed ahead. */
const AHEAD = RATE * 0.75;
/** And so many at once. The first ones after a change are fewer, so that they are heard soon. */
const PIECE = RATE / 4;
const FIRST = RATE / 10;
/** What changes is heard so many moments later: it has to be mixed before its turn. */
const SOON = Math.round(RATE * 0.02);
/** The files of a film may have so many bytes together in the memory. */
const ROOM = 400 << 20;

/** Of `Live` in the other part only what is needed here. */
type Mixer = Pick<Live, "set" | "needed" | "give" | "mix">;

export class Playing {
  #open: (list: Uint8Array, room: number) => Mixer;
  #tell: (says: FromLive, transfer?: Transferable[]) => void;
  #mixer: Mixer | undefined;
  #files = new Map<string, Blob>();
  #course: Course | null = null;
  #speaker: MessagePort | undefined;
  /** The moment that the device wants next, and the first one that was not mixed yet. */
  #now = 0;
  #next = 0;
  /** The first samples of a film that is about to begin. They go out as soon as it does. */
  #ready: { course: Course; samples: Float32Array<ArrayBuffer> } | undefined;
  /** Whether it mixes right now, and whether something changed since that began. */
  #busy = false;
  #changed = false;

  constructor(
    open: (list: Uint8Array, room: number) => Mixer,
    tell: (says: FromLive, transfer?: Transferable[]) => void,
  ) {
    [this.#open, this.#tell] = [open, tell];
  }

  hear({ list, files, course, speaker }: ToLive): void {
    if (speaker) {
      this.#speaker?.close();
      this.#speaker = speaker;
      this.#now = 0;
      speaker.onmessage = ({ data }: MessageEvent<FromSpeaker>) => {
        this.#now = data.now;
        this.#go();
      };
    }
    for (const [hash, file] of files ?? []) this.#files.set(hash, file);
    if (list) {
      this.#ready = undefined;
      if (this.#mixer) this.#mixer.set(list);
      else this.#mixer = this.#open(list, ROOM);
      if (course === undefined && this.#course?.device === null) this.#prepare(this.#course);
    }
    if (course !== undefined) {
      this.#course = course;
      if (!course) this.#say("stop");
      else if (course.device === null) this.#prepare(course);
    }
    this.#changed = true;
    this.#go();
  }

  #say(what: ToSpeaker): void {
    this.#speaker?.postMessage(what, what === "stop" ? [] : [what.samples.buffer]);
  }

  /** Gets what the beginning needs, and says so. */
  async #prepare(course: Course): Promise<void> {
    // The list is still to come.
    if (!this.#mixer) return;
    this.#ready = undefined;
    const samples = await this.#mix(course, 0, FIRST).catch(() => undefined);
    if (this.#course !== course) return;
    if (samples) this.#ready = { course, samples };
    this.#tell({ ready: course.film });
  }

  async #go(): Promise<void> {
    if (this.#busy) return;
    this.#busy = true;
    try {
      while (await this.#step()) {
        // Until enough of it waits.
      }
    } catch (error) {
      this.#tell({ why: error instanceof Error ? error.message : String(error) });
    } finally {
      this.#busy = false;
    }
  }

  /** Mixes one more piece. `false` when there is nothing to do. */
  async #step(): Promise<boolean> {
    const course = this.#course;
    if (!course || course.device === null) return false;
    const begins = Math.round(course.device * RATE);
    const isNew = this.#changed;
    if (isNew) this.#next = 0;
    const ready = this.#ready;
    this.#ready = undefined;
    if (ready && isSame({ ...course, device: null }, ready.course)) {
      // It can be there before the device has said anything.
      this.#changed = false;
      this.#next = begins + FIRST;
      this.#say({ at: begins, samples: ready.samples });
      return true;
    }
    if (!this.#now) return false;
    // What is late already is left out.
    const at = Math.max(this.#next, begins, this.#now + SOON);
    if (at >= this.#now + AHEAD && at > begins) return false;
    // As long as the device is not there yet, nothing more than the beginning is mixed.
    if (at > this.#now + RATE * 4) return false;
    this.#changed = false;
    const many = isNew ? FIRST : PIECE;
    const samples = await this.#mix(course, at - begins, many);
    // Meanwhile something can have changed. Then that comes instead.
    if (this.#changed || course !== this.#course) return true;
    this.#next = at + many;
    if (samples) this.#say({ at, samples });
    return true;
  }

  async #mix(course: Course, after: number, many: number) {
    const mixer = this.#mixer;
    if (!mixer) return undefined;
    const all = stretches(course, after, many);
    const over = all.flatMap(({ leapt, step, many }) =>
      leapt ? [{ first: leapt.first, step, many: Math.min(many, SOFT) }] : [],
    );
    for (const { first, step, many } of [...all, ...over]) {
      const needed = mixer.needed(first, first + step * many);
      const came = needed.map(async (hash) => {
        // One that cannot be read any more is as good as gone.
        const read = this.#files.get(hash)?.arrayBuffer();
        const bytes = await read?.catch(() => undefined);
        mixer.give(hash, bytes && new Uint8Array(bytes));
      });
      await Promise.all(came);
    }
    const samples = new Float32Array(many * 2);
    let at = 0;
    for (const { first, step, many, leapt } of all) {
      samples.set(mixer.mix(first, step, many), at);
      if (leapt) {
        // What was heard before goes on for a moment while it fades out, or it would click.
        const before = mixer.mix(leapt.first, step, Math.min(many, SOFT));
        for (let n = 0; n < before.length; n++) {
          const share = Math.min(1, (leapt.since + (n >> 1) + 1) / (SOFT + 1));
          const is = samples[at + n] ?? 0;
          samples[at + n] = is * share + (before[n] ?? 0) * (1 - share);
        }
      }
      at += many * 2;
    }
    return samples;
  }
}
