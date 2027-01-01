// A film that plays and its sounds begin together. The engine says which sample is heard when, a
// worker of its own mixes that, and the sound device gets it from there.
import type { Heard } from "../messages.ts";
import { type Course, isSame } from "./course.ts";
import type { FromLive, ToLive } from "./live.ts";
import PictureWorker from "./picture-worker.ts?worker&inline";
import type { SoundsOf } from "./sounds.ts";

/** So many milliseconds a film waits for its sounds. Then it goes, and they come as they can. */
const PATIENCE = 500;
/** What is mixed has so many seconds to get to the device. */
const WAY = 0.08;

type Needs = {
  /** What is heard in a film as it is now, or nothing when there is no such film. */
  sounds: (film: string) => Pick<SoundsOf, "list" | "files"> | undefined;
  /** Which sample is heard when, as the engine says it. */
  course: () => Course | undefined;
  /** The film begins at this second of the device. */
  beginAt: (device: number) => void;
  part: () => Promise<WebAssembly.Module>;
  /** Nobody is there any more who talks to the device. */
  lost: () => void;
};

export class Sounding {
  #needs: Needs;
  #worker: Worker | undefined;
  /** What came before the worker was there. */
  #early: ToLive[] = [];
  #isHere = false;
  #heard: Heard | undefined;
  /** What was said last. */
  #course: Course | undefined;
  #list: Uint8Array<ArrayBuffer> | undefined;
  #known = new Set<string>();
  #speaker: MessagePort | undefined;
  /** Until when the film waits, and whether its sounds are ready. */
  #waits: { until: number; isReady: boolean } | undefined;

  constructor(needs: Needs) {
    this.#needs = needs;
  }

  /** What the device counts. */
  heard(heard: Heard): void {
    this.#heard = heard;
    this.follow();
  }

  /** There is another way to the device. */
  speaks(speaker: MessagePort): void {
    if (this.#worker) this.#tell({ speaker });
    else this.#speaker = speaker;
  }

  /** Somebody did something with what plays, or with the project. */
  changed(what: "play" | "project"): void {
    const course = this.#needs.course();
    if (!course) {
      this.#waits = undefined;
      this.follow();
      return;
    }
    if (what === "project" || course.film !== this.#course?.film || course.device === null) {
      this.#tellSounds(course.film);
    }
    if (course.device !== null || !this.#list) {
      this.#waits = undefined;
      this.follow();
      return;
    }
    // Something else of what plays changed while it waits already.
    if (what === "project" || (this.#waits && isSame(this.#course, course))) return;
    this.#waits = { until: performance.now() + PATIENCE, isReady: false };
    this.#course = course;
    this.#tell({ course });
  }

  /** The film waits for something else first, and for its sounds only after that. */
  waitsLonger(): void {
    if (this.#waits) this.#waits.until = performance.now() + PATIENCE;
  }

  /** Whether the film has to wait. Once it has not, it begins together with its sounds. */
  waits(): boolean {
    if (!this.#waits) return false;
    const { until, isReady } = this.#waits;
    const now = performance.now();
    const isLate = now >= until;
    const { device = null, next = null, at = 0 } = this.#heard ?? {};
    if (!isLate && (!isReady || device === null || next === null)) return true;
    this.#waits = undefined;
    if (!isLate && next !== null) {
      const passed = (performance.timeOrigin + now - at) / 1000;
      this.#needs.beginAt(next + passed + WAY);
      this.follow();
    }
    return false;
  }

  /** Says which sample is heard when, if that is something else than before. */
  follow(): void {
    // Its first picture is there already, but it did not really begin.
    if (this.#waits) return;
    const course = this.#list && this.#needs.course();
    if (isSame(this.#course, course)) return;
    this.#course = course;
    this.#tell({ course: course ?? null });
  }

  #tellSounds(film: string): void {
    const sounds = this.#needs.sounds(film);
    if (!sounds || (sounds.files.size === 0 && !this.#worker)) {
      this.#list = undefined;
      return;
    }
    const { list, files } = sounds;
    const was = this.#list;
    if (was?.length === list.length && list.every((byte, at) => byte === was[at])) return;
    this.#list = list;
    for (const [hash, file] of files) {
      if (this.#known.has(hash)) continue;
      this.#known.add(hash);
      file.then((file) => {
        if (file) this.#tell({ files: new Map([[hash, file]]) });
        // It can come later, when somebody brings it along.
        else this.#known.delete(hash);
      });
    }
    // After them, so that nothing of it is silent that is there.
    Promise.all(files.values()).then(() => {
      if (this.#list === list) this.#tell({ list: list.slice() });
    });
  }

  #tell(live: ToLive): void {
    if (this.#isHere) {
      this.#send(live);
      return;
    }
    this.#early.push(live);
    if (this.#worker || !live.list) return;
    const worker = new PictureWorker();
    this.#worker = worker;
    worker.onmessage = ({ data }: MessageEvent<FromLive>) => {
      if ("ready" in data && this.#waits) this.#waits.isReady = true;
    };
    worker.onerror = () => this.#gone();
    this.#needs.part().then(
      (part) => {
        if (this.#worker !== worker) return;
        const speaker = this.#speaker;
        worker.postMessage({ live: speaker ? { speaker } : {}, part }, speaker ? [speaker] : []);
        this.#speaker = undefined;
        this.#isHere = true;
        for (const live of this.#early.splice(0)) this.#send(live);
      },
      () => this.#gone(),
    );
  }

  /** Without it the film is silent, until somebody plays it again. */
  #gone(): void {
    this.#worker?.terminate();
    [this.#worker, this.#isHere, this.#early] = [undefined, false, []];
    [this.#list, this.#course, this.#waits] = [undefined, undefined, undefined];
    this.#known.clear();
    this.#needs.lost();
  }

  #send(live: ToLive): void {
    this.#worker?.postMessage({ live }, live.speaker ? [live.speaker] : []);
  }
}
