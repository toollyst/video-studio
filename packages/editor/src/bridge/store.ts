import type { Assets, SaverAsk, SaverSays, Saving, Used } from "./messages.ts";
import { Value, type Watched } from "./watch.ts";

/** Nobody can say any more where the files of the project are. */
const NONE: Assets = { all: [], lost: [{ path: "assets", why: "the part that saves stopped" }] };

/**
 * The one who saves, as the page sees it. It runs in a worker of its own and outlives every
 * engine: what one of them did is still here when the next one starts.
 */
export class Store {
  /** Called when nobody saves any more. */
  ongone: () => void = () => {};
  isGone = false;

  #worker = new Worker(new URL("./saver.ts", import.meta.url), { type: "module" });
  #saving = new Value<Saving | undefined>(undefined);
  #loose = new Value(false);
  /** What was said last, and how much the engine had told until its last answer. */
  #said: Saving | undefined;
  #sent = 0;
  #waiting: ((used: Used) => void)[] = [];
  #forAssets: ((all: Assets) => void)[] = [];
  /** Whether a command was run, and whether the browser was asked to keep what it did. */
  #ran = false;
  #asked = false;

  constructor() {
    this.#worker.onmessage = ({ data }: MessageEvent<SaverSays>) => {
      if ("used" in data) return this.#waiting.shift()?.(data.used);
      if ("assets" in data) return this.#forAssets.shift()?.(data.assets);
      this.#said = data.saving;
      this.#show();
    };
    this.#worker.onerror = () => {
      const none = { folder: "", at: 0, full: false, exported: true, left: "" as const, heard: 0 };
      this.isGone = true;
      for (const all of this.#forAssets.splice(0)) all(NONE);
      this.#saving.value = {
        ...(this.#said ?? none),
        state: "failed",
        why: "the part that saves stopped. Download the project and load this page again",
      };
      this.ongone();
    };
  }

  /** Whether what was done is saved. Before anybody knows, there is nothing. */
  get saving(): Watched<Saving | undefined> {
    return this.#saving;
  }

  /** Whether the browser may throw the project away when it needs the room. */
  get loose(): Watched<boolean> {
    return this.#loose;
  }

  /** The way for another engine, which holds `lock` for as long as it is there. */
  connect(): { port: MessagePort; lock: string } {
    const { port1: engine, port2: port } = new MessageChannel();
    const lock = `kino-engine:${crypto.randomUUID()}`;
    this.#worker.postMessage({ engine, lock } satisfies SaverAsk, [engine]);
    this.#sent = 0;
    return { port, lock };
  }

  /** So much had the engine told when it answered. What was saved before that is not all. */
  sent(sent: number): void {
    if (sent === this.#sent) return;
    this.#sent = sent;
    this.#show();
  }

  ran(): void {
    this.#ran = true;
  }

  used(): Promise<Used> {
    this.#worker.postMessage({ do: "used" } satisfies SaverAsk);
    return new Promise((used) => this.#waiting.push(used));
  }

  /** All files of the open project that are no records. They are not in the memory. */
  async assets(): Promise<Assets> {
    if (this.isGone) return NONE;
    this.#worker.postMessage({ do: "assets" } satisfies SaverAsk);
    return new Promise((all) => this.#forAssets.push(all));
  }

  /** What was kept from another visit can go when nobody promised otherwise. */
  async wasKept(): Promise<void> {
    this.#loose.value = !(await navigator.storage?.persisted?.().catch(() => false));
  }

  #show(): void {
    if (!this.#said || this.isGone) return;
    const early = this.#said.state === "saved" && this.#said.heard < this.#sent;
    this.#saving.value = early ? { ...this.#said, state: "saving" } : this.#said;
    // Now there is something to lose. Some browsers ask the visitor, so it is asked only once.
    if (!this.#ran || this.#asked || early || this.#said.state !== "saved") return;
    if (this.#said.folder) return;
    this.#asked = true;
    this.#persist();
  }

  async #persist(): Promise<void> {
    const { storage } = navigator;
    const kept = async () => (await storage.persisted()) || (await storage.persist());
    // Whoever does not even answer promised nothing.
    this.#loose.value = !(await kept().catch(() => false));
  }
}
