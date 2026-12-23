import { newId } from "./id.ts";
import type {
  Answer,
  Ask,
  Command,
  Done,
  FilmFrames,
  FilmLook,
  FilmView,
  Look,
  Lost,
  Outline,
  ProjectFile,
  Refused,
  Saved,
  Saving,
  Steps,
  View,
} from "./messages.ts";

type Waiting = { resolve: (value: string) => void; reject: (error: Error) => void };
/** `leave` tells that a newer picture took its place. */
type Next = Waiting & { ask: Ask; leave: () => void };

/** The part of a `Worker` that is needed here, so that tests can stand in for it. */
export type Line = Pick<Worker, "postMessage" | "terminate"> & {
  onmessage: ((event: MessageEvent<Answer | Lost | Saved>) => void) | null;
  onerror: ((event: ErrorEvent) => void) | null;
};

/**
 * The engine as the editor sees it. It runs in a worker, so a heavy picture never makes a
 * button wait. Nothing outside this folder knows how the two talk.
 */
export class Engine {
  /** Called when the engine stops by itself and has to be started again. */
  onlost: (why: string) => void = () => {};
  /** Called when something is being saved, is saved, or cannot be. */
  onsaving: (saving: Saving) => void = () => {};

  #line: Line;
  #waiting: Waiting[] = [];
  #showing = false;
  #next: Next | undefined;

  constructor(line: Line) {
    this.#line = line;
    line.onmessage = ({ data }) => {
      if ("lost" in data) return this.#lose(`the graphics card stopped: ${data.lost}`);
      if ("saving" in data) return this.onsaving(data.saving);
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

  /**
   * Makes the files of a new project, in which a camera and a shot are there already. Only
   * `flat` has a color, and it has nothing else. The open project stays as it is.
   */
  async create(kind: "3d" | "flat", name: string, color?: number[]): Promise<ProjectFile[]> {
    const project = JSON.stringify({ kind, name, color, seed: newId("sd") });
    const made = await this.#ask({ do: "create", project });
    const files: { path: string; text: string }[] = JSON.parse(made);
    const encoder = new TextEncoder();
    return files.map(({ path, text }) => ({ path, bytes: encoder.encode(text) }));
  }

  /**
   * Opens a project and says what is in it. When that fails, the old one stays open. It also
   * does when something was done to it that is saved nowhere: then this gives nothing, and
   * whoever does not need that asks once more with `lose`.
   */
  async open(files: ProjectFile[], lose = false): Promise<Outline | undefined> {
    return JSON.parse(await this.#ask({ do: "open", files, lose })) ?? undefined;
  }

  /**
   * The same for a folder that everything is saved in from now on. When no project is there,
   * the open one goes there, and a new one begins when that has a folder already.
   */
  async openToSave(folder: FileSystemDirectoryHandle, lose = false): Promise<Outline | undefined> {
    return JSON.parse(await this.#ask({ do: "openToSave", folder, lose })) ?? undefined;
  }

  /** Runs a command on the open project. One that is refused is an answer and not an error. */
  async run(command: Command): Promise<Done | Refused> {
    // Whose hands these are gets known when there are accounts.
    const envelope = JSON.stringify({ ...command, by: "pe_me", when: Date.now() });
    return JSON.parse(await this.#ask({ do: "run", command: envelope }));
  }

  /** What was done since the project was opened: the newest `last` steps. */
  async steps(last: number): Promise<Steps> {
    const question = JSON.stringify({ name: "history.list", args: { last } });
    return JSON.parse(await this.#ask({ do: "ask", question }));
  }

  /** Which frames of a film belong to which shot. */
  async film(film: string): Promise<FilmFrames | Refused> {
    const question = JSON.stringify({ name: "film.frames", args: { film } });
    return JSON.parse(await this.#ask({ do: "ask", question }));
  }

  /**
   * Shows a scene and says where some of what is in it is, both at the same time. When asked
   * faster than the engine can draw, the times in between are left out and give nothing, and
   * the newest one always comes on screen.
   */
  async look(view: View): Promise<Look | undefined> {
    const looked = await this.#showNewest({ do: "look", ...view });
    return looked === undefined ? undefined : JSON.parse(looked);
  }

  /** The same for a frame of a film. Gives nothing when the film has no such frame either. */
  async lookFilm(view: FilmView): Promise<FilmLook | undefined> {
    const looked = await this.#showNewest({ do: "lookFilm", ...view });
    return looked === undefined ? undefined : (JSON.parse(looked) ?? undefined);
  }

  /** The same for the test card, without any numbers. */
  async show(flicks: number): Promise<void> {
    await this.#showNewest({ do: "show", flicks });
  }

  /** The same for the sample scene, which is there without any project. */
  async showSample(flicks: number): Promise<void> {
    await this.#showNewest({ do: "showSample", flicks });
  }

  #showNewest(ask: Ask): Promise<string | undefined> {
    return new Promise((resolve, reject) => {
      this.#next?.leave();
      this.#next = { ask, resolve, reject, leave: () => resolve(undefined) };
      if (!this.#showing) this.#showNext();
    });
  }

  async #showNext(): Promise<void> {
    this.#showing = true;
    while (this.#next) {
      const { ask, resolve, reject } = this.#next;
      this.#next = undefined;
      await this.#ask(ask).then(resolve, reject);
    }
    this.#showing = false;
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
    const next = this.#next;
    this.#next = undefined;
    for (const waiting of this.#waiting.splice(0)) waiting.reject(new Error(why));
    next?.reject(new Error(why));
  }
}
