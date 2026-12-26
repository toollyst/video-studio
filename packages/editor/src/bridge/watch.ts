import { same } from "@kopfkino/ui/same";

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
    this.put(value);
    this.tell();
  }

  /** Nobody hears of it before `tell`. */
  protected put(value: T): void {
    this.#value = value;
  }

  protected tell(): void {
    for (const { hear } of [...this.#hearing]) {
      try {
        hear();
      } catch (error) {
        // What goes wrong for one keeps it from none of the others.
        queueMicrotask(() => {
          throw error;
        });
      }
    }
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
 * Questions that are asked at once. All of their answers are heard at once as well, because the
 * page is drawn again for each that comes alone.
 */
export class Together {
  #now: Answered[] | undefined;

  add(one: Answered): void {
    if (!this.#now) {
      const all: Answered[] = [];
      this.#now = all;
      queueMicrotask(() => {
        this.#now = undefined;
        Answered.hear(all);
      });
    }
    this.#now.push(one);
  }
}

/**
 * The answer to a question that is asked again whenever it may be another one, but only while
 * somebody hears it. Before the first answer it is `undefined`. What is not new in an answer
 * stays the same object.
 */
export class Answered extends Value<unknown> {
  #ask: () => Promise<string>;
  #together: Together;
  #text = "";
  #old = true;
  /** What is on its way. */
  #asked: Promise<string> | undefined;

  constructor(ask: () => Promise<string>, together = new Together()) {
    super(undefined);
    this.#ask = ask;
    this.#together = together;
  }

  /** The answer may be another one now. */
  askAgain(): void {
    this.#old = true;
    this.#follow();
  }

  protected override onheard(): void {
    this.#follow();
  }

  #follow(): void {
    // However often something changes while an answer is on its way, one more is enough.
    if (this.#asked || !this.#old || !this.isHeard) return;
    this.#old = false;
    // Without an answer the engine is gone, and says so in another way.
    this.#asked = this.#ask().catch(() => this.#text);
    this.#together.add(this);
  }

  /** Waits for all of these, and only then changes any of them. */
  static async hear(all: Answered[]): Promise<void> {
    const texts = await Promise.all(all.map((one) => one.#asked));
    // From here on nothing waits, or the page would be drawn with only some of them.
    const news = all.flatMap((one, at) => {
      const text = texts[at];
      if (!text || text === one.#text) return [];
      one.#text = text;
      return [{ one, now: same(one.value, JSON.parse(text)) }];
    });
    for (const one of all) one.#asked = undefined;
    for (const { one, now } of news) one.put(now);
    for (const { one } of news) one.tell();
    for (const one of all) one.#follow();
  }
}
