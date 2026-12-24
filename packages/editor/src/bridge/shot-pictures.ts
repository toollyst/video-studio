import type { SmallPicture } from "./messages.ts";
import type { Wanted } from "./small.ts";
import { Value, type Watched } from "./watch.ts";

/** `drawn` is how often the picture of this shot was drawn. */
export type Small = SmallPicture & { drawn: number };

/** The picture of one shot. Whoever begins to hear it wants it. */
class Shot extends Value<Small | undefined> {
  /** Whether it may look different by now. */
  old = true;
  onwanted = () => {};

  protected override onheard(): void {
    this.onwanted();
  }
}

/**
 * The small pictures of the shots. This only knows who sees one and which of them may be old. The
 * engine draws them when it has time, and knows by itself which of them look different.
 */
export class ShotPictures {
  #want: (all: Wanted[]) => Promise<unknown>;
  #shots = new Map<string, Shot>();
  #due = false;
  /** How often the engine was told what is wanted, and has not answered yet. */
  #telling = 0;

  constructor(want: (all: Wanted[]) => Promise<unknown>) {
    this.#want = want;
  }

  watch(id: string): Watched<Small | undefined> {
    let shot = this.#shots.get(id);
    if (!shot) {
      shot = new Shot(undefined);
      shot.onwanted = () => this.#soon();
      this.#shots.set(id, shot);
    }
    return shot;
  }

  /** Something was changed, so any of them may look different. */
  askAgain(): void {
    for (const shot of this.#shots.values()) shot.old = true;
    this.#soon();
  }

  /** Another project is open. */
  forget(): void {
    this.#shots.clear();
  }

  /** This is how it looks now. Without a picture it is the one that is there. */
  heard(id: string, picture: SmallPicture | undefined): void {
    const shot = this.#shots.get(id);
    // Until the engine has answered, this can be from before the last change. The shot is asked
    // for again then, and the answer is about the picture that was here when that was sent.
    if (!shot || this.#due || this.#telling > 0) return;
    shot.old = false;
    if (picture) shot.value = { ...picture, drawn: (shot.value?.drawn ?? 0) + 1 };
  }

  /** The big picture that follows from the same change goes first. */
  #soon(): void {
    if (this.#due) return;
    this.#due = true;
    setTimeout(() => this.#tell());
  }

  async #tell(): Promise<void> {
    this.#due = false;
    const wanted = [...this.#shots].filter(([, shot]) => shot.old && shot.isHeard);
    if (wanted.length === 0) return;
    this.#telling++;
    const all = wanted.map(([shot, { value }]) => ({ of: { shot }, known: value?.print }));
    // Without an answer the engine is gone, and says so in another way.
    await this.#want(all).catch(() => {});
    this.#telling--;
  }
}
