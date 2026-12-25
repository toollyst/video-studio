import type { Refused } from "./messages.ts";

/** Whoever has a project answers at once, in milliseconds. */
const ANSWERS = 300;
/** A page that is just gone lets go of its project in this time. */
const GONE = 2000;
/** So often it says that it still writes, and after so long without a word it is taken from it. */
const [BUSY, SILENT] = [500, 3000];
/** So often somebody who waits looks how long that is. */
const LOOK = 100;
/** So long somebody else goes first who asked for it. */
const FIRST = 5000;

/** What the pages say to each other that have the same project open. */
type Word =
  | { ask: "who"; me: string }
  | { here: string }
  | { take: string }
  | { busy: string }
  | { no: string; why: string }
  /** Everything is saved, or this page has it now. The others read it again. */
  | { saved: string };

/** What the page does about its project. All of these are about the turn that it is given. */
export type Does = {
  /** Somebody wants to go on with it. Comes back when all is saved, or says why it is not. */
  gives(turn: Turn): Promise<string>;
  /** It is the turn of this page. Comes back when it can go on, or says why it cannot. */
  comes(turn: Turn): Promise<string>;
  /** Somebody took it because this page did not answer. */
  loses(turn: Turn): void;
  /** Something was saved elsewhere. */
  hears(turn: Turn): void;
};

const no = (code: Refused["refused"]["code"], say: string, fix?: string): Refused => ({
  refused: fix ? { code, say, fix } : { code, say },
});

/**
 * Whose turn it is to write to a project that several pages have open. Two that write at once
 * would break it. A lock says who it is, which the browser gives to the next one in the row when
 * a page is gone.
 */
export class Turn {
  readonly id: string;
  /** How often something was saved elsewhere, and how much of that this page has read. */
  news = 0;
  read = 0;
  reads = false;
  #does: Does;
  #me = crypto.randomUUID();
  #all: BroadcastChannel;
  #letGo: (() => void) | undefined;
  /** Leaves the row of those who wait for the lock. */
  #row: AbortController | undefined;
  /** Whoever had it when something was heard last, and when that was. */
  #holder = "";
  #heard = 0;
  /** When somebody else asked for it. */
  #asked = Number.NEGATIVE_INFINITY;
  #wants: PromiseWithResolvers<Refused | undefined> | undefined;
  #coming: Promise<string> | undefined;
  #giving = false;
  #closed = false;

  constructor(id: string, does: Does) {
    [this.id, this.#does] = [id, does];
    this.#all = new BroadcastChannel(`kino:${id}`);
    this.#all.onmessage = ({ data }: MessageEvent<Word>) => this.#hear(data);
  }

  /** Whether it is the turn of this page. */
  get holds(): boolean {
    return this.#letGo !== undefined;
  }

  /** Whether this page asked for it. */
  get wants(): boolean {
    return this.#wants !== undefined;
  }

  /** Gets it when nobody has it, or somebody who is just gone. */
  async open(): Promise<boolean> {
    if (await this.#lock({ ifAvailable: true })) return true;
    this.#say({ ask: "who", me: this.#me });
    for (const begin = performance.now(); performance.now() - begin < ANSWERS; ) {
      if (this.#holder) return false;
      await new Promise((later) => setTimeout(later, 10));
    }
    return this.#lock({ signal: AbortSignal.timeout(GONE) });
  }

  /** Waits in the row until it is the turn of this page. */
  wait(): void {
    if (this.#row || this.holds || this.#closed) return;
    const row = new AbortController();
    this.#row = row;
    this.#lock({ signal: row.signal }).then((got) => {
      if (got && this.#row === row) this.#got();
    });
  }

  /** Asks for it. Comes back when this page can go on with the project, or says why it cannot. */
  take(): Promise<Refused | undefined> {
    if (this.#wants) return this.#wants.promise;
    this.#wants = Promise.withResolvers();
    this.#heard = performance.now();
    this.wait();
    this.#say({ take: this.#me });
    let said = performance.now();
    const look = setInterval(() => {
      const now = performance.now();
      if (this.holds) return;
      if (now - this.#heard > SILENT) {
        if (this.#holder) this.#steal();
        else
          this.#end(no("badValue", "the other tab does not answer", "close the other tab first"));
      } else if (now - said > BUSY) {
        // Again and again: whoever got it just now did not hear it before.
        this.#say({ take: this.#me });
        said = now;
      }
    }, LOOK);
    return this.#wants.promise.finally(() => clearInterval(look));
  }

  /** Everything that was done is saved. */
  saved(): void {
    if (this.holds) this.#say({ saved: this.#me });
  }

  /** Lets go of it and waits for the next time, or leaves the row. */
  leave(waits: boolean): void {
    const letGo = this.#letGo;
    this.#letGo = undefined;
    this.#row?.abort();
    this.#row = undefined;
    // In the row before it is free, so that it is never forgotten.
    if (waits) this.wait();
    letGo?.();
  }

  /** The page has another project now. */
  close(): void {
    this.#closed = true;
    this.leave(false);
    this.#all.close();
    this.#end(no("badValue", "another project is open now"));
  }

  #say(word: Word): void {
    if (!this.#closed) this.#all.postMessage(word);
  }

  #end(how?: Refused): void {
    this.#wants?.resolve(how);
    this.#wants = undefined;
  }

  /** Says whether it got the lock, which can take as long as `how` says. */
  #lock(how: LockOptions): Promise<boolean> {
    const { promise, resolve } = Promise.withResolvers<boolean>();
    let mine: (() => void) | undefined;
    const keep = (lock: Lock | null) => {
      const got = lock !== null && !this.#closed;
      resolve(got);
      if (!got) return undefined;
      return new Promise<void>((letGo) => {
        [mine, this.#letGo] = [letGo, letGo];
      });
    };
    navigator.locks.request(`kino:${this.id}`, how, keep).catch(() => {
      resolve(false);
      if (!mine || this.#letGo !== mine) return;
      this.#letGo = undefined;
      this.#does.loses(this);
    });
    return promise;
  }

  async #steal(): Promise<void> {
    this.leave(false);
    if (await this.#lock({ steal: true })) await this.#got();
  }

  async #got(): Promise<void> {
    [this.#row, this.#holder] = [undefined, ""];
    // Whoever asked for it is in the row too, behind this one.
    const isFirst = this.#wants || performance.now() - this.#asked > FIRST;
    this.#asked = Number.NEGATIVE_INFINITY;
    if (!isFirst) return this.leave(true);
    this.#coming = this.#does.comes(this);
    const why = await this.#coming;
    this.#coming = undefined;
    if (!why) this.saved();
    this.#end(why ? no("readOnly", why) : undefined);
  }

  async #give(): Promise<void> {
    if (this.#giving) return;
    this.#giving = true;
    const busy = () => this.#say({ busy: this.#me });
    busy();
    const beat = setInterval(busy, BUSY);
    await Promise.race([this.#coming, new Promise((later) => setTimeout(later, GONE))]);
    const why = await this.#does.gives(this).catch(({ message }: Error) => message);
    clearInterval(beat);
    this.#giving = false;
    if (!this.holds) return;
    if (why) this.#say({ no: this.#me, why });
    else this.leave(true);
  }

  #hear(word: Word): void {
    if ("ask" in word) {
      if (this.holds) this.#say({ here: this.#me });
    } else if ("take" in word) {
      this.#asked = performance.now();
      if (this.holds) this.#give();
    } else {
      const [holder = ""] = Object.values(word);
      [this.#holder, this.#heard] = [holder, performance.now()];
      if ("no" in word) this.#end(no("readOnly", word.why));
      if (!("saved" in word)) return;
      this.news++;
      this.#does.hears(this);
    }
  }
}
