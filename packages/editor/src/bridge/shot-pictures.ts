import type { SmallPicture } from "./messages.ts";
import { Value, type Watched } from "./watch.ts";

/** `drawn` is how often the picture of this shot was drawn. */
export type Small = SmallPicture & { drawn: number };

type Ask = (shot: string, known: string | undefined) => Promise<SmallPicture | undefined>;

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
 * The small pictures of the shots. They are asked for one at a time and only while nothing else
 * is `busy` with the engine, so a big picture never waits for more than one of them. The engine
 * knows by itself which of them look different: the others are not drawn.
 */
export class ShotPictures {
  #ask: Ask;
  #busy: () => boolean;
  #shots = new Map<string, Shot>();
  #asking = false;

  constructor(ask: Ask, busy: () => boolean) {
    this.#ask = ask;
    this.#busy = busy;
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

  /** The big picture that follows from the same change goes first. */
  #soon(): void {
    setTimeout(() => this.goOn());
  }

  async goOn(): Promise<void> {
    if (this.#asking) return;
    this.#asking = true;
    while (!this.#busy()) {
      const next = [...this.#shots].find(([, shot]) => shot.old && shot.isHeard);
      if (!next) break;
      const [id, shot] = next;
      shot.old = false;
      const known = shot.value;
      // Without an answer there is no picture, and the engine says in another way what is wrong.
      const small = await this.#ask(id, known?.print).catch(() => undefined);
      if (small) shot.value = { ...small, drawn: (known?.drawn ?? 0) + 1 };
    }
    this.#asking = false;
  }
}
