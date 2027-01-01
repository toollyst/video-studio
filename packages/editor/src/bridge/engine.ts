import { EMPTY } from "./empty.ts";
import { newId } from "./id.ts";
import { type JobArgs, JobList, type JobName } from "./job-list.ts";
import { Past } from "./keep/past.ts";
import type { Store } from "./keep/store.ts";
import { Device } from "./media/device.ts";
import { Reader } from "./media/pictures.ts";
import { type Small, SmallPictures } from "./media/small-pictures.ts";
import type {
  Alone,
  Answer,
  Answers,
  Ask,
  CardIs,
  Command,
  Done,
  Draws,
  Export,
  FilmLook,
  FilmView,
  InTheWay,
  LastOne,
  Look,
  Lost,
  News,
  Outline,
  Packed,
  Part,
  Picture,
  Played,
  PlayState,
  ProjectFile,
  Refused,
  SceneView,
  Size,
  SmallOf,
  Usual,
  View,
  ViewChange,
  Views,
} from "./messages.ts";
import { apply } from "./outline.ts";
import { Parts, UNFETCHED } from "./parts.ts";
import { Answered, Together, Value, type Watched } from "./watch.ts";

type Said = Extract<Answer, { ok: true }>;
type Waiting = { resolve: (said: Said) => void; reject: (error: Error) => void };
/** `leave` tells that a newer picture took its place. */
type Next = {
  ask: Picture;
  resolve: (value: string) => void;
  reject: (error: Error) => void;
  leave: () => void;
};

/** What a picture is that was added, see `picture_file` in the engine. */
export type PictureFile = {
  asset: string;
  name: string;
  width: number;
  height: number;
  bits: number;
  space: string;
  guessed: boolean;
};

/**
 * What a sound is that was added, see `sound_file` in the engine. `length` is in flicks, and so is
 * `silence`: how long nobody hears anything at its beginning. `bits` is 0 when nobody knows that.
 */
export type SoundFile = {
  asset: string;
  name: string;
  format: string;
  length: number;
  silence: number;
  rate: number;
  channels: number;
  bits: number;
  float: boolean;
};

/** How long nobody does anything until what is on screen gets better, in milliseconds. */
const REST = 200;

const ACCEPT = {
  picture: ".png,.jpg,.jpeg,.webp,.hdr,.exr",
  sound: ".wav,.wave,.flac,.mp3,.m4a,.aac,.ogg,.oga,.opus",
};

/** Asks for files with one of these ends. Gives none when nobody chose any. */
export async function chooseFiles(accept: string, multiple = true): Promise<File[]> {
  const input = document.createElement("input");
  Object.assign(input, { type: "file", accept, multiple, hidden: true });
  // A browser forgets one that is in no page while somebody still looks for a file.
  document.body.append(input);
  try {
    return await new Promise((chosen) => {
      input.onchange = () => chosen([...(input.files ?? [])]);
      input.oncancel = () => chosen([]);
      input.click();
    });
  } finally {
    input.remove();
  }
}

/** Asks for the file of one of these. Gives nothing when nobody chose one. */
export const chooseFile = async (of: keyof typeof ACCEPT): Promise<File | undefined> =>
  (await chooseFiles(ACCEPT[of], false))[0];

/** What has no size is folded away. */
const sized = (size: Size): ViewChange =>
  size.every((side) => side > 0) ? { size } : { hidden: true };

/** There is no graphics card, or the browser does not give one now. */
export class NoCard extends Error {}

type PlayName = "play.stop" | "play.shuttle" | "play.setRange" | "play.loop";

/** The part of a `Worker` that is needed here, so that tests can stand in for it. */
export type Line = Pick<Worker, "postMessage" | "terminate"> & {
  onmessage: ((event: MessageEvent<Answer | Lost | Played | News>) => void) | null;
  onerror: ((event: ErrorEvent) => void) | null;
};

/** For some of them the engine draws something that nobody sees. */
const askOf = (name: string) =>
  /^(view\.inBox|view\.meter|shot\.seen)$/.test(name) ? "askDrawn" : "ask";

/**
 * The engine as the editor sees it. It runs in a worker, so a heavy picture never makes a
 * button wait. Nothing outside this folder knows how the two talk.
 */
/** What somebody gave of all that the engine takes where nobody says anything. */
type Taken = {
  new: object;
  marks: object;
  worlds: object;
  work: { quiet: number };
  quality: { film: string; films: Record<string, object> };
};
const usualOf = (taken: Taken): Usual => ({
  usual: JSON.stringify(taken.new),
  marks: JSON.stringify(taken.marks),
  worlds: JSON.stringify(taken.worlds),
  work: JSON.stringify(taken.work),
  files: JSON.stringify(taken.quality.films[taken.quality.film]),
});

export class Engine {
  /** Called when the engine stops by itself and has to be started again. */
  onlost: (why: string) => void = () => {};
  /** Called with every new frame of a film that plays, and whenever how it plays changes. */
  onplay: (now: PlayState & Partial<Played>) => void = () => {};

  /** What another engine has to be given to get to the same project, when it is saved nowhere. */
  readonly past = new Past();
  /** What could not be done again, when this one was given the past of another. */
  missed = "";
  /** Whether there was nothing to go on with, so that a new project began. */
  fresh = false;

  #line: Line;
  #store: Store | undefined;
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
  #playing = false;
  /** What makes a picture that stays better, and how long that waits. */
  #better: ReturnType<typeof setTimeout> | undefined;
  #rest = REST;
  /** How loud a sound is at most that nobody hears, in dB below the loudest there is. */
  #quiet = 0;
  #views = new Value<Views | undefined>(undefined);
  #card = new Value<CardIs | undefined>(undefined);
  #cards = new Value(0);
  #history = new Value({ undo: false, redo: false });
  #outline = new Value<Outline | undefined>(undefined);
  #answers = new Map<string, Answered>();
  #together = new Together();
  /** Everything that takes long, also what another engine was asked for. */
  readonly jobs: JobList;
  #loseJobs: (why: string) => void;
  /** What is only fetched when it is needed. It outlives the engine too. */
  readonly parts: Parts;
  #leaveParts: () => void;
  /** The sound device by which a film plays. */
  readonly device = new Device((says, transfer) => this.#line.postMessage(says, transfer ?? []));
  #small = new SmallPictures((all) => this.#ask({ do: "wantSmall", all }));

  constructor(line: Line, store?: Store, jobs = new JobList(), parts = new Parts()) {
    this.#line = line;
    this.jobs = jobs;
    this.#loseJobs = jobs.use((ask) => this.#ask(ask));
    this.#store = store;
    this.parts = parts;
    this.#leaveParts = parts.subscribe(() => this.#tellPart());
    line.onmessage = ({ data }) => {
      if ("broken" in data) return this.#lose(`the engine stopped: ${data.broken}`);
      if ("at" in data) return this.#played(data);
      if ("jobs" in data) return jobs.heard(data.jobs);
      if ("made" in data) return jobs.made(data.made.id, data.made.file);
      if ("small" in data) return this.#drawn(data.small);
      if ("cardIs" in data) return this.#cardIs(data.cardIs);
      if ("written" in data) return void this.#askFormats();
      if ("needs" in data) {
        if (data.needs === "speaker") return this.device.connect();
        if (parts.value.state === "here") return this.#tellPart();
        // Whether it comes is heard in another way.
        return void parts.get().catch(() => {});
      }
      if ("opened" in data) {
        this.past.opened([]);
        return void this.#saved(data.opened).catch(() => {});
      }
      if ("again" in data) {
        if (parts.value.state === "here") jobs.forget(UNFETCHED);
        this.#askAgain();
        return this.#showAgain();
      }
      const waiting = this.#waiting.shift();
      if (!data.ok) return waiting?.reject(new (data.card ? NoCard : Error)(data.why));
      if (data.views) this.#shown(data.views);
      if (data.sent !== undefined) store?.sent(data.sent);
      waiting?.resolve(data);
    };
    line.onerror = (event) => this.#lose(event.message || "the engine stopped");
  }

  /**
   * Starts an engine. What it does goes to `store`, and nothing is on screen yet. What takes
   * long is in `jobs`. Without a graphics card this throws `NoCard`.
   */
  static async start(store: Store, taken: Taken, jobs?: JobList, parts?: Parts): Promise<Engine> {
    const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
    const engine = new Engine(worker, store, jobs, parts);
    engine.#quiet = taken.work.quiet;
    const { port, lock } = store.connect();
    const usual = usualOf(taken);
    const alone = () => worker.postMessage({ do: "alone" } satisfies Alone);
    store.ongone = alone;
    let said: string;
    try {
      const started = engine.#ask({ do: "start", saver: port, lock, usual }, [port]);
      if (store.isGone) alone();
      said = await started;
    } catch (error) {
      engine.close();
      throw error;
    }
    // A worker can be gone without a word. Then this gets what it held.
    const lose = () => engine.#lose("the engine stopped");
    if (said === "held") navigator.locks.request(lock, lose).catch(() => {});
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
      this.fresh = last.fresh;
      await this.#saved(last.outline);
      if (!this.#store?.saving.value?.exported) await this.#store?.wasKept();
      return last.why;
    }
    this.fresh = !past?.isOpen;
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
   * Makes the files of a new project with these commands. `given` is what they ask for. The open
   * project stays as it is.
   */
  async create(commands: string, name: string, given: unknown): Promise<ProjectFile[]> {
    const how = JSON.stringify(given ?? {});
    return this.#files({ do: "create", name, seed: newId("sd"), commands, given: how });
  }

  /** What commands take from now on where they say nothing. Gives what is wrong with it. */
  async setUsual(taken: Taken): Promise<string> {
    const wrong = await this.#ask({ do: "setUsual", usual: usualOf(taken) });
    if (!wrong) this.#quiet = taken.work.quiet;
    return wrong;
  }

  /** The files of the open project. What is being dragged is where it was. */
  async files(): Promise<ProjectFile[]> {
    return this.#files({ do: "files" });
  }

  /** What `files` gave last is in a file outside of the browser now. */
  async exported(): Promise<void> {
    await this.#ask({ do: "exported" });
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
   * When it is the `example`, that can be a copy that was opened before and never changed.
   */
  async open(
    files: ProjectFile[],
    lose = false,
    assets: Packed[] = [],
    example = false,
  ): Promise<Outline | InTheWay> {
    const ask: Ask = { do: "open", files, lose, assets, example };
    const said: Outline | InTheWay = JSON.parse(await this.#ask(ask));
    if (typeof said === "string") return said;
    this.past.opened(this.#keeps ? [] : files);
    this.#opened(said, { undo: false, redo: false });
    return said;
  }

  /**
   * The same for a project that is in the browser, with all that was done to it. Gives nothing
   * when it is not there, and changes nothing when it is `here` already.
   */
  async openEarlier(project: string, lose: boolean): Promise<Outline | InTheWay | "here" | null> {
    const said = JSON.parse(await this.#ask({ do: "openEarlier", project, lose }));
    if (!said || typeof said === "string") return said;
    this.past.opened([]);
    await this.#saved(said);
    if (!this.#store?.saving.value?.exported) await this.#store?.wasKept();
    return said;
  }

  /**
   * The same for a folder that everything is saved in from now on. When no project is there,
   * the open one goes there, and a new one begins when that is saved in a folder already. With
   * `again` it fails instead: somebody wants what was there.
   */
  async openToSave(
    folder: FileSystemDirectoryHandle,
    lose = false,
    again = false,
  ): Promise<Outline | InTheWay> {
    const said = JSON.parse(await this.#ask({ do: "openToSave", folder, lose, again }));
    if (typeof said === "string") return said as InTheWay;
    this.past.opened([]);
    await this.#saved(said);
    return said;
  }

  /** Saves the open project in the browser from now on, with all that was done to it. */
  async keepInBrowser(): Promise<Outline | Refused> {
    const said: Outline | Refused = JSON.parse(await this.#ask({ do: "keepInBrowser" }));
    if ("refused" in said) return said;
    this.past.opened([]);
    await this.#saved(said);
    return said;
  }

  /**
   * Keeps a picture with the project and says what it is: `picture_file` in the engine. Nothing
   * has it on it yet. Fails when it cannot be used.
   */
  addPicture(file: File): Promise<PictureFile | Refused> {
    return this.#bring(file, "picture");
  }

  /** The same for a sound: `sound_file` in the engine. Nobody hears it yet. */
  addSound(file: File): Promise<SoundFile | Refused> {
    return this.#bring(file, "sound");
  }

  async #bring<T extends { asset: string }>(
    file: File,
    of: "picture" | "sound",
  ): Promise<T | Refused> {
    const reader = new Reader(this.parts.get());
    try {
      const said = await reader.ask({ file, name: file.name, of, quiet: this.#quiet });
      if (!("answer" in said)) throw new Error("it could not be read");
      const is: T = JSON.parse(said.answer);
      const ask: Ask = { do: "keep", asset: is.asset, path: said.path, bytes: file };
      const refused = await this.#ask(ask);
      return refused ? JSON.parse(refused) : is;
    } finally {
      reader.close();
    }
  }

  /** What was done to it before can still be taken back. */
  async #saved(outline: Outline): Promise<void> {
    // At once, because a command that is answered before the list changes this one already.
    this.#opened(outline, { undo: false, redo: false });
    const { at, steps } = await this.ask("history.list", { last: 200 });
    this.#history.value = { undo: at > 0, redo: steps.some(({ done }) => !done) };
  }

  #opened(outline: Outline, history: { undo: boolean; redo: boolean }): void {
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
    const { changed, undo, redo, problems } = said;
    const outline = this.#outline.value;
    if (outline && (changed.length > 0 || outline.problems !== problems)) {
      this.#outline.value = { ...apply(outline, changed), problems };
    }
    const { value } = this.#history;
    if (value.undo !== undo || value.redo !== redo) this.#history.value = { undo, redo };
    // While a hand moves, the outline is all that follows it.
    const moving = name === "drag.begin" || name === "drag.update";
    // What no list has can be another one too, so also when `changed` is empty.
    if (!moving) this.#askAgain();
    return said;
  }

  /** Files that were older are not any more when they were written. */
  async #askFormats(): Promise<void> {
    if (!this.#outline.value?.raised.length) return;
    const { raised } = await this.ask("project.outline");
    if (this.#outline.value) this.#outline.value = { ...this.#outline.value, raised };
  }

  /** Another one after everything that can have changed the project. */
  readonly changes = new Value(0);

  #askAgain(): void {
    this.changes.value++;
    for (const answer of this.#answers.values()) answer.askAgain();
    this.#small.askAgain();
  }

  /**
   * The small picture of a shot or an entity. It is drawn when somebody hears it and nothing else
   * is asked for, and again when it looks different.
   */
  smallPicture(of: SmallOf): Watched<Small | undefined> {
    return this.#small.watch(of);
  }

  /** Says that a part came, or that it did not. */
  #tellPart(): void {
    const is = this.parts.value;
    if (is.state === "here") {
      // This engine may not know what an earlier one could not read.
      this.jobs.forget(UNFETCHED);
      this.#line.postMessage({ do: "part", module: is.module } satisfies Part);
    }
    if (is.state === "failed") this.#line.postMessage({ do: "part", why: is.why } satisfies Part);
  }

  #drawn({ of, picture }: Extract<News, { small: object }>["small"]): void {
    this.#small.heard(of, picture);
  }

  #played(now: PlayState & Partial<Played>): void {
    this.#playing = now.playing;
    if (now.playing) this.device.begin();
    else this.device.stop();
    if (now.views) this.#shown(now.views);
    this.onplay(now);
  }

  /** Plays a film, goes to a moment of it, in flicks, or stops it. Nothing in it changes. */
  async play(name: "play.toggle", args: { film: string }): Promise<PlayState | Refused>;
  async play(name: "play.seek", args: { film: string; t: number }): Promise<PlayState | Refused>;
  async play(name: PlayName, args?: object): Promise<PlayState | Refused>;
  async play(name: string, args?: object): Promise<PlayState | Refused> {
    const command = JSON.stringify({ name, args });
    // Now, because browsers only allow it to whoever just pressed something.
    const begins = name === "play.toggle" || name === "play.shuttle";
    if (begins) this.device.begin();
    const said: PlayState | Refused = JSON.parse(await this.#ask({ do: "play", command }));
    if ("at" in said) this.#played(said);
    else if (begins) this.device.stop();
    return said;
  }

  /** Says how much is done for small pictures from now on. */
  async drawSmall(draws: Draws): Promise<void> {
    await this.#ask({ do: "drawSmall", draws });
  }

  /** Puts a film as it is now into the row of jobs, or says why not. */
  async export(ask: Export, id?: string): Promise<Refused | undefined> {
    return this.jobs.add(ask, this.#name, id);
  }

  /** Does something with a job, or says why not. */
  async job(name: JobName, args: JobArgs): Promise<Refused | undefined> {
    return this.jobs.do(name, args, this.#name);
  }

  get #name(): string {
    return this.#outline.value?.name || "project";
  }

  /** Answers a question about the open project, or says why it cannot. Nothing changes. */
  async ask<Name extends keyof Answers>(name: Name, args?: object): Promise<Answers[Name]> {
    const question = JSON.stringify({ name, args });
    const said = JSON.parse(await this.#ask({ do: askOf(name), question }));
    // The engine says only once which views are gone.
    if (name === "engine.views" && !("refused" in said)) this.#shown(said);
    return said;
  }

  /** The answer to a question, always as it is now. The same question gives the same object. */
  watch<Name extends keyof Answers>(name: Name, args?: object): Watched<Answers[Name] | undefined> {
    // It can be long, so it is kept up to date here with what every command says it changed.
    if (name === "project.outline") return this.#outline as Watched<Answers[Name] | undefined>;
    const question = JSON.stringify({ name, args });
    let answer = this.#answers.get(question);
    if (!answer) {
      answer = new Answered(() => this.#ask({ do: askOf(name), question }), this.#together);
      this.#answers.set(question, answer);
    }
    return answer as Watched<Answers[Name] | undefined>;
  }

  /** Whether there is something to undo and redo. */
  get history(): Watched<{ undo: boolean; redo: boolean }> {
    return this.#history;
  }

  /** How the graphics card is, when it was gone already. */
  get card(): Watched<CardIs | undefined> {
    return this.#card;
  }

  /** Goes up with every graphics card. Then every view needs a new canvas. */
  get cards(): Watched<number> {
    return this.#cards;
  }

  #cardIs(now: CardIs): void {
    this.#card.value = now;
    if (!("back" in now)) return;
    for (const id of [...this.#there, ...this.#coming]) this.#forget(id);
    this.#cards.value++;
  }

  /** What is on screen: how big every view is, and which moment it shows. */
  get views(): Watched<Views | undefined> {
    return this.#views;
  }

  #shown(views: Views): void {
    clearTimeout(this.#better);
    for (const id of views.gone) this.#forget(id);
    this.#views.value = views;
    // Some shaders are not ready. The same moment is another picture when they are.
    if (views.waiting > 0) setTimeout(() => this.#showAgain(), 50);
    else if (views.better > 0) this.#better = setTimeout(() => this.#showBetter(), this.#rest);
    this.#rest = REST;
  }

  /** What stays gets better, one picture after the other, until somebody wants another one. */
  #showBetter(): void {
    if (!this.#last || this.#showing || this.#due || this.#playing || this.#gone) return;
    // When this fails the engine is gone, or the next picture says what is wrong.
    this.#send({ ...this.#last, better: true }).catch(() => {});
    // The one after it does not have to wait: nobody did anything in between.
    this.#rest = 0;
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
      quality: { points: 1, samples: 1, ways: 0, pictures: 1 },
      hidden: false,
      stripes: false,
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
  }

  /** Whether the browser can keep projects. */
  get keeps(): boolean {
    return this.#keeps;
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
    this.device.close();
    this.#leaveParts();
    const next = this.#next;
    this.#next = undefined;
    for (const waiting of this.#waiting.splice(0)) waiting.reject(new Error(why));
    next?.reject(new Error(why));
    this.#loseJobs(why);
  }
}
