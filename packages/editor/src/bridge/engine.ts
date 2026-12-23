import type {
  Answer,
  Ask,
  Command,
  Done,
  Lost,
  Outline,
  ProjectFile,
  Refused,
} from "./messages.ts";

type Waiting = { resolve: (value: string) => void; reject: (error: Error) => void };

/** The part of a `Worker` that is needed here, so that tests can stand in for it. */
export type Line = Pick<Worker, "postMessage" | "terminate"> & {
  onmessage: ((event: MessageEvent<Answer | Lost>) => void) | null;
  onerror: ((event: ErrorEvent) => void) | null;
};

/**
 * The engine as the editor sees it. It runs in a worker, so a heavy picture never makes a
 * button wait. Nothing outside this folder knows how the two talk.
 */
export class Engine {
  /** Called when the engine stops by itself and has to be started again. */
  onlost: (why: string) => void = () => {};

  #line: Line;
  #waiting: Waiting[] = [];
  #showing = false;
  #next: Ask | undefined;

  constructor(line: Line) {
    this.#line = line;
    line.onmessage = ({ data }) => {
      if ("lost" in data) return this.#lose(`the graphics card stopped: ${data.lost}`);
      const waiting = this.#waiting.shift();
      if (data.ok) waiting?.resolve(data.value);
      else waiting?.reject(new Error(data.why));
    };
    line.onerror = (event) => this.#lose(event.message || "the engine stopped");
  }

  /** Starts an engine that draws on `canvas`. */
  static async start(canvas: HTMLCanvasElement): Promise<Engine> {
    const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
    const engine = new Engine(worker);
    const offscreen = canvas.transferControlToOffscreen();
    try {
      await engine.#ask({ do: "start", canvas: offscreen }, [offscreen]);
    } catch (error) {
      engine.close();
      throw error;
    }
    return engine;
  }

  /** Opens a project and says what is in it. When that fails, the old one stays open. */
  async open(files: ProjectFile[]): Promise<Outline> {
    return JSON.parse(await this.#ask({ do: "open", files }));
  }

  /** Runs a command on the open project. One that is refused is an answer and not an error. */
  async run(command: Command): Promise<Done | Refused> {
    // Whose hands these are gets known when there are accounts.
    const envelope = JSON.stringify({ ...command, by: "pe_me" });
    return JSON.parse(await this.#ask({ do: "run", command: envelope }));
  }

  /**
   * Shows the picture at this time. When asked faster than the engine can draw, the times in
   * between are left out and the newest one always comes on screen.
   */
  show(flicks: number): Promise<void> {
    return this.#showNewest({ do: "show", flicks });
  }

  /** The same for the sample scene, which is there without any project. */
  showSample(flicks: number): Promise<void> {
    return this.#showNewest({ do: "showSample", flicks });
  }

  async #showNewest(ask: Ask): Promise<void> {
    this.#next = ask;
    if (this.#showing) return;
    this.#showing = true;
    try {
      while (this.#next !== undefined) {
        const now = this.#next;
        this.#next = undefined;
        await this.#ask(now);
      }
    } finally {
      this.#showing = false;
    }
  }

  close(): void {
    this.#line.terminate();
    this.#fail("the engine was closed");
  }

  #ask(ask: Ask, transfer: Transferable[] = []): Promise<string> {
    return new Promise((resolve, reject) => {
      // This throws when the message is too big. Then no answer comes, so nobody may wait for it.
      this.#line.postMessage(ask, transfer);
      this.#waiting.push({ resolve, reject });
    });
  }

  #lose(why: string): void {
    this.#line.terminate();
    this.#fail(why);
    this.onlost(why);
  }

  #fail(why: string): void {
    for (const waiting of this.#waiting.splice(0)) waiting.reject(new Error(why));
  }
}
