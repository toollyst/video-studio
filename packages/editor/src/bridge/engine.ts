import { newId } from "./id.ts";
import type {
  Answer,
  Answers,
  Ask,
  Command,
  Done,
  FilmLook,
  FilmView,
  Look,
  Lost,
  Outline,
  Picture,
  Played,
  PlayState,
  ProjectFile,
  Refused,
  Saved,
  Saving,
  Size,
  View,
} from "./messages.ts";
import { apply } from "./outline.ts";
import { Past } from "./past.ts";
import { ShotPictures, type Small } from "./shot-pictures.ts";
import { Answered, Value, type Watched } from "./watch.ts";

type Said = Extract<Answer, { ok: true }>;
type Waiting = { resolve: (said: Said) => void; reject: (error: Error) => void };
/** `leave` tells that a newer picture took its place. */
type Next = {
  ask: Picture;
  resolve: (value: string) => void;
  reject: (error: Error) => void;
  leave: () => void;
};

/** The part of a `Worker` that is needed here, so that tests can stand in for it. */
export type Line = Pick<Worker, "postMessage" | "terminate"> & {
  onmessage: ((event: MessageEvent<Answer | Lost | Saved | Played>) => void) | null;
  onerror: ((event: ErrorEvent) => void) | null;
};

/**
 * The engine as the editor sees it. It runs in a worker, so a heavy picture never makes a
 * button wait. Nothing outside this folder knows how the two talk.
 */
export class Engine {
  /** Called when the engine stops by itself and has to be started again. */
  onlost: (why: string) => void = () => {};
  /** Called with every new frame of a film that plays, and whenever how it plays changes. */
  onplay: (now: PlayState & Partial<Played>) => void = () => {};

  /** What another engine has to be given to get to the same project. */
  readonly past = new Past();
  /** What could not be done again, when this one was given the past of another. */
  missed = "";

  #line: Line;
  #gone = "";
  #waiting: Waiting[] = [];
  #showing = false;
  #next: Next | undefined;
  /** The picture that was asked for last, and the size the next one should have. */
  #last: Picture | undefined;
  #wanted: Size | undefined;
  #size = new Value<Size | undefined>(undefined);
  #history = new Value({ undo: false, redo: false });
  #saving = new Value<Saving>({ state: "none" });
  #outline = new Value<Outline | undefined>(undefined);
  #answers = new Map<string, Answered>();
  /** Whether a hand moves something right now. */
  #dragging = false;
  #playing = false;
  #small = new ShotPictures(
    (shot, known) => this.#send({ do: "shotPicture", shot, known }).then(({ small }) => small),
    () => this.#showing || this.#dragging || this.#playing,
  );

  constructor(line: Line) {
    this.#line = line;
    line.onmessage = ({ data }) => {
      if ("lost" in data) return this.#lose(`the graphics card stopped: ${data.lost}`);
      if ("broken" in data) return this.#lose(`the engine stopped: ${data.broken}`);
      if ("saving" in data) {
        this.past.saving(data.saving.state === "saved");
        this.#saving.value = data.saving;
        return;
      }
      if ("at" in data) return this.#played(data);
      const waiting = this.#waiting.shift();
      if (!data.ok) return waiting?.reject(new Error(data.why));
      if (data.size) this.#size.value = data.size;
      waiting?.resolve(data);
    };
    line.onerror = (event) => this.#lose(event.message || "the engine stopped");
  }

  /**
   * Starts an engine that draws on `canvas`. With the `past` of another one it goes to where
   * that was, or as far as it gets: see `missed`.
   */
  static async start(canvas: HTMLCanvasElement, past?: Past): Promise<Engine> {
    const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
    const engine = new Engine(worker);
    const offscreen = canvas.transferControlToOffscreen();
    try {
      await engine.#ask({ do: "start", canvas: offscreen }, [offscreen]);
      if (past?.isOpen) await engine.goThrough(past);
    } catch (error) {
      engine.close();
      throw error;
    }
    return engine;
  }

  /**
   * Does everything again that another engine did, up to the first command that is refused.
   * What is in a folder is there already.
   */
  async goThrough({ files, changes, folder, saved }: Past): Promise<void> {
    if (files.length > 0) await this.open(files, true);
    for (const [at, envelopes] of changes.entries()) {
      for (const envelope of envelopes) {
        const said = await this.#run(JSON.parse(envelope).name, envelope);
        if (!("refused" in said)) continue;
        this.missed = `could not get past ${at} of ${changes.length} changes: ${said.refused.say}`;
        break;
      }
      if (this.missed) break;
    }
    if (!folder) return;
    // One that is empty still takes all of this. In any other, its own project counts.
    if (!(await this.openToSave(folder))) await this.openToSave(folder, true);
    this.missed = saved ? "" : "what was done last may not have been saved";
  }

  /**
   * Makes the files of a new project, in which a camera and a shot are there already. Only
   * `flat` has a color, and it has nothing else. The open project stays as it is.
   */
  async create(kind: "3d" | "flat", name: string, color?: number[]): Promise<ProjectFile[]> {
    const project = JSON.stringify({ kind, name, color, seed: newId("sd") });
    return this.#files({ do: "create", project });
  }

  /** The files of the open project. What is being dragged is where it was. */
  async files(): Promise<ProjectFile[]> {
    return this.#files({ do: "files" });
  }

  async #files(ask: Ask): Promise<ProjectFile[]> {
    const files: { path: string; text: string }[] = JSON.parse(await this.#ask(ask));
    const encoder = new TextEncoder();
    return files.map(({ path, text }) => ({ path, bytes: encoder.encode(text) }));
  }

  /**
   * Opens a project and says what is in it. When that fails, the old one stays open. It also
   * does when something was done to it that is saved nowhere: then this gives nothing, and
   * whoever does not need that asks once more with `lose`.
   */
  async open(files: ProjectFile[], lose = false): Promise<Outline | undefined> {
    const outline: Outline | null = JSON.parse(await this.#ask({ do: "open", files, lose }));
    if (!outline) return undefined;
    this.past.opened(files);
    this.#opened(outline, { undo: false, redo: false });
    return outline;
  }

  /**
   * The same for a folder that everything is saved in from now on. When no project is there,
   * the open one goes there, and a new one begins when that has a folder already.
   */
  async openToSave(folder: FileSystemDirectoryHandle, lose = false): Promise<Outline | undefined> {
    const said = await this.#ask({ do: "openToSave", folder, lose });
    const outline: Outline | null = JSON.parse(said);
    if (!outline) return undefined;
    this.past.openedToSave(folder, this.#saving.value.state === "saved");
    // What was done to it before can still be taken back.
    const { at, steps } = await this.ask("history.list", { last: 200 });
    this.#opened(outline, { undo: at > 0, redo: steps.some(({ done }) => !done) });
    return outline;
  }

  #opened(outline: Outline, history: { undo: boolean; redo: boolean }): void {
    this.#dragging = false;
    this.#playing = false;
    this.#small.forget();
    this.#outline.value = outline;
    this.#history.value = history;
    this.#askAgain();
  }

  /** Runs a command on the open project. One that is refused is an answer and not an error. */
  async run(command: Command): Promise<Done | Refused> {
    // Whose hands these are gets known when there are accounts.
    const envelope = JSON.stringify({ ...command, by: "pe_me", when: Date.now() });
    return this.#run(command.name, envelope);
  }

  async #run(name: string, envelope: string): Promise<Done | Refused> {
    const said: Done | Refused = JSON.parse(await this.#ask({ do: "run", command: envelope }));
    this.past.add(name, envelope, "changed" in said);
    if ("refused" in said) return said;
    const { changed, undo, redo } = said;
    const outline = this.#outline.value;
    if (outline && changed.length > 0) this.#outline.value = apply(outline, changed);
    const { value } = this.#history;
    if (value.undo !== undo || value.redo !== redo) this.#history.value = { undo, redo };
    // While a hand moves, the outline is all that follows it.
    const moving = name === "drag.begin" || name === "drag.update";
    const letGo = name === "drag.commit" || name === "drag.cancel";
    if (moving || letGo) this.#dragging = moving;
    if (letGo || (changed.length > 0 && !moving)) this.#askAgain();
    return said;
  }

  #askAgain(): void {
    for (const answer of this.#answers.values()) answer.askAgain();
    this.#small.askAgain();
  }

  /**
   * The small picture of a shot. It is drawn while somebody hears it and nothing else is asked
   * for, and again when it looks different.
   */
  shotPicture(shot: string): Watched<Small | undefined> {
    return this.#small.watch(shot);
  }

  #played(now: PlayState & Partial<Played>): void {
    this.#playing = now.playing;
    if (!now.playing) this.#small.goOn();
    this.onplay(now);
  }

  /** Plays a film, goes to a moment of it, in flicks, or stops it. Nothing in it changes. */
  async play(name: "play.toggle", args: { film: string }): Promise<PlayState | Refused>;
  async play(name: "play.seek", args: { film: string; t: number }): Promise<PlayState | Refused>;
  async play(name: "play.stop"): Promise<PlayState | Refused>;
  async play(name: string, args?: object): Promise<PlayState | Refused> {
    const command = JSON.stringify({ name, args });
    const said: PlayState | Refused = JSON.parse(await this.#ask({ do: "play", command }));
    if ("at" in said) this.#played(said);
    return said;
  }

  /** Answers a question about the open project, or says why it cannot. Nothing changes. */
  async ask<Name extends keyof Answers>(name: Name, args?: object): Promise<Answers[Name]> {
    return JSON.parse(await this.#ask({ do: "ask", question: JSON.stringify({ name, args }) }));
  }

  /** The answer to a question, always as it is now. The same question gives the same object. */
  watch<Name extends keyof Answers>(name: Name, args?: object): Watched<Answers[Name] | undefined> {
    // It can be long, so it is kept up to date here with what every command says it changed.
    if (name === "project.outline") return this.#outline as Watched<Answers[Name] | undefined>;
    const question = JSON.stringify({ name, args });
    let answer = this.#answers.get(question);
    if (!answer) {
      answer = new Answered(() => this.#ask({ do: "ask", question }));
      this.#answers.set(question, answer);
    }
    return answer as Watched<Answers[Name] | undefined>;
  }

  /** Whether there is something to undo and redo. */
  get history(): Watched<{ undo: boolean; redo: boolean }> {
    return this.#history;
  }

  /** Whether what was done is saved. */
  get saving(): Watched<Saving> {
    return this.#saving;
  }

  /** How many points the picture has, which can be fewer than wanted. */
  get size(): Watched<Size | undefined> {
    return this.#size;
  }

  /**
   * Gives the picture another size. The canvas is empty until something is drawn on it, so the
   * size travels with the next picture, and when none is wanted the last one is drawn again.
   */
  resize(width: number, height: number): void {
    // Something that is folded away has no size.
    if (!(width > 0 && height > 0)) return;
    this.#wanted = [width, height];
    // When this fails the engine is gone, or the next picture says what is wrong.
    if (this.#last && !this.#next) this.#showNewest(this.#last).catch(() => {});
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

  #showNewest(ask: Picture): Promise<string | undefined> {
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
      this.#last = ask;
      const size = this.#wanted;
      await this.#ask(size ? { ...ask, size } : ask).then(resolve, reject);
    }
    this.#showing = false;
    this.#small.goOn();
  }

  close(): void {
    this.#line.terminate();
    this.#fail("the engine was closed");
  }

  async #ask(ask: Ask, transfer: Transferable[] = []): Promise<string> {
    return (await this.#send(ask, transfer)).value;
  }

  #send(ask: Ask, transfer: Transferable[] = []): Promise<Said> {
    return new Promise((resolve, reject) => {
      if (this.#gone) throw new Error(this.#gone);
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
    this.#gone ||= why;
    const next = this.#next;
    this.#next = undefined;
    for (const waiting of this.#waiting.splice(0)) waiting.reject(new Error(why));
    next?.reject(new Error(why));
  }
}
