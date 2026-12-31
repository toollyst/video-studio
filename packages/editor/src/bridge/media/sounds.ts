// All sounds of a film as one file. The engine says once what is heard when. Then a worker of its
// own mixes them, so that nobody waits for it.
import type { Says, Work } from "../jobs.ts";
import type { Into, Mixed, Reader } from "./pictures.ts";

/** What the engine says is heard, and the files for that by their hashes. */
export type SoundsOf = {
  list: Uint8Array<ArrayBuffer>;
  files: Map<string, Promise<Blob | undefined>>;
};

type Mixer = Pick<Reader, "ask" | "close">;

/** Mixes the sounds of a film, ten seconds after ten seconds. */
export class Mixing {
  #of: SoundsOf;
  #into: Into;
  #reader: Mixer;
  /** What the next piece needs. */
  #last: Mixed | undefined;

  constructor(of: SoundsOf, reader: Mixer, into: Into) {
    [this.#of, this.#reader, this.#into] = [of, reader, into];
  }

  /** How many pieces are left, and after the last one what is in them. Nobody knows at first. */
  get last(): Mixed | undefined {
    return this.#last;
  }

  async next(): Promise<Mixed> {
    const said = await this.#reader.ask(await this.#asks());
    if (!("piece" in said)) throw new Error("the sounds could not be mixed");
    this.#last = said;
    return said;
  }

  close(): void {
    this.#reader.close();
  }

  async #asks() {
    const { list, files } = this.#of;
    if (!this.#last) return { list, into: this.#into };
    const { needed } = this.#last;
    const give = needed.map(async (hash): Promise<[string, Blob | undefined]> => {
      return [hash, await files.get(hash)];
    });
    return { give: await Promise.all(give) };
  }
}

/** Makes a file with nothing but sounds. */
export class SoundWork implements Work {
  #says: Says;
  #type: string;
  #open: () => Mixing;
  #mixing: Mixing | undefined;
  #parts: Blob[] = [];
  #total = 0;
  #freed = false;

  constructor(of: SoundsOf, says: Says, into: ".wav" | ".flac", read: () => Mixer) {
    this.#says = says;
    this.#type = into === ".wav" ? "audio/wav" : "audio/flac";
    this.#open = () => new Mixing(of, read(), into);
  }

  async step(): Promise<"more" | "done"> {
    const isFirst = !this.#mixing;
    this.#mixing ??= this.#open();
    const { piece, left, said, head, whole } = await this.#mixing.next();
    if (this.#freed) return "done";
    // The browser can put this on the disk.
    this.#parts.push(new Blob([piece]));
    if (isFirst) this.#total = left;
    this.#says.done(this.#total - left, this.#total);
    if (left > 0) return "more";
    const parts = head ? [head, ...this.#parts] : this.#parts;
    this.#says.made(said, new Blob(parts, { type: this.#type }), whole === false);
    return "done";
  }

  free(): void {
    this.#freed = true;
    this.#parts = [];
    this.#mixing?.close();
  }
}
