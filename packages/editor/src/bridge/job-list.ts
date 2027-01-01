import type { Args } from "@kopfkino/api";
import { newId } from "./id.ts";
import { type JobAsk, unknown } from "./jobs.ts";
import type { Ask, Export, Job, Refused } from "./messages.ts";
import { Value } from "./watch.ts";

/** The names of what can be done with a job. */
export type JobName = JobAsk["name"] | "job.retry";
export type JobArgs = Args["job.reorder"] & Args["job.retry"];
/** How to ask the engine. It answers with nothing, or with why it refuses. */
type Tell = (ask: Extract<Ask, { do: "addJob" | "job" }>) => Promise<string>;

/** What the name of the file ends with. */
const ENDS = {
  ...{ video: ".mp4", pictures: "-pictures.zip" },
  ...{ photo: ".png", look: ".png", measure: "" },
  ...{ sound: ".wav", flac: ".flac", listen: "-listen.wav" },
};
/** So many that ended are still there. */
const KEPT = 20;

const isOver = ({ state }: Job) => state === "done" || state === "failed";
/** Whether what is made is only for the page. */
const staysHere = (of: Export | undefined) => of?.as === "listen" || of?.as === "look";
const no = (say: string): Refused => ({ refused: { code: "badValue", say } });

/**
 * All jobs as the page sees them: first those in the row, and then those that ended, the newest
 * first. It outlives every engine, so what was asked of one that stopped can be asked of the next.
 */
export class JobList extends Value<Job[]> {
  /** Hears of a file that was given to somebody and lacks something. */
  onlack: (say: string) => void = () => {};
  #save: (file: Blob, name: string) => void;
  #tell: Tell = () => Promise.reject(new Error("the engine has not started"));
  /** How they were asked for, and what the file is called. */
  #asked = new Map<string, { of: Export; name: string }>();
  #files = new Map<string, { url: string; name: string }>();
  #cancelled = new Set<string>();

  /** `save` gives a file to whoever sits there. */
  constructor(save: (file: Blob, name: string) => void = () => {}) {
    super([]);
    this.#save = save;
  }

  /**
   * From here on this is the engine that does them. Gives what has to be called when it is gone,
   * which does nothing any more once there is another one.
   */
  use(tell: Tell): (why: string) => void {
    this.#tell = tell;
    return (why) => {
      if (this.#tell === tell) this.#lost(why);
    };
  }

  /** Puts a film as it is now to the end of the row. `project` is what it is called now. */
  async add(of: Export, project: string, id = newId("jb")): Promise<Refused | undefined> {
    const isJpg = "kind" in of && of.as === "photo" && of.kind?.quality !== undefined;
    const end = isJpg ? ".jpg" : "folder" in of && of.folder ? "-pictures" : ENDS[of.as];
    const name = `${[project, of.called].filter(Boolean).join(" ")}${end}`;
    const now = new Date();
    const time = [now.getHours(), now.getMinutes()].map((part) => `${part}`.padStart(2, "0"));
    this.#asked.set(id, { of, name });
    const title = `${of.as === "measure" ? "How long it takes: " : ""}${name}, as of ${time.join(":")}`;
    const refused = await this.#ask({ do: "addJob", id, title, ...of });
    if (refused) this.#asked.delete(id);
    return refused;
  }

  async do(name: JobName, args: JobArgs, project = ""): Promise<Refused | undefined> {
    const { job: id, before, as } = args;
    for (const one of [id, before ?? id]) {
      const job = this.#find(one);
      if (!job) return unknown(one);
      if (name !== "job.retry" && isOver(job)) return no("this job has ended");
    }
    if (name === "job.retry") {
      const of = this.asked(id);
      if (this.#find(id)?.state !== "failed") return no("this job has not failed");
      if (!of) return no("this is done again by itself after the next change");
      const again = "width" in of ? { ...of, as: as ?? of.as } : of;
      const refused = await this.add(again, project);
      if (!refused) this.#keep(this.value.filter((job) => job.id !== id));
      return refused;
    }
    if (name === "job.cancel") {
      // A file that is on its way already is not wanted any more either.
      this.#cancelled.add(id);
      this.#keep(this.value.filter((job) => job.id !== id));
    }
    const refused = await this.#ask({ do: "job", ask: { name, args } });
    // It just ended by itself.
    return name === "job.cancel" ? undefined : refused;
  }

  /** Waits until this one is over. Gives nothing when somebody cancelled it. */
  ended(id: string): Promise<Job | undefined> {
    return new Promise((then) => {
      const look = () => {
        const job = this.#find(id);
        if (job && !isOver(job)) return;
        stop();
        then(job);
      };
      const stop = this.subscribe(look);
      look();
    });
  }

  /** What was asked for, unless it is a job that comes by itself. */
  asked(id: string): Export | undefined {
    return this.#asked.get(id)?.of;
  }

  /** The file that a job made. */
  file(id: string): { url: string; name: string } | undefined {
    return this.#files.get(id);
  }

  /** What the engine says about its row. */
  heard(jobs: Job[]): void {
    const all = jobs.filter(({ id }) => !this.#cancelled.has(id));
    const ended = [...all.filter(isOver), ...this.value.filter(isOver)];
    for (const { id, lacks, made } of all.filter(isOver)) {
      const { name, of } = this.#asked.get(id) ?? {};
      // Whoever only listens or looks sees it there.
      if (lacks && !staysHere(of)) this.onlack(`Not everything is in ${name}: ${made}`);
    }
    this.#keep([...all.filter((job) => !isOver(job)), ...ended]);
  }

  /** Those that came by themselves and failed for this are done again, so it is not true now. */
  forget(why: string): void {
    const isOld = (job: Job) =>
      job.state === "failed" && !this.#asked.has(job.id) && job.why?.startsWith(why);
    if (this.value.some(isOld)) this.#keep(this.value.filter((job) => !isOld(job)));
  }

  made(id: string, file: Blob): void {
    const { name, of } = this.#asked.get(id) ?? {};
    if (!name || this.#cancelled.has(id)) return;
    this.#files.set(id, { url: URL.createObjectURL(file), name });
    if (!staysHere(of)) this.#save(file, name);
  }

  /** The engine is gone. Small pictures are asked for again anyway. */
  #lost(why: string): void {
    this.#tell = () => Promise.reject(new Error(why));
    const all = this.value.filter((job) => isOver(job) || job.kind !== "small");
    const failed = { state: "failed", why, canCancel: false } as const;
    this.#keep(all.map((job) => (isOver(job) ? job : { ...job, ...failed })));
  }

  #find(id: string): Job | undefined {
    return this.value.find((job) => job.id === id);
  }

  #keep(jobs: Job[]): void {
    const old = jobs.filter(isOver).slice(KEPT);
    this.value = jobs.filter((job) => !old.includes(job));
    for (const { id } of old) {
      const file = this.#files.get(id);
      if (file) URL.revokeObjectURL(file.url);
      this.#files.delete(id);
      this.#asked.delete(id);
    }
  }

  async #ask(ask: Parameters<Tell>[0]): Promise<Refused | undefined> {
    try {
      const said = await this.#tell(ask);
      return said ? JSON.parse(said) : undefined;
    } catch (error) {
      return no(error instanceof Error ? error.message : String(error));
    }
  }
}
