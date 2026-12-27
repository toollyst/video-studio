// All sounds of a film as one file. The engine says once what is heard when. Then a worker of its
// own mixes them, so that nobody waits for it.
import type { Says, Work } from "./jobs.ts";
import type { Mixed, Reader } from "./pictures.ts";

/** What the engine says is heard, and the files for that by their hashes. */
export type SoundsOf = {
  list: Uint8Array<ArrayBuffer>;
  files: Map<string, Promise<Blob | undefined>>;
};

/** Makes a WAV file, ten seconds after ten seconds. */
export class SoundWork implements Work {
  #of: SoundsOf;
  #says: Says;
  #read: () => Pick<Reader, "ask" | "close">;
  #reader: Pick<Reader, "ask" | "close"> | undefined;
  /** What the next piece needs. */
  #next: Mixed | undefined;
  #parts: Blob[] = [];
  #total = 0;
  #freed = false;

  constructor(of: SoundsOf, says: Says, read: () => Pick<Reader, "ask" | "close">) {
    [this.#of, this.#says, this.#read] = [of, says, read];
  }

  async step(): Promise<"more" | "done"> {
    this.#reader ??= this.#read();
    const said = await this.#reader.ask(await this.#asks());
    if (this.#freed) return "done";
    if (!("piece" in said)) throw new Error("the sounds could not be mixed");
    // The browser can put this on the disk.
    this.#parts.push(new Blob([said.piece]));
    if (!this.#next) this.#total = said.left;
    this.#next = said;
    this.#says.done(this.#total - said.left, this.#total);
    if (said.left > 0) return "more";
    this.#says.made(said.said, new Blob(this.#parts, { type: "audio/wav" }));
    return "done";
  }

  async #asks() {
    const { list, files } = this.#of;
    if (!this.#next) return { list };
    const { needed } = this.#next;
    const give = needed.map(async (hash): Promise<[string, Blob | undefined]> => {
      return [hash, await files.get(hash)];
    });
    return { give: await Promise.all(give) };
  }

  free(): void {
    this.#freed = true;
    this.#parts = [];
    this.#reader?.close();
  }
}
