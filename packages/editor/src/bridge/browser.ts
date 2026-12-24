import { CACHE, forEach, isAsset, JOURNAL, missing, name, type Place, type Write } from "./disk.ts";
import type { ProjectFile } from "./messages.ts";

/** A file that only one can have open. The types of a page do not know what workers have. */
export type OpenFile = {
  write(bytes: Uint8Array, where: { at: number }): number;
  truncate(size: number): void;
  flush(): void;
  close(): void;
};
type CanOpen = FileSystemFileHandle & { createSyncAccessHandle(): Promise<OpenFile> };

const FORMAT = "browser/1";
/** How long to wait for one who had the file before and is slow to let go of it. */
const LATE = 5000;
/** Of a large file so much is in the memory at a time. */
const PIECE = 8 << 20;

/** Written again and again into two files in turn, so that one of them is always whole. */
type Turned = { format: string; n: number };
/** Which part holds what. A part is a file with a number for a name, which is never used again. */
type Table = Turned & { next: number; exported: boolean; files: Record<string, number> };
type Last = Turned & { project: string | null };

/**
 * A folder inside the browser. Nothing there is given another name: a new part is written, and
 * the table that says which part is which file changes last. So all names change at once.
 */
export class BrowserDisk implements Place {
  readonly folder = "";
  readonly id: string;
  at = 0;
  #root: FileSystemDirectoryHandle;
  #table: Table = { format: FORMAT, n: 0, next: 1, exported: true, files: {} };
  /** Whether the table that is written has other names. */
  #changed = false;
  /** The parts in that table, and all that are there. */
  #written: number[] = [];
  #parts = new Set<number>();
  #sizes = new Map<number, number>();
  #open: { part: number; file: OpenFile } | undefined;
  /** The part that was added to and is not certain to stay. */
  #loose: number | undefined;

  /** One that is not there yet begins with the first thing that is written. */
  constructor(root: FileSystemDirectoryHandle, id: string) {
    this.#root = root;
    this.id = id;
  }

  /** Finds one that is there. When it cannot be read this fails and leaves it as it is. */
  static async find(root: FileSystemDirectoryHandle, id: string): Promise<BrowserDisk> {
    const disk = new BrowserDisk(root, id);
    const [folder, parts] = await disk.#folders();
    for await (const name of parts.keys()) disk.#parts.add(Number(name));
    const { all, why } = await readTurned<Table>(folder, "table");
    // One that is no record is only missing where it is used, and all the rest is still there.
    const isWhole = ({ files }: Table) =>
      Object.entries(files).every(([path, part]) => isAsset(path) || disk.#parts.has(part));
    // When the power went, a new part can be gone while the table that names it is there.
    const table = all.find(isWhole);
    if (!table) throw new Error(why || "some of its files are gone");
    disk.#written = all.flatMap(({ files }) => Object.values(files));
    disk.#table = table;
    // One of them can belong to a table that was not taken.
    table.next = Math.max(...all.map(({ next }) => next), ...[...disk.#parts].map((it) => it + 1));
    await disk.#sweep();
    disk.#written = Object.values(table.files);
    return disk;
  }

  /** Nothing is left of it. */
  async remove(): Promise<void> {
    this.close();
    const projects = await this.#root.getDirectoryHandle("projects", { create: true });
    await projects.removeEntry(this.id, { recursive: true }).catch(missing);
  }

  get size(): number {
    const sizes = Object.values(this.#table.files).map((part) => this.#sizes.get(part) ?? 0);
    return sizes.reduce((all, one) => all + one, 0);
  }

  /** Whether nothing was done since all of it was given out as one file. */
  get exported(): boolean {
    return this.#table.exported;
  }

  async read(): Promise<ProjectFile[]> {
    this.close();
    const all = Object.entries(this.#table.files);
    if (all.length === 0) return [];
    const [, parts] = await this.#folders();
    const open = async (part: number) => (await parts.getFileHandle(String(part))).getFile();
    // These can be many gigabytes. Whoever needs one asks for it, and hears then what is wrong.
    const assets = all.filter(([path]) => isAsset(path));
    await forEach(assets, async ([, part]) => {
      const file = await open(part).catch(() => undefined);
      this.#sizes.set(part, file?.size ?? 0);
    });
    const files = all.filter(([path]) => !isAsset(path));
    return forEach(files, async ([path, part]) => {
      const file = await open(part);
      if (path === JOURNAL) this.at = file.lastModified;
      // There can be more in it, from a write that failed on the way.
      const size = this.#sizes.get(part) ?? file.size;
      this.#sizes.set(part, size);
      return { path, bytes: new Uint8Array(await file.slice(0, size).arrayBuffer()) };
    });
  }

  async do([what, path, rest]: Write): Promise<void> {
    const { files } = this.#table;
    const part = files[path];
    if (what === "write") files[path] = await this.#write(rest as Uint8Array);
    else if (what === "append" && part !== undefined) {
      const [bytes, at] = [rest as Uint8Array, this.#sizes.get(part) ?? 0];
      put(await this.#opened(part), bytes, at);
      this.#sizes.set(part, at + bytes.length);
      this.#loose = part;
    } else if (what === "rename" && part !== undefined) {
      files[rest as string] = part;
      delete files[path];
      this.#changed = true;
    } else if (what === "remove") {
      delete files[path];
      this.#changed = true;
    } else if (what === "sync") {
      // What is no file is a folder, and what is in all of them is in the one table.
      if (part !== undefined) (await this.#opened(part)).flush();
      else if (this.#changed) await this.#name();
      if (part === this.#loose) this.#loose = undefined;
    } else if (what === "exported") {
      this.#table.exported = rest === "yes";
      // Without a table nothing is there yet.
      if (this.#table.n > 0) await this.#name();
    } else throw new Error(`cannot ${what} ${path}`);
  }

  async flush(): Promise<void> {
    if (this.#loose !== undefined) (await this.#opened(this.#loose)).flush();
    this.#loose = undefined;
  }

  async file(path: string): Promise<Blob | undefined> {
    const [folder, parts] = await this.#folders();
    const part = this.#table.files[path];
    if (!path.startsWith(CACHE)) {
      if (part === undefined) return undefined;
      return (await parts.getFileHandle(`${part}`).catch(missing))?.getFile();
    }
    const cache = await folder.getDirectoryHandle("cache").catch(missing);
    return (await cache?.getFileHandle(name(path)).catch(missing))?.getFile();
  }

  /** Only when nothing else is on its way to the table. */
  async put(path: string, bytes: Blob): Promise<void> {
    if (path.startsWith(CACHE)) return this.#cache(name(path), bytes);
    // One that is gone or not whole can come back.
    const there = await this.file(path).catch(() => undefined);
    if (there?.size === bytes.size) return;
    const part = await this.#write(bytes);
    (await this.#opened(part)).flush();
    this.close();
    this.#table.files[path] = part;
    await this.#name();
  }

  async assets(): Promise<string[]> {
    return Object.keys(this.#table.files).filter(isAsset);
  }

  async #cache(name: string, bytes: Blob): Promise<void> {
    const [folder] = await this.#folders();
    const cache = await folder.getDirectoryHandle("cache", { create: true });
    const file = await openFile(await cache.getFileHandle(name, { create: true }));
    try {
      await fill(file, bytes);
    } catch (error) {
      // Whoever reads it sees that it is not whole, but it would take room.
      file.truncate(0);
      throw error;
    } finally {
      file.close();
    }
  }

  close(): void {
    this.#open?.file.close();
    this.#open = undefined;
  }

  async #write(bytes: Uint8Array | Blob): Promise<number> {
    const part = this.#table.next++;
    this.#parts.add(part);
    try {
      await fill(await this.#opened(part), bytes);
    } catch (error) {
      // It would only take room from the next try.
      this.close();
      await this.#remove(part);
      throw error;
    }
    this.#sizes.set(part, bytes instanceof Blob ? bytes.size : bytes.length);
    return part;
  }

  /** Makes the names what they should be, and then removes what neither table needs. */
  async #name(): Promise<void> {
    const [folder] = await this.#folders();
    const table = { ...this.#table, n: this.#table.n + 1 };
    await writeTurned(folder, "table", table);
    this.#table.n = table.n;
    this.#changed = false;
    const now = Object.values(table.files);
    this.#written.push(...now);
    await this.#sweep();
    this.#written = now;
  }

  async #sweep(): Promise<void> {
    const needed = new Set(this.#written);
    for (const part of this.#parts) if (!needed.has(part)) await this.#remove(part);
  }

  /** What cannot be removed now is found again later. */
  async #remove(part: number): Promise<void> {
    const [, parts] = await this.#folders();
    const gone = await parts.removeEntry(String(part)).then(
      () => true,
      () => false,
    );
    if (gone) this.#parts.delete(part);
  }

  async #opened(part: number): Promise<OpenFile> {
    if (this.#open?.part !== part) {
      this.close();
      const [, parts] = await this.#folders();
      const file = await openFile(await parts.getFileHandle(String(part), { create: true }));
      this.#open = { part, file };
    }
    return this.#open.file;
  }

  async #folders(): Promise<[FileSystemDirectoryHandle, FileSystemDirectoryHandle]> {
    const make = { create: true };
    const projects = await this.#root.getDirectoryHandle("projects", make);
    const folder = await projects.getDirectoryHandle(this.id, make);
    return [folder, await folder.getDirectoryHandle("parts", make)];
  }
}

/** Every page hears it here when another project becomes the last, and only one writes it. */
export const LAST = "kino-last";

/** The project that was saved last, or why nobody knows. */
export async function readLast(
  root: FileSystemDirectoryHandle,
): Promise<{ project: string | null; why: string }> {
  const read = () => readTurned<Last>(root, "last");
  const { all, why } = await navigator.locks.request(LAST, read);
  return { project: all[0]?.project ?? null, why: all[0] ? "" : why };
}

/**
 * Gives the project that was there before, when it was another one. Nothing changes when it is
 * not `from` that is written there.
 */
export async function writeLast(
  root: FileSystemDirectoryHandle,
  project: string | null,
  from?: string,
): Promise<string | null> {
  return navigator.locks.request(LAST, async () => {
    const [last] = (await readTurned<Last>(root, "last")).all;
    if (from !== undefined && last?.project !== from) return null;
    if (last?.project === project) return null;
    // Whoever hears this can only read it when it is written, or when this page is gone.
    const all = new BroadcastChannel(LAST);
    all.postMessage("");
    all.close();
    await writeTurned(root, "last", { format: FORMAT, n: (last?.n ?? 0) + 1, project });
    return last?.project ?? null;
  });
}

/** Those that are whole, the newest first, and why there is none although there should be. */
async function readTurned<T extends Turned>(
  folder: FileSystemDirectoryHandle,
  name: string,
): Promise<{ all: T[]; why: string }> {
  const all: T[] = [];
  let [damaged, newer] = [0, false];
  for (const side of ["a", "b"]) {
    const file = await folder.getFileHandle(`${name}.${side}`).catch(missing);
    if (!file) continue;
    const text = await (await file.getFile()).text();
    const json = text.slice(text.indexOf("\n") + 1);
    if (text !== (await withSum(json))) damaged++;
    else {
      const is: T = JSON.parse(json);
      if (is.format === FORMAT) all.push(is);
      else newer = true;
    }
  }
  // Only one that is not whole is the very first, and it was never finished.
  const why = newer ? "a newer version made it" : damaged > 1 ? "it is damaged" : "";
  return { all: all.sort((a, b) => b.n - a.n), why };
}

/** Goes into the file whose turn it is, so the one before it stays. */
async function writeTurned(
  folder: FileSystemDirectoryHandle,
  name: string,
  is: Table | Last,
): Promise<void> {
  const side = is.n % 2 ? "a" : "b";
  const bytes = new TextEncoder().encode(await withSum(JSON.stringify(is)));
  const file = await openFile(await folder.getFileHandle(`${name}.${side}`, { create: true }));
  try {
    file.truncate(0);
    put(file, bytes, 0);
    file.flush();
  } finally {
    file.close();
  }
}

async function withSum(json: string): Promise<string> {
  const sum = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(json));
  const letters = [...new Uint8Array(sum)].map((byte) => byte.toString(16).padStart(2, "0"));
  return `${letters.join("")}\n${json}`;
}

function put(file: OpenFile, bytes: Uint8Array, at: number): void {
  if (file.write(bytes, { at }) !== bytes.length) throw new Error("not all of it was written");
}

/** Makes these all that is in it. */
async function fill(file: OpenFile, bytes: Uint8Array | Blob): Promise<void> {
  file.truncate(0);
  if (!(bytes instanceof Blob)) return put(file, bytes, 0);
  for (let at = 0; at < bytes.size; at += PIECE) {
    put(file, new Uint8Array(await bytes.slice(at, at + PIECE).arrayBuffer()), at);
  }
}

async function openFile(handle: FileSystemFileHandle): Promise<OpenFile> {
  for (const begin = performance.now(); ; ) {
    try {
      return await (handle as CanOpen).createSyncAccessHandle();
    } catch (error) {
      const { name } = error as Error;
      const taken = name === "NoModificationAllowedError" || name === "InvalidStateError";
      if (!taken || performance.now() - begin > LATE) throw error;
      await new Promise((later) => setTimeout(later, 10));
    }
  }
}
