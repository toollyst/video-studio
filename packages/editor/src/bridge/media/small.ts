import type { Says, Work } from "../jobs.ts";
import type { SmallOf } from "../messages.ts";

/** A small picture that somebody wants, and the fingerprint of the one that is there. */
export type Wanted = { of: SmallOf; known?: string | undefined };

/** Draws the small pictures that are wanted, one at a time. */
export class SmallWork implements Work {
  #says: Says;
  /** Draws one, and gives how to say so. When that has to be done once more it gives nothing. */
  #draw: (one: Wanted) => Promise<(() => void) | undefined>;
  #all: Wanted[] = [];
  #done = 0;

  constructor(says: Says, draw: (one: Wanted) => Promise<(() => void) | undefined>) {
    this.#says = says;
    this.#draw = draw;
  }

  /** From here on these are wanted and no others. */
  want(all: Wanted[]): void {
    this.#all = [...all];
    this.#says.done(this.#done, this.#done + all.length);
  }

  async step(): Promise<"more" | "done"> {
    const all = this.#all;
    const [one] = all;
    if (!one) return "done";
    const say = await this.#draw(one);
    // When others are wanted by now, this one can be old, and it is among them if it still counts.
    if (say && all === this.#all) {
      all.shift();
      say();
      this.#done++;
      this.#says.done(this.#done, this.#done + all.length);
    }
    return this.#all.length > 0 ? "more" : "done";
  }

  free(): void {
    this.#all = [];
  }
}
