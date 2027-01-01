import type { Args } from "@kopfkino/api";
import type { Found, Job, Refused } from "./messages.ts";

/** What does a job, one piece after another. */
export type Work = {
  /**
   * Goes on until about this moment, or for one piece that cannot be divided. Whatever it waits
   * for, it does not keep the engine from anybody. `rested` is whether something else went first
   * since the last time.
   */
  step(until: number, rested: boolean): Promise<"more" | "done">;
  /** Lets go of all that it holds. This can come at any time, also in the middle of a step. */
  free(): void;
};

/** What a work says about itself. */
export type Says = {
  done: (count: number, total: number) => void;
  /**
   * The file that came out of it, unless that is somewhere already, and what is in there. `lacks`
   * is whether something is not in there that should be.
   */
  made: (what: string, file: Blob | undefined, lacks: boolean) => void;
  /** What was found out, when there is no file. */
  found: (is: Found) => void;
};

/** How long the rest takes, going by the last pieces: the `Pace` of the engine. */
export type Pace = {
  took(ms: number): void;
  left(pieces: number): number | undefined;
  free(): void;
};

type How = {
  /** Hears all jobs in their order. One that ended is among them just once. */
  tell: (jobs: Job[]) => void;
  made: (id: string, file: Blob) => void;
  /** Whether the engine broke down. Then nothing goes on, and that is said in another way. */
  broke: (error: unknown) => boolean;
  pace: () => Pace;
};

type Row = {
  job: Job;
  work: Work;
  pace: Pace;
  /** How long it had its turn since the last piece was done, and since when it has it now. */
  took: number;
  since: number | undefined;
  rested: boolean;
  held: boolean;
};

/** What the commands for jobs do here. The page does the others. */
export type JobAsk =
  | { name: "job.pause" | "job.resume" | "job.cancel"; args: Args["job.pause"] }
  | { name: "job.reorder"; args: Args["job.reorder"] };

/** So many milliseconds a job goes on before it looks whether somebody wants something else. */
const PIECE = 5;
/** Only numbers that changed are told so many milliseconds later. */
const SOON = 100;

/**
 * The row of everything that takes long. One job runs at a time, in small pieces. Before every
 * piece all that has arrived goes first, and nothing goes on while a film plays or no card is there.
 */
export class Jobs {
  #how: How;
  #rows: Row[] = [];
  #busy = false;
  #waits: string | undefined;
  #going = false;
  #timer: ReturnType<typeof setTimeout> | undefined;
  /** A message to itself comes after those that are there already. */
  #channel = new MessageChannel();

  constructor(how: How) {
    this.#how = how;
  }

  /** Whether somebody waits for an answer. */
  set busy(busy: boolean) {
    this.#busy = busy;
    if (!busy) this.#go();
  }

  /** Why nothing goes on right now, when that is so. */
  set waits(why: string | undefined) {
    if (why === this.#waits) return;
    this.#waits = why;
    this.#changed();
  }

  /** Puts a job to the end of the row, or before all others. */
  add(
    { id, kind, title, total }: Pick<Job, "id" | "kind" | "title" | "total">,
    make: (says: Says) => Work,
    first = false,
  ): void {
    const job: Job = { id, kind, title, total, done: 0, state: "waiting", canCancel: true };
    const says: Says = {
      done: (done, total) => this.#done(row, done, total),
      made: (what, file, lacks) => {
        if (!this.#rows.includes(row)) return;
        job.made = what;
        if (lacks) job.lacks = true;
        if (file) this.#how.made(id, file);
      },
      found: (is) => {
        job.found = is;
      },
    };
    const its = { pace: this.#how.pace(), took: 0, since: undefined, rested: false, held: false };
    const row: Row = { job, work: make(says), ...its };
    if (first) this.#rows.unshift(row);
    else this.#rows.push(row);
    this.#changed();
  }

  /** Whether none of them goes on, for whoever only does something when nobody else does. */
  get rests(): boolean {
    return !this.#can();
  }

  /** Whether it did not end yet. */
  has(id: string): boolean {
    return this.#find(id) !== undefined;
  }

  /** Keeps this one from going on until it is told otherwise. The others go on. */
  hold(id: string, held: boolean): void {
    const row = this.#find(id);
    if (!row || row.held === held) return;
    row.held = held;
    this.#changed();
  }

  /** Says why it cannot be done, when it cannot. */
  do({ name, args }: JobAsk): Refused | undefined {
    const row = this.#find(args.job);
    if (!row) return unknown(args.job);
    if (name === "job.cancel") this.drop(args.job);
    if (name === "job.pause") row.job.state = "paused";
    if (name === "job.resume" && row.job.state === "paused") row.job.state = "waiting";
    if (name === "job.reorder") {
      const before = args.before ?? undefined;
      const other = before === undefined ? undefined : this.#find(before);
      if (before !== undefined && !other) return unknown(before);
      if (other === row) return;
      this.#rows.splice(this.#rows.indexOf(row), 1);
      this.#rows.splice(other ? this.#rows.indexOf(other) : this.#rows.length, 0, row);
    }
    this.#changed();
  }

  /** Nothing is left of it, and nothing more is heard. */
  drop(id: string): void {
    const row = this.#find(id);
    if (!row) return;
    this.#leave(row);
    this.#changed();
  }

  #find(id: string): Row | undefined {
    return this.#rows.find(({ job }) => job.id === id);
  }

  #leave(row: Row): void {
    this.#rows.splice(this.#rows.indexOf(row), 1);
    row.work.free();
    row.pace.free();
  }

  /** The one whose turn it is, when nothing else goes first. */
  #first(): Row | undefined {
    return this.#rows.find(({ job, held }) => job.state !== "paused" && !held);
  }

  /** Something other than a number is new. */
  #changed(ended: Job[] = []): void {
    const [first, now] = [this.#first(), performance.now()];
    for (const row of this.#rows) {
      const { job, since } = row;
      const runs = row === first && !this.#waits;
      if (runs) row.since ??= now;
      else if (since !== undefined) {
        // What somebody else needed does not count for how fast it is.
        Object.assign(row, { took: row.took + now - since, since: undefined, rested: true });
      }
      delete job.why;
      if (job.state === "paused") continue;
      job.state = runs ? "running" : "waiting";
      if (row === first && this.#waits) job.why = this.#waits;
    }
    this.#tell(ended);
    this.#go();
  }

  #tell(ended: Job[] = []): void {
    clearTimeout(this.#timer);
    this.#timer = undefined;
    this.#how.tell([...this.#rows.map(({ job }) => job), ...ended]);
  }

  #done(row: Row, done: number, total: number): void {
    if (!this.#rows.includes(row)) return;
    const { job, pace } = row;
    const pieces = done - job.done;
    if (pieces > 0) {
      const now = performance.now();
      const took = row.took + (row.since === undefined ? 0 : now - row.since);
      for (let n = 0; n < pieces; n++) pace.took(took / pieces);
      row.took = 0;
      if (row.since !== undefined) row.since = now;
    }
    Object.assign(job, { done, total });
    const left = pace.left(total - done);
    if (left !== undefined) job.left = left;
    this.#timer ??= setTimeout(() => this.#tell(), SOON);
  }

  /** Does piece after piece, as long as there are any and nothing else goes first. */
  async #go(): Promise<void> {
    if (this.#going) return;
    this.#going = true;
    while (this.#can()) {
      await this.#breathe();
      const row = this.#can();
      if (!row) break;
      const { rested } = row;
      row.rested = false;
      try {
        const said = await row.work.step(performance.now() + PIECE, rested);
        if (said === "done") this.#end(row, "done");
      } catch (error) {
        if (this.#how.broke(error)) return;
        this.#end(row, "failed", error instanceof Error ? error.message : String(error));
      }
    }
    this.#going = false;
  }

  #can(): Row | undefined {
    return this.#busy || this.#waits ? undefined : this.#first();
  }

  #end(row: Row, state: "done" | "failed", why?: string): void {
    if (!this.#rows.includes(row)) return;
    this.#leave(row);
    const { left: _, why: __, ...job } = row.job;
    const ended: Job = { ...job, state, canCancel: false };
    if (why !== undefined) ended.why = why;
    // Nobody wants to read about every little picture.
    this.#changed(job.kind === "small" && state === "done" ? [] : [ended]);
  }

  /** Lets everything in that has arrived by now. */
  #breathe(): Promise<void> {
    const { port1, port2 } = this.#channel;
    return new Promise((go) => {
      port1.onmessage = () => go();
      port2.postMessage(0);
    });
  }
}

export const unknown = (id: string): Refused => ({
  refused: { code: "unknownId", say: `"${id}" is not here` },
});
