/** A value from the engine, and a way to hear when it is another one. */
export type Watched<T> = {
  readonly value: T;
  /** Calls `hear` after every change, until what it gives back is called. */
  readonly subscribe: (hear: () => void) => () => void;
};

export class Value<T> implements Watched<T> {
  #value: T;
  #hearing = new Set<{ hear: () => void }>();

  constructor(value: T) {
    this.#value = value;
  }

  get value(): T {
    return this.#value;
  }

  set value(value: T) {
    this.#value = value;
    for (const { hear } of [...this.#hearing]) hear();
  }

  get isHeard(): boolean {
    return this.#hearing.size > 0;
  }

  // Not a method, so that it can be handed on alone and stays the same one.
  readonly subscribe = (hear: () => void) => {
    // Its own object, so that stopping twice is not stopping somebody else.
    const one = { hear };
    this.#hearing.add(one);
    this.onheard();
    return () => {
      this.#hearing.delete(one);
    };
  };

  /** Called when there is one more who hears it. */
  protected onheard(): void {}
}

/**
 * The answer to a question that is asked again whenever it may be another one, but only while
 * somebody hears it. Before the first answer it is `undefined`.
 */
export class Answered extends Value<unknown> {
  #ask: () => Promise<string>;
  #text = "";
  #old = true;
  #asking = false;

  constructor(ask: () => Promise<string>) {
    super(undefined);
    this.#ask = ask;
  }

  /** The answer may be another one now. */
  askAgain(): void {
    this.#old = true;
    this.#follow();
  }

  protected override onheard(): void {
    this.#follow();
  }

  async #follow(): Promise<void> {
    if (this.#asking) return;
    this.#asking = true;
    // However often something changes while an answer is on its way, one more is enough.
    while (this.#old && this.isHeard) {
      this.#old = false;
      // Without an answer the engine is gone, and says so in another way.
      const text = await this.#ask().catch(() => this.#text);
      if (text === this.#text) continue;
      this.#text = text;
      this.value = JSON.parse(text);
    }
    this.#asking = false;
  }
}
