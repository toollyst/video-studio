import type { SmallOf, SmallPicture } from "../messages.ts";
import { Value, type Watched } from "../watch.ts";
import type { Wanted } from "./small.ts";

/** `drawn` is how often this picture was drawn. */
export type Small = SmallPicture & { drawn: number };

/** So many that nobody hears are kept, for when they are seen again. Together about 20 MB. */
const KEPT = 200;

/** One picture. Whoever begins to hear it wants it. */
class One extends Value<Small | undefined> {
  readonly of: SmallOf;
  /** Whether it may look different by now. */
  old = true;
  onwanted = () => {};

  constructor(of: SmallOf) {
    super(undefined);
    this.of = of;
  }

  protected override onheard(): void {
    this.onwanted();
  }
}

function idOf(of: SmallOf): string {
  if ("camera" in of) return `${of.camera} ${of.t} ${of.shot ?? ""}`;
  if ("n" in of) return `${of.shot} ${of.n} ${JSON.stringify(of.calc ?? {})}`;
  return "shot" in of ? of.shot : of.entity;
}

/**
 * The small pictures of shots, entities and cameras. This only knows who sees one and which of them may be
 * old. The engine draws them when it has time, and knows by itself which of them look different.
 */
export class SmallPictures {
  #want: (all: Wanted[]) => Promise<unknown>;
  #all = new Map<string, One>();
  #due = false;
  /** How often the engine was told what is wanted, and has not answered yet. */
  #telling = 0;

  constructor(want: (all: Wanted[]) => Promise<unknown>) {
    this.#want = want;
  }

  watch(of: SmallOf): Watched<Small | undefined> {
    const id = idOf(of);
    const there = this.#all.get(id);
    if (there) return there;
    const one = new One(of);
    one.onwanted = () => {
      // Those that were heard last are kept the longest.
      this.#all.delete(id);
      this.#all.set(id, one);
      this.#soon();
    };
    this.#all.set(id, one);
    return one;
  }

  /** Something was changed, so any of them may look different. */
  askAgain(): void {
    for (const one of this.#all.values()) one.old = true;
    this.#soon();
  }

  /** Another project is open. What is still seen can be in there too. */
  forget(): void {
    this.#keep(0);
  }

  /** This is how it looks now. Without a picture it is the one that is there. */
  heard(of: SmallOf, picture: SmallPicture | undefined): void {
    const one = this.#all.get(idOf(of));
    // Until the engine has answered, this can be from before the last change. It is asked for
    // again then, and the answer is about the picture that was here when that was sent.
    if (!one || this.#due || this.#telling > 0) return;
    one.old = false;
    if (picture) one.value = { ...picture, drawn: (one.value?.drawn ?? 0) + 1 };
  }

  /** Leaves only so many that nobody hears, and those that came last. */
  #keep(count: number): void {
    const unheard = [...this.#all].filter(([, one]) => !one.isHeard);
    for (const [id] of unheard.slice(0, Math.max(unheard.length - count, 0))) this.#all.delete(id);
  }

  /** The big picture that follows from the same change goes first. */
  #soon(): void {
    if (this.#due) return;
    this.#due = true;
    setTimeout(() => this.#tell());
  }

  async #tell(): Promise<void> {
    this.#due = false;
    this.#keep(KEPT);
    const wanted = [...this.#all.values()].filter((one) => one.old && one.isHeard);
    if (wanted.length === 0) return;
    this.#telling++;
    const all = wanted.map(({ of, value }) => ({ of, known: value?.print }));
    // Without an answer the engine is gone, and says so in another way.
    await this.#want(all).catch(() => {});
    this.#telling--;
  }
}
