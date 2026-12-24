import { EMPTY } from "./empty.ts";
import { newId } from "./id.ts";
import type {
  Alone,
  Answer,
  Answers,
  Ask,
  Command,
  Done,
  Export,
  Exported,
  Exporting,
  Exports,
  FilmLook,
  FilmView,
  InTheWay,
  LastOne,
  Look,
  Lost,
  Outline,
  Picture,
  Played,
  PlayState,
  ProjectFile,
  Refused,
  SceneView,
  Size,
  View,
  ViewChange,
  Views,
} from "./messages.ts";
import { apply } from "./outline.ts";
import { Past } from "./past.ts";
import { ShotPictures, type Small } from "./shot-pictures.ts";
import type { Store } from "./store.ts";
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

/** Who made a film into a file hears here what comes of it. */
type Making = {
  done: (count: number) => void;
  resolve: (file: Exported | null) => void;
  reject: (error: Error) => void;
};

/** What has no size is folded away. */
const sized = (size: Size): ViewChange =>
  size.every((side) => side > 0) ? { size } : { hidden: true };

/** The part of a `Worker` that is needed here, so that tests can stand in for it. */
export type Line = Pick<Worker, "postMessage" | "terminate"> & {
  onmessage: ((event: MessageEvent<Answer | Lost | Played | Exporting>) => void) | null;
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

  /** What another engine has to be given to get to the same project, when it is saved nowhere. */
  readonly past = new Past();
  /** What could not be done again, when this one was given the past of another. */
  missed = "";

  #line: Line;
  #store: Store | undefined;
  /** Whether the browser can keep projects. */
  #keeps = false;
  #gone = "";
  #waiting: Waiting[] = [];
  #showing = false;
  #next: Next | undefined;
  /** The picture that was asked for last. */
  #last: Picture | undefined;
  /** The views that are on their way, those that are there, and what is new about any of them. */
  #coming = new Set<string>();
  #there = new Set<string>();
  #changes = new Map<string, ViewChange>();
  #due = false;
  #views = new Value<Views | undefined>(undefined);
  #history = new Value({ undo: false, redo: false });
  #outline = new Value<Outline | undefined>(undefined);
  #answers = new Map<string, Answered>();
  /** The films that are made into files, by their number. */
  #exports = new Map<number, Making>();
  #exported = 0;
  /** Whether a hand moves something right now. */
  #dragging = false;
  #playing = false;
  #small = new ShotPictures(
    (shot, known) =>
      this.#send({ do: "smallPicture", of: { shot }, known }).then(({ small }) => small),
    () => this.#showing || this.#dragging || this.#playing,
  );

  constructor(line: Line, store?: Store) {
    this.#line = line;
    this.#store = store;
    line.onmessage = ({ data }) => {
      if ("lost" in data) return this.#lose(`the graphics card stopped: ${data.lost}`);
      if ("broken" in data) return this.#lose(`the engine stopped: ${data.broken}`);
      if ("at" in data) return this.#played(data);
      if ("exporting" in data) return this.#heard(data.exporting);
      const waiting = this.#waiting.shift();
      if (!data.ok) return waiting?.reject(new Error(data.why));
      if (data.views) this.#shown(data.views);
      if (data.sent !== undefined) store?.sent(data.sent);
      waiting?.resolve(data);
    };
    line.onerror = (event) => this.#lose(event.message || "the engine stopped");
  }

  /**
   * Starts an engine. What it does goes to `store`, and nothing is on screen yet. For so many
   * milliseconds it tries again when there is no graphics card.
   */
  static async start(store: Store, patience = 0): Promise<Engine> {
    const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
    const engine = new Engine(worker, store);
    const { port, lock } = store.connect();
    const alone = () => worker.postMessage({ do: "alone" } satisfies Alone);
    store.ongone = alone;
    try {
      const started = engine.#ask({ do: "start", saver: port, lock, patience }, [port]);
      if (store.isGone) alone();
      await started;
    } catch (error) {
      engine.close();
      throw error;
    }
    // A worker can be gone without a word. Then this gets what it held.
    navigator.locks?.request(lock, () => engine.#lose("the engine stopped"));
    return engine;
  }

  /**
   * Goes on with the project that was open last, also when that was in another engine. Where
   * nothing can be saved, that takes the `past` of the other one. Without any a new project
   * begins. Gives why it is not the last one, or not all of it.
   */
  async openLast(past?: Past): Promise<string> {
    const last: LastOne | null = JSON.parse(await this.#ask({ do: "openLast" }));
    if (last) {
      this.#keeps = last.browser;
      await this.#saved(last.outline);
      if (!this.#store?.saving.value?.exported) await this.#store?.wasKept();
      return last.why;
    }
    if (!past?.isOpen) await this.open(EMPTY);
    else await this.goThrough(past);
    return this.missed;
  }

  /** Does everything again that another engine did, up to the first command that is refused. */
  async goThrough({ files, changes }: Past): Promise<void> {
    await this.open(files, true);
    for (const [at, envelopes] of changes.entries()) {
      for (const envelope of envelopes) {
        const said = await this.#run(JSON.parse(envelope).name, envelope);
        if (!("refused" in said)) continue;
        this.missed = `could not get past ${at} of ${changes.length} changes: ${said.refused.say}`;
        return;
      }
    }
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
   * does when something is in the way: then this says what, and whoever does not mind asks once
   * more with `lose`. Where the browser can keep projects, this one is saved there from now on.
   */
  async open(files: ProjectFile[], lose = false): Promise<Outline | InTheWay> {
    const said: Outline | InTheWay = JSON.parse(await this.#ask({ do: "open", files, lose }));
    if (typeof said === "string") return said;
    this.past.opened(this.#keeps ? [] : files);
    this.#opened(said, { undo: false, redo: false });
    return said;
  }

  /**
   * The same for a folder that everything is saved in from now on. When no project is there,
   * the open one goes there, and a new one begins when that is saved in a folder already.
   */
  async openToSave(folder: FileSystemDirectoryHandle, lose = false): Promise<Outline | InTheWay> {
    const said = JSON.parse(await this.#ask({ do: "openToSave", folder, lose }));
    if (typeof said === "string") return said as InTheWay;
    this.past.opened([]);
    await this.#saved(said);
    return said;
  }

  /** What was done to it before can still be taken back. */
  async #saved(outline: Outline): Promise<void> {
    // At once, because a command that is answered before the list changes this one already.
    this.#opened(outline, { undo: false, redo: false });
    const { at, steps } = await this.ask("history.list", { last: 200 });
    this.#history.value = { undo: at > 0, redo: steps.some(({ done }) => !done) };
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
    this.#store?.ran();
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
    // What no list has can be another one too, so also when `changed` is empty.
    if (!moving) this.#askAgain();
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
    if (now.views) this.#shown(now.views);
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
    // No small picture begins now that the first one of the film would have to wait for.
    if (name === "play.toggle") this.#playing = true;
    const said: PlayState | Refused = JSON.parse(await this.#ask({ do: "play", command }));
    if ("at" in said) this.#played(said);
    else if (name === "play.toggle") {
      this.#playing = false;
      this.#small.goOn();
    }
    return said;
  }

  /**
   * Makes a file of a film as it is now, while everything else goes on. `heard` is told whenever
   * another frame is done. It ends with the file, with an error that says why there is none, or
   * with nothing when it was stopped.
   */
  export(
    ask: Export,
    heard: (now: Exports & { done: number }) => void,
  ): { finished: Promise<Exported | null>; stop: () => void } {
    const id = ++this.#exported;
    const { promise: finished, resolve, reject } = Promise.withResolvers<Exported | null>();
    let about: Exports = { frames: 0, codec: null };
    const done = (done: number) => heard({ ...about, done });
    this.#exports.set(id, { done, resolve, reject });
    const begun = this.#ask({ do: "export", id, ...ask }).then((text) => {
      const said: Exports | Refused = JSON.parse(text);
      if (!this.#exports.has(id)) return;
      if ("refused" in said) {
        const { say, fix } = said.refused;
        this.#heard({ id, failed: fix ? `${say} (${fix})` : say });
      } else {
        about = said;
        done(0);
      }
    });
    begun.catch((error: Error) => this.#heard({ id, failed: error.message }));
    const stop = () => {
      // A file that is on its way already is not wanted any more either.
      if (!this.#exports.delete(id)) return;
      resolve(null);
      this.#ask({ do: "stopExport", id }).catch(() => {});
    };
    return { finished, stop };
  }

  #heard({ id, ...what }: Exporting["exporting"]): void {
    const making = this.#exports.get(id);
    if (!making) return;
    if (!("done" in what)) this.#exports.delete(id);
    if ("done" in what) making.done(what.done);
    else if ("failed" in what) making.reject(new Error(what.failed));
    else making.resolve(what);
  }

  /** Answers a question about the open project, or says why it cannot. Nothing changes. */
  async ask<Name extends keyof Answers>(name: Name, args?: object): Promise<Answers[Name]> {
    const said = JSON.parse(
      await this.#ask({ do: "ask", question: JSON.stringify({ name, args }) }),
    );
    // The engine says only once which views are gone.
    if (name === "engine.views") this.#shown(said);
    return said;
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

  /** What is on screen: how big every view is, and which moment it shows. */
  get views(): Watched<Views | undefined> {
    return this.#views;
  }

  #shown(views: Views): void {
    for (const id of views.gone) this.#forget(id);
    this.#views.value = views;
  }

  #forget(id: string): void {
    this.#coming.delete(id);
    this.#there.delete(id);
    this.#changes.delete(id);
  }

  /**
   * Shows the same moment on one more canvas, which can be in any window. It can be handed over
   * only once. When it is refused, the other views go on.
   */
  async addView(id: string, canvas: HTMLCanvasElement, change: ViewChange = {}): Promise<void> {
    const usual: Omit<View, "id"> = {
      what: "filmed",
      from: null,
      size: [1, 1],
      quality: 1,
      hidden: false,
    };
    const size = sized([canvas.width, canvas.height]);
    const view = { ...usual, ...change, ...size, id };
    const offscreen = canvas.transferControlToOffscreen();
    this.#coming.add(id);
    await this.#ask({ do: "addView", view, canvas: offscreen }, [offscreen]);
    // It can have been dropped before it was there.
    if (!this.#coming.delete(id)) return;
    this.#there.add(id);
    this.#showAgain();
  }

  /**
   * Changes some of what a view shows. That travels with the next picture, because a canvas of
   * another size is empty, and when none is wanted the last one is drawn again. What has no size
   * is folded away and stays as big as it was.
   */
  setView(id: string, { size, ...change }: ViewChange): void {
    this.#changes.set(id, { ...this.#changes.get(id), ...change, ...(size && sized(size)) });
    if (this.#there.has(id)) this.#showAgain();
  }

  /** Shows nothing there any more. Nothing happens when it is gone already. */
  async dropView(id: string): Promise<void> {
    this.#forget(id);
    await this.#ask({ do: "dropView", id });
  }

  /** What is changed together comes on screen together. */
  #showAgain(): void {
    if (this.#due) return;
    this.#due = true;
    queueMicrotask(() => {
      this.#due = false;
      // When this fails the engine is gone, or the next picture says what is wrong.
      if (this.#last && !this.#next) this.#showNewest(this.#last).catch(() => {});
    });
  }

  /** What the engine has not heard yet about the views that are there. */
  #news(): Picture["views"] {
    const news = [...this.#changes].filter(([id]) => this.#there.has(id));
    for (const [id] of news) this.#changes.delete(id);
    return news.length > 0 ? news.map(([id, change]) => ({ id, ...change })) : undefined;
  }

  /**
   * Shows a scene and says where some of what is in it is, both at the same time. When asked
   * faster than the engine can draw, the times in between are left out and give nothing, and
   * the newest one always comes on screen.
   */
  async look(view: SceneView): Promise<Look | undefined> {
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
      const views = this.#news();
      await this.#ask(views ? { ...ask, views } : ask).then(resolve, reject);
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
    if (this.#gone) return;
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
    for (const id of [...this.#exports.keys()]) this.#heard({ id, failed: why });
  }
}
