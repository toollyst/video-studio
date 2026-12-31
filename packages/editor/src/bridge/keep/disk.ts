import type { Assets, Packed, ProjectFile, Unread } from "../messages.ts";
import { OURS } from "./folder.ts";

/**
 * What has to be done to a folder, see `kino_store::Disk`. The one who saves puts a `"files"`
 * before those that belong together, with how many they are.
 */
export type Write = [what: string, path: string, rest?: Uint8Array | string];

/** What was there before is only replaced when all of it is written. */
export const NEW = ".history/new";
export const JOURNAL = ".history/journal";
/** Every page hears here which project becomes the last, and only one at a time writes it. */
export const LAST = "kino-last";
/** What is made of other files, and can be made again. */
export const CACHE = ".cache/";
/** What `why` is when there is no such file. Another one can be there and still not be read. */
export const NO_FILE = "its file is missing";
/** So much of a file is looked at at a time. */
export const PIECE = 8 << 20;
/** Browsers refuse to read tens of thousands of files at once. */
const AT_ONCE = 32;

/** Where a project is kept. Doing the same thing twice is the same as doing it once. */
export interface Place {
  /** The name of the folder, or nothing when it is inside the browser. */
  readonly folder: string;
  /** When something was saved there, in milliseconds since 1970, or 0. */
  at: number;
  /** How many bytes the project has. */
  readonly size: number;
  /**
   * All of it as it is now, also what is not certain to stay. `left` still has to be written: if
   * somebody else changed one of those files, that is still so after this.
   */
  read(left?: Write[]): Promise<ProjectFile[]>;
  do(write: Write): Promise<void>;
  /** Comes back when all that was done will still be there later. */
  flush(): Promise<void>;
  /** One of the files in `assets/`, or in `.cache/`, which can be gone at any time. */
  file(path: string): Promise<Blob | undefined>;
  /** Puts one there, unless the same is there already. When this comes back it stays. */
  put(path: string, bytes: Blob): Promise<void>;
  /** The paths of all that is in `assets/`. */
  assets(): Promise<string[]>;
  /**
   * Whether somebody else changed one of the files that these replace. From then on `outside`
   * says so, and no file may be written any more.
   */
  isChanged?(writes: Write[]): Promise<boolean>;
  readonly outside?: string;
  close(): void;
}

/** Does the same with all of them, but only with some at a time. */
export async function forEach<A, B>(all: A[], how: (one: A) => Promise<B>): Promise<B[]> {
  const done: B[] = [];
  for (let i = 0; i < all.length; i += AT_ONCE) {
    done.push(...(await Promise.all(all.slice(i, i + AT_ONCE).map(how))));
  }
  return done;
}

/** Whether the same is in both. A disk can change a file and leave it as long as it was. */
export async function isSame(there: Blob | undefined, bytes: Blob): Promise<boolean> {
  if (there?.size !== bytes.size) return false;
  for (let at = 0; at < bytes.size; at += PIECE) {
    const pieces = [there, bytes].map((all) => all.slice(at, at + PIECE).arrayBuffer());
    const [a, b] = (await Promise.all(pieces)).map((piece) => new Uint8Array(piece));
    if (!a || !b?.every((byte, n) => byte === a[n])) return false;
  }
  return true;
}

/** All that is in `assets/`, and what of it cannot be read. */
export async function assetsIn(place: Place): Promise<Assets> {
  const [all, lost]: [Packed[], Unread[]] = [[], []];
  await forEach(await place.assets(), async (path) => {
    try {
      const bytes = await place.file(path);
      if (bytes) all.push({ path, bytes });
      else lost.push({ path, why: NO_FILE });
    } catch (error) {
      lost.push({ path, why: whatOf(error) });
    }
  });
  return { all, lost };
}

/** Whether it is no record, but something that a record names. */
export const isAsset = (path: string): boolean => path.startsWith("assets/");

export const whatOf = (error: unknown): string =>
  error instanceof Error ? error.message : String(error);

/** The SHA-256 of a text or a file, as letters. */
export async function sumOf(bytes: BufferSource): Promise<string> {
  const sum = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  return [...sum].map((byte) => byte.toString(16).padStart(2, "0")).join("");
}

/** The records that these replace or remove, with their bytes. Some can be on their way already. */
function recordsIn(writes: Write[], bytes?: Uint8Array): Map<string, Uint8Array | undefined> {
  const all = new Map<string, Uint8Array | undefined>();
  for (const [what, path, rest] of writes) {
    if (what === "write") bytes = rest as Uint8Array;
    const to = what === "rename" ? (rest as string) : path;
    if ((what === "rename" || what === "remove") && !to.startsWith("."))
      all.set(to, what === "rename" ? bytes : undefined);
  }
  return all;
}

/**
 * A folder on the computer of the visitor. Any program can write there too: a text editor, one
 * that keeps folders the same on several computers, or this page in another tab. So before a file
 * is replaced it has to be as it was read or written here last. Whoever writes in the moment
 * between that look and the change is not noticed, because no browser can lock a file there.
 */
export class FolderDisk implements Place {
  readonly folder: string;
  at = 0;
  outside = "";
  /** The SHA-256 of every record as it was here last. One without any was not there. */
  #sums = new Map<string, string>();
  /** The same for the journal, which can be long: how big it is and when it was written. */
  #journal: string | undefined;
  readonly root: FileSystemDirectoryHandle;
  #next: Uint8Array | undefined;
  #sizes = new Map<string, number>();

  constructor(root: FileSystemDirectoryHandle) {
    this.root = root;
    this.folder = root.name || "folder";
  }

  get size(): number {
    return [...this.#sizes.values()].reduce((all, one) => all + one, 0);
  }

  /** The records, our own hidden files, and of everything else only that it is there. */
  async read(left: Write[] = []): Promise<ProjectFile[]> {
    const found: { path: string; handle: FileSystemFileHandle }[] = [];
    const walk = async (folder: FileSystemDirectoryHandle, inside: string) => {
      for await (const [name, handle] of folder.entries()) {
        const path = inside + name;
        if (path === "assets") found.push({ path, handle: handle as FileSystemFileHandle });
        else if (name.startsWith(".")) continue;
        else if (handle.kind === "directory") {
          await walk(handle as FileSystemDirectoryHandle, `${path}/`);
        } else found.push({ path, handle: handle as FileSystemFileHandle });
      }
    };
    await walk(this.root, "");
    const journal = await this.#file(JOURNAL, false).catch(() => undefined);
    if (journal) found.push({ path: JOURNAL, handle: journal });
    const [sums, stamp, size = 0] = [this.#sums, this.#journal, this.#sizes.get(JOURNAL)];
    this.#sizes.clear();
    this.#sums = new Map();
    this.#journal = undefined;
    const files = await forEach(found, async ({ path, handle }) => {
      if (path !== JOURNAL && !OURS.test(path)) return { path, bytes: new Uint8Array() };
      const file = await handle.getFile();
      if (path === JOURNAL) [this.at, this.#journal] = [file.lastModified, stampOf(file)];
      // What is left goes on where this page stopped, whatever somebody else put there.
      const ours = path === JOURNAL && left.length > 0 ? file.slice(0, size) : file;
      this.#sizes.set(path, ours.size);
      const bytes = new Uint8Array(await ours.arrayBuffer());
      if (path !== JOURNAL) this.#sums.set(path, await sumOf(bytes));
      return { path, bytes };
    });
    if (left.length > 0) this.#journal = stamp;
    for (const path of recordsIn(left).keys()) {
      const sum = sums.get(path);
      if (sum) this.#sums.set(path, sum);
      else this.#sums.delete(path);
    }
    // It is not there yet, but whoever puts it into its place counts on it.
    if (this.#next) files.push({ path: NEW, bytes: this.#next as Uint8Array<ArrayBuffer> });
    return files;
  }

  async do([what, path, rest]: Write): Promise<void> {
    if (what === "write" && path === NEW) this.#next = rest as Uint8Array;
    else if (what === "rename" && this.#next) {
      const to = rest as string;
      if (to === JOURNAL) await this.#journalIsOurs();
      await this.#put(to, this.#next, 0);
      if (to !== JOURNAL) this.#sums.set(to, await sumOf(this.#next as Uint8Array<ArrayBuffer>));
      this.#next = undefined;
    } else if (what === "append") {
      await this.#journalIsOurs();
      await this.#put(path, rest as Uint8Array, this.#sizes.get(path) ?? 0);
    } else if (what === "remove") {
      const folder = await this.#folder(path, false).catch(missing);
      await folder?.removeEntry(name(path)).catch(missing);
      this.#sizes.delete(path);
      this.#sums.delete(path);
    } else if (what !== "sync" && what !== "exported") throw new Error(`cannot ${what} ${path}`);
  }

  async isChanged(writes: Write[]): Promise<boolean> {
    if (this.outside) return true;
    const sumNow = async (path: string) => {
      const file = await this.file(path);
      return file && sumOf(await file.arrayBuffer());
    };
    const changed = await forEach([...recordsIn(writes, this.#next)], async ([path, bytes]) => {
      const now = await sumNow(path);
      if (now === this.#sums.get(path)) return [];
      // It can also be there already, from a try after which something else went wrong.
      const wanted = bytes && (await sumOf(bytes as Uint8Array<ArrayBuffer>));
      return now === wanted ? [] : [path];
    });
    const [first, ...more] = changed.flat().sort();
    if (!first) return false;
    const and = more.length > 0 ? ` and ${more.length} more` : "";
    this.outside = `files in the folder changed outside: ${first}${and}`;
    return true;
  }

  /** Whatever somebody else added to it would be gone. */
  async #journalIsOurs(): Promise<void> {
    const file = await this.file(JOURNAL);
    if ((file && stampOf(file)) !== this.#journal) throw new Error(ANOTHER);
  }

  // A file that is closed is there, and nobody can ask for more.
  async flush(): Promise<void> {}
  close(): void {}

  async file(path: string): Promise<File | undefined> {
    return (await this.#file(path, false).catch(missing))?.getFile();
  }

  async put(path: string, bytes: Blob): Promise<void> {
    const there = path.startsWith(CACHE) ? undefined : await this.file(path);
    // One that cannot be read any more is written again too.
    if (!(await isSame(there, bytes).catch(() => false))) await this.#put(path, bytes, 0);
  }

  async assets(): Promise<string[]> {
    const all: string[] = [];
    const walk = async (folder: FileSystemDirectoryHandle, inside: string) => {
      for await (const [name, handle] of folder.entries()) {
        if (name.startsWith(".")) continue;
        if (handle.kind === "file") all.push(inside + name);
        else await walk(handle as FileSystemDirectoryHandle, `${inside}${name}/`);
      }
    };
    const folder = await this.root.getDirectoryHandle("assets").catch(missing);
    if (folder) await walk(folder, "assets/");
    return all;
  }

  /** The file is changed as a whole when it is closed. */
  async #put(path: string, bytes: Uint8Array | Blob, position: number): Promise<void> {
    const file = await this.#file(path, true);
    const writer = await file.createWritable({ keepExistingData: position > 0 });
    const data = bytes as Uint8Array<ArrayBuffer> | Blob;
    await writer.write({ type: "write", position, data });
    await writer.close();
    const size = bytes instanceof Blob ? bytes.size : bytes.length;
    if (!path.startsWith(CACHE)) this.#sizes.set(path, position + size);
    if (path === JOURNAL) this.#journal = stampOf(await file.getFile());
  }

  async #file(path: string, create: boolean): Promise<FileSystemFileHandle> {
    return (await this.#folder(path, create)).getFileHandle(name(path), { create });
  }

  async #folder(path: string, create: boolean): Promise<FileSystemDirectoryHandle> {
    let folder = this.root;
    for (const part of path.split("/").slice(0, -1)) {
      folder = await folder.getDirectoryHandle(part, { create });
    }
    return folder;
  }
}

const ANOTHER = "another program wrote to this folder";

const stampOf = ({ size, lastModified }: File) => `${size} ${lastModified}`;

export function name(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

/** For what does not have to be there. */
export function missing(error: Error): undefined {
  if (error.name !== "NotFoundError") throw error;
}
