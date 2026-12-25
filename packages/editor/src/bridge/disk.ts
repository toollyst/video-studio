import { OURS } from "./folder.ts";
import type { Assets, Packed, ProjectFile, Unread } from "./messages.ts";

/** What has to be done to a folder, see `kino_store::Disk`. */
export type Write = [what: string, path: string, rest?: Uint8Array | string];

/** What was there before is only replaced when all of it is written. */
export const NEW = ".history/new";
export const JOURNAL = ".history/journal";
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
  /** All of it as it is now, also what is not certain to stay. */
  read(): Promise<ProjectFile[]>;
  do(write: Write): Promise<void>;
  /** Comes back when all that was done will still be there later. */
  flush(): Promise<void>;
  /** One of the files in `assets/`, or in `.cache/`, which can be gone at any time. */
  file(path: string): Promise<Blob | undefined>;
  /** Puts one there, unless the same is there already. When this comes back it stays. */
  put(path: string, bytes: Blob): Promise<void>;
  /** The paths of all that is in `assets/`. */
  assets(): Promise<string[]>;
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

/** A folder on the computer of the visitor. */
export class FolderDisk implements Place {
  readonly folder: string;
  at = 0;
  #root: FileSystemDirectoryHandle;
  #next: Uint8Array | undefined;
  #sizes = new Map<string, number>();

  constructor(root: FileSystemDirectoryHandle) {
    this.#root = root;
    this.folder = root.name || "folder";
  }

  get size(): number {
    return [...this.#sizes.values()].reduce((all, one) => all + one, 0);
  }

  /** The records, our own hidden files, and of everything else only that it is there. */
  async read(): Promise<ProjectFile[]> {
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
    await walk(this.#root, "");
    const journal = await this.#file(JOURNAL, false).catch(() => undefined);
    if (journal) found.push({ path: JOURNAL, handle: journal });
    this.#sizes.clear();
    const files = await forEach(found, async ({ path, handle }) => {
      if (path !== JOURNAL && !OURS.test(path)) return { path, bytes: new Uint8Array() };
      const file = await handle.getFile();
      if (path === JOURNAL) this.at = file.lastModified;
      this.#sizes.set(path, file.size);
      return { path, bytes: new Uint8Array(await file.arrayBuffer()) };
    });
    // It is not there yet, but whoever puts it into its place counts on it.
    if (this.#next) files.push({ path: NEW, bytes: this.#next as Uint8Array<ArrayBuffer> });
    return files;
  }

  async do([what, path, rest]: Write): Promise<void> {
    if (what === "write" && path === NEW) this.#next = rest as Uint8Array;
    else if (what === "rename" && this.#next) {
      await this.#put(rest as string, this.#next, 0);
      this.#next = undefined;
    } else if (what === "append") {
      await this.#put(path, rest as Uint8Array, this.#sizes.get(path) ?? 0);
    } else if (what === "remove") {
      const folder = await this.#folder(path, false).catch(missing);
      await folder?.removeEntry(name(path)).catch(missing);
      this.#sizes.delete(path);
    } else if (what !== "sync" && what !== "exported") throw new Error(`cannot ${what} ${path}`);
  }

  // A file that is closed is there, and nobody can ask for more.
  async flush(): Promise<void> {}
  close(): void {}

  async file(path: string): Promise<Blob | undefined> {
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
    const folder = await this.#root.getDirectoryHandle("assets").catch(missing);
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
  }

  async #file(path: string, create: boolean): Promise<FileSystemFileHandle> {
    return (await this.#folder(path, create)).getFileHandle(name(path), { create });
  }

  async #folder(path: string, create: boolean): Promise<FileSystemDirectoryHandle> {
    let folder = this.#root;
    for (const part of path.split("/").slice(0, -1)) {
      folder = await folder.getDirectoryHandle(part, { create });
    }
    return folder;
  }
}

export function name(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

/** For what does not have to be there. */
export function missing(error: Error): undefined {
  if (error.name !== "NotFoundError") throw error;
}
