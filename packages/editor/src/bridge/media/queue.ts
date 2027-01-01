// What a sound device plays next. It knows nothing of films: every sample has the number of the
// moment at which it is heard.

/** So many samples a change takes, so that nobody hears a click. */
export const SOFT = 240;
/** So many moments can be waiting. */
const ROOM = 1 << 18;

export class Queue {
  #left = new Float32Array(ROOM);
  #right = new Float32Array(ROOM);
  /** The moment after the last one that is there. */
  #until = 0;
  /** Whether something has to be there, and how often it was not. */
  #goes = false;
  missing = 0;

  /**
   * From the moment `at` on this is heard, left and right beside each other, and nothing of what
   * was there for later. What is late already is left out. `now` is the next moment that is read.
   */
  put(at: number, samples: Float32Array, now: number): void {
    const many = Math.min(samples.length / 2, now + ROOM - at);
    const first = Math.max(0, now - at);
    if (first >= many) return;
    // Where there was nothing it was silent.
    for (let moment = Math.max(this.#until, now); moment < at + first; moment++) {
      this.#write(moment, 0, 0);
    }
    const begins = at + first;
    for (let n = first; n < many; n++) {
      const moment = at + n;
      const left = samples[n * 2] ?? 0;
      const right = samples[n * 2 + 1] ?? 0;
      const passed = moment - begins;
      // Right after what was there nothing changes.
      if (passed >= SOFT || this.#until === begins) {
        this.#write(moment, left, right);
        continue;
      }
      const share = (passed + 1) / (SOFT + 1);
      const slot = moment & (ROOM - 1);
      const isThere = moment < this.#until;
      const l = (isThere && this.#left[slot]) || 0;
      const r = (isThere && this.#right[slot]) || 0;
      this.#write(moment, l + (left - l) * share, r + (right - r) * share);
    }
    this.#until = at + many;
    this.#goes = true;
  }

  /** What is there fades out from now on. */
  stop(now: number): void {
    const end = Math.min(this.#until, now + SOFT);
    for (let moment = now; moment < end; moment++) {
      const share = 1 - (moment - now + 1) / (SOFT + 1);
      const slot = moment & (ROOM - 1);
      this.#write(moment, (this.#left[slot] ?? 0) * share, (this.#right[slot] ?? 0) * share);
    }
    this.#until = end;
    this.#goes = false;
  }

  /** Takes what is heard from `now` on. Makes nothing that has to be cleaned up after it. */
  take(now: number, left: Float32Array, right: Float32Array): void {
    for (let n = 0; n < left.length; n++) {
      const isThere = now + n < this.#until;
      const slot = (now + n) & (ROOM - 1);
      left[n] = (isThere && this.#left[slot]) || 0;
      right[n] = (isThere && this.#right[slot]) || 0;
      if (!isThere && this.#goes) this.missing++;
    }
  }

  #write(moment: number, left: number, right: number): void {
    const slot = moment & (ROOM - 1);
    this.#left[slot] = left;
    this.#right[slot] = right;
  }
}
