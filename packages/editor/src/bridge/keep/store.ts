import type {
  Assets,
  Project,
  Raw,
  Refused,
  SaverAsk,
  SaverSays,
  Saving,
  Used,
} from "../messages.ts";
import { Value, type Watched } from "../watch.ts";
import { LAST } from "./disk.ts";

type Numbered = Extract<SaverSays, { n: number }>;
const STOPPED = "the part that saves stopped";
/** Nobody can say any more where the files of the project are. */
const NONE: Assets = { all: [], lost: [{ path: "assets", why: STOPPED }] };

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
  #came = new Value(false);
  /** What was said last, and how much the engine had told until its last answer. */
  #said: Saving | undefined;
  #sent = 0;
  #waiting: ((used: Used) => void)[] = [];
  #forAssets: ((all: Assets) => void)[] = [];
  #projects = new Value<Project[] | undefined>(undefined);
  /** The projects that were open here, and those in which any page did something. */
  #own = new Set<string>();
  #heard = new Set<string>();
  /** The list that is read right now, and the one after that. */
  #reading: Promise<unknown> = Promise.resolve();
  #next: Promise<Project[]> | undefined;
  /** Who waits for an answer with this number. */
  #asking = new Map<number, (says: Numbered) => void>();
  #numbers = 0;
  /** Whether a command was run, and whether the browser was asked to keep what it did. */
  #ran = false;
  #asked = false;

  constructor() {
    this.#worker.onmessage = ({ data }: MessageEvent<SaverSays>) => {
      if ("used" in data) return this.#waiting.shift()?.(data.used);
      if ("assets" in data) return this.#forAssets.shift()?.(data.assets);
      if ("n" in data) return this.#asking.get(data.n)?.(data);
      const before = this.#said;
      this.#said = data.saving;
      const { editing, project } = data.saving;
      this.#own.add(project);
      const isSame = before?.project === project;
      if (isSame && before.editing === "tab" && editing === "here") this.#came.value = true;
      else if (!isSame || editing !== "here") this.#came.value = false;
      this.#show();
    };
    try {
      const all = new BroadcastChannel(LAST);
      all.onmessage = ({ data }: MessageEvent<string | null>) => data && this.#heard.add(data);
    } catch {
      // Then no other page is heard.
    }
    this.#worker.onerror = () => {
      const none = {
        folder: "",
        project: "",
        at: 0,
        full: false,
        exported: true,
        heard: 0,
        again: undefined,
      };
      const here = { editing: "here", turnWhy: "" } as const;
      this.isGone = true;
      for (const all of this.#forAssets.splice(0)) all(NONE);
      this.#saving.value = {
        ...(this.#said ?? { ...none, ...here, left: "" }),
        state: "failed",
        why: "the part that saves stopped. Download the project and load this page again",
      };
      for (const [n, told] of this.#asking) told({ n, why: STOPPED });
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
    this.#came.value = false;
  }

  /** Whether the project came here by itself, because the tab that had it is gone. */
  get came(): Watched<boolean> {
    return this.#came;
  }

  /** Goes on with the project in this tab when another one has it, or says why not. */
  editHere(): Promise<Refused | undefined> {
    return this.#turns("editHere");
  }

  /** Gives up what was done here after another tab took the project over. */
  followOther(): Promise<Refused | undefined> {
    return this.#turns("followOther");
  }

  async #turns(what: "editHere" | "followOther"): Promise<Refused | undefined> {
    const says = await this.#askFor((n) => ({ do: what, n }));
    return "refused" in says ? says.refused : undefined;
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

  /** The projects in the browser as they were read last, once they were. */
  get projects(): Watched<Project[] | undefined> {
    return this.#projects;
  }

  /** The same, and only read again when another page has one that is not among them. */
  known(): Project[] | Promise<Project[]> {
    const all = this.#projects.value;
    const isKnown = (is: string) => this.#own.has(is) || all?.some(({ id }) => id === is);
    return all && [...this.#heard].every(isKnown) ? all : this.list();
  }

  /**
   * Reads them again, the newest first. That can take long, so it is only done once at a time.
   * Everybody who asks meanwhile gets what is read right after it.
   */
  list(): Promise<Project[]> {
    this.#next ??= this.#reading.then(() => {
      this.#next = undefined;
      const read = this.#askFor((n) => ({ do: "list", n }));
      this.#reading = read.catch(() => {});
      return read.then((says) => {
        const all = "list" in says ? says.list : [];
        this.#projects.value = all;
        return all;
      });
    });
    return this.#next;
  }

  /** All that is there of one of them, even when it cannot be opened, or nothing. */
  async raw(project: string): Promise<Raw | undefined> {
    const says = await this.#askFor((n) => ({ do: "raw", n, project }));
    return "raw" in says ? says.raw : undefined;
  }

  async #askFor(ask: (n: number) => SaverAsk): Promise<Numbered> {
    if (this.isGone) throw new Error(STOPPED);
    const n = ++this.#numbers;
    this.#worker.postMessage(ask(n));
    const says = await new Promise<Numbered>((told) => this.#asking.set(n, told));
    this.#asking.delete(n);
    if ("why" in says) throw new Error(says.why);
    return says;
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
