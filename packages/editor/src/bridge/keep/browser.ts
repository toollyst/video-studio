import type { Packed, Project, ProjectFile } from "../messages.ts";
import {
  CACHE,
  forEach,
  isAsset,
  isSame,
  JOURNAL,
  LAST,
  missing,
  name,
  PIECE,
  type Place,
  sumOf,
  type Write,
} from "./disk.ts";

/** A file that only one can have open. The types of a page do not know what workers have. */
export type OpenFile = {
  read(bytes: Uint8Array, where: { at: number }): number;
  getSize(): number;
  write(bytes: Uint8Array, where: { at: number }): number;
  truncate(size: number): void;
  flush(): void;
  close(): void;
};
type Folder = FileSystemDirectoryHandle;
type CanOpen = FileSystemFileHandle & { createSyncAccessHandle(): Promise<OpenFile> };

const FORMAT = "browser/1";
/** How long to wait for one who had the file before and is slow to let go of it. */
const LATE = 5000;

/** Written again and again into two files in turn, so that one of them is always whole. */
type Turned = { format: string; n: number };
/** Which part holds what. A part is a file with a number for a name, which is never used again. */
type Table = Turned & {
  next: number;
  exported: boolean;
  /** Which example this is a copy of. With the first change it is none any more. */
  example?: string | undefined;
  /** Where it goes on, when this is only what was left behind. That ends with a change too. */
  moved?: Project["moved"] | undefined;
  files: Record<string, number>;
};
/** With the `folder` that something was done in later than in the `project`. */
type Last = Turned & { project: string | null; folder?: string | undefined };
const SIDES = ["a", "b"] as const;
/** What is in both of the files that are written in turn. */
type Sides = { a?: string | undefined; b?: string | undefined };
/** So many numbers are left out for whoever had the project before and can still wake up. */
const APART = 2 ** 32;
/** How often something is read again that somebody else writes to right now. */
const TIMES = 10;

/** Another page has the project now, so nothing may be written there any more. */
export class Taken extends Error {}
/**
 * Whether a project is there, and not only files for one that is still on its way. The engine
 * writes this one after all others, and never takes it away again.
 */
const isBegun = ({ files }: Table) => "project.json" in files;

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
  /** Whether it was added to since somebody looked whose project it is. */
  #added = false;
  /** Both tables as this page read or wrote them. Otherwise another page has the project. */
  #sides: Sides = {};
  /** Whether another page writes to it, and this one only looks. */
  #looks = false;

  /** One that is not there yet begins with the first thing that is written. */
  constructor(root: FileSystemDirectoryHandle, id: string) {
    this.#root = root;
    this.id = id;
  }

  /**
   * Finds one that is there, and makes it the one of this page. Whoever had it before cannot
   * write to it from then on, so it is read after that. When it cannot be read this fails and
   * leaves it as it is. `over` is whether somebody had it who can still wake up.
   */
  static async find(root: FileSystemDirectoryHandle, id: string, over = false) {
    for (let times = 1; ; times++) {
      const disk = new BrowserDisk(root, id);
      const files = await disk.#look();
      disk.#table.next += 1 + Math.floor(Math.random() * APART);
      try {
        await disk.#name();
        return disk;
      } catch (error) {
        // It was changed while it was read.
        if (error instanceof Taken && times < TIMES) continue;
        if (over || error instanceof Taken || isHeld(error)) throw error;
        // Nobody else has it. It can be read, and what cannot be written is said when it is.
        await disk.#sweep();
        disk.#written = files;
        return disk;
      }
    }
  }

  /** Reads one that another page writes to, and changes nothing there. */
  static async watch(root: FileSystemDirectoryHandle, id: string) {
    for (let times = 1; ; times++) {
      const disk = new BrowserDisk(root, id);
      disk.#looks = true;
      try {
        await disk.#look();
        const files = await disk.read();
        await disk.#isSame();
        return { disk, files };
      } catch (error) {
        if (times === TIMES) throw error;
        await new Promise((later) => setTimeout(later, 10 * times));
      }
    }
  }

  /** Takes the newest table that is whole, and gives the parts in it. */
  async #look(): Promise<number[]> {
    const [folder, parts] = await this.#folders();
    this.#parts.clear();
    for await (const name of parts.keys()) this.#parts.add(Number(name));
    const { all, why, sides } = await readTurned<Table>(folder, "table");
    // One that is no record is only missing where it is used, and all the rest is still there.
    const isWhole = ({ files }: Table) =>
      Object.entries(files).every(([path, part]) => isAsset(path) || this.#parts.has(part));
    // When the power went, a new part can be gone while the table that names it is there.
    const table = all.find(isWhole);
    if (!table) throw new Error(why || GONE);
    [this.#table, this.#sides] = [table, sides];
    this.#written = all.flatMap(({ files }) => Object.values(files));
    // One of them can belong to a table that was not taken.
    table.next = Math.max(...all.map(({ next }) => next), ...[...this.#parts].map((it) => it + 1));
    return Object.values(table.files);
  }

  /** Fails when somebody else wrote a table since. */
  async #isSame(): Promise<void> {
    const [folder] = await this.#folders();
    for (const side of SIDES) {
      const file = await folder.getFileHandle(`table.${side}`).catch(missing);
      const text = file && (await (await file.getFile()).text());
      if ((text || undefined) !== this.#sides[side]) throw new Taken("it changed");
    }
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

  get example(): string | undefined {
    return this.#table.example;
  }

  /** Only as long as nothing is in it but the files that the example brings along. */
  set example(is: string | undefined) {
    this.#table.example = is;
  }

  /** Whether it is only what was left behind when the project went to a folder. */
  get isLeft(): boolean {
    return this.#table.moved !== undefined;
  }

  /** Says in the one that is there that it goes on in this folder. Nobody may have it open. */
  static async leave(root: FileSystemDirectoryHandle, id: string, folder: string): Promise<void> {
    await navigator.locks.request(`kino:${id}`, { ifAvailable: true }, async (lock) => {
      if (!lock) return;
      const disk = await BrowserDisk.find(root, id);
      disk.#table.moved = { folder, at: Date.now() };
      await disk.#name();
    });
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
      [this.#loose, this.#added] = [part, true];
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
      if (rest === "no") {
        delete this.#table.example;
        delete this.#table.moved;
      }
      // Without a table nothing is there yet.
      if (this.#table.n > 0) await this.#name();
    } else throw new Error(`cannot ${what} ${path}`);
  }

  /** What was added to a file that nobody reads any more is not saved. */
  async flush(): Promise<void> {
    if (this.#loose !== undefined) (await this.#opened(this.#loose)).flush();
    this.#loose = undefined;
    if (this.#added) await this.#isSame();
    this.#added = false;
  }

  async file(path: string): Promise<Blob | undefined> {
    const file = await this.#fileOf(path);
    if (file || !this.#looks || path.startsWith(CACHE)) return file;
    // The table can be another one by now.
    await this.#look();
    return this.#fileOf(path);
  }

  async #fileOf(path: string): Promise<Blob | undefined> {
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
    if (path.startsWith(CACHE)) {
      const copy = this.#cache(name(path), bytes);
      copying = copy.catch(() => {});
      return copy;
    }
    // One that is gone or not whole can come back.
    const there = await this.file(path).catch(() => undefined);
    if (!(await isSame(there, bytes).catch(() => false))) {
      const part = await this.#write(bytes);
      (await this.#opened(part)).flush();
      this.close();
      this.#table.files[path] = part;
      this.#changed = true;
    }
    // It can also be there from a try after which the table could not be written.
    if (this.#changed) await this.#name();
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
    await writeTable(folder, table, this.#sides);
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

const GONE = "some of its files are gone";

export const noRoom = (error: unknown) =>
  error instanceof Error && error.name === "QuotaExceededError";

/** Done when the copy that is written right now is there, or is not. */
let copying: Promise<void> = Promise.resolve();

/**
 * Does it. When there is no room for that, what is made of other files goes, and it is done
 * again: first that of other projects, and then that of its `own`. Says whether any of it went.
 */
export async function withRoom(
  root: Folder,
  own: string[],
  how: () => Promise<void>,
): Promise<boolean> {
  const fails = () =>
    how().then(
      () => undefined,
      (error) => (noRoom(error) ? error : Promise.reject(error)),
    );
  let why = await fails();
  if (!why) return false;
  for (const isOwn of [false, true]) {
    // Nobody can remove one that is still open.
    if (isOwn) await copying;
    if (await removeCopies(root, (id) => own.includes(id) === isOwn)) why = await fails();
    if (!why) return true;
  }
  throw why;
}

/** Says whether any of them went. Nothing else is touched, whatever else is wrong there. */
async function removeCopies(root: Folder, isOne: (id: string) => boolean): Promise<boolean> {
  let some = false;
  const projects = await root.getDirectoryHandle("projects").catch(() => undefined);
  const ids = await idsIn(projects).catch(() => []);
  for (const id of ids.filter(isOne)) {
    try {
      const folder = await projects?.getDirectoryHandle(id);
      const cache = await folder?.getDirectoryHandle("cache");
      const names: string[] = [];
      if (cache) for await (const name of cache.keys()) names.push(name);
      for (const name of names) {
        // Another page can have it open, or was faster.
        const gone = await cache?.removeEntry(name).then(
          () => true,
          (error: Error) => error.name === "NotFoundError",
        );
        some ||= !!gone;
      }
    } catch {
      // It has none, or it is just being removed.
    }
  }
  return some;
}

/** A project as it is there, and maybe its files. */
export type Seen = Omit<Project, "open"> & { files: Packed[] };

/** One that was whole when it was looked at, and what says whether it still is as it was. */
type Known = { seen: Seen; folder: Folder; sides: Sides; parts: Folder; found: Found[] };
const known = new WeakMap<Folder, Map<string, Known>>();

/** All projects that are there. Those that nobody changed since the last time are not read again. */
export async function list(root: Folder): Promise<Seen[]> {
  const projects = await root.getDirectoryHandle("projects").catch(missing);
  const ids = await idsIn(projects);
  const last = known.get(root) ?? new Map<string, Known>();
  known.set(root, last);
  for (const id of last.keys()) if (!ids.includes(id)) last.delete(id);
  const all = await forEach(ids, async (id) => {
    const same = await asBefore(last.get(id));
    return same ?? peek(root, id, false, last);
  });
  return all.filter((one) => one !== undefined);
}

/**
 * A project of which both tables say what they said. Every part of it that is still there is the
 * same then but for the journal, which grows where it is. Only the first file, which has the
 * name, is looked at all the same: it is the one that can be damaged without being gone.
 */
async function asBefore(it: Known | undefined): Promise<Seen | undefined> {
  if (!it) return undefined;
  const text = async (side: "a" | "b") => {
    const file = await it.folder.getFileHandle(`table.${side}`).catch(missing);
    return (await (await file?.getFile())?.text()) || undefined;
  };
  try {
    const [a, b] = await Promise.all(SIDES.map(text));
    if (a !== it.sides.a || b !== it.sides.b) return undefined;
    const there = new Set<string>();
    for await (const name of it.parts.keys()) there.add(name);
    if (!it.found.every(({ handle }) => there.has(handle.name))) return undefined;
    let { at, size } = it.seen;
    for (const { path, handle, file } of it.found) {
      if (path !== JOURNAL && path !== "project.json") continue;
      const now = await handle.getFile();
      const isSame = now.size === file.size && now.lastModified === file.lastModified;
      if (path !== JOURNAL && !isSame) return undefined;
      if (path === JOURNAL) [at, size] = [now.lastModified, size - file.size + now.size];
    }
    return { ...it.seen, at, size };
  } catch {
    // Somebody takes it away right now, or writes to it.
    return undefined;
  }
}

/** The copies of this example that nobody changed. Nothing but the tables is read for that. */
export async function copiesOf(root: Folder, example: string): Promise<string[]> {
  const projects = await root.getDirectoryHandle("projects").catch(missing);
  const ids = await idsIn(projects);
  const tables = await forEach(ids, async (id) => {
    const folder = await projects?.getDirectoryHandle(id).catch(() => undefined);
    // One that cannot be read now is not opened again.
    return folder && readTurned<Table>(folder, "table").catch(() => undefined);
  });
  const isOne = (table?: Table) => table?.exported && table.example === example;
  return ids.filter((_, n) => isOne(tables[n]?.all[0]));
}

/** What was begun for a project that is not there. Its page can still be working on it. */
export async function leftovers(root: Folder): Promise<string[]> {
  const ids = await idsIn(await root.getDirectoryHandle("projects").catch(missing));
  const are = await forEach(ids, (id) => isLeftover(root, id));
  return ids.filter((_, n) => are[n]);
}

export async function isLeftover(root: Folder, id: string): Promise<boolean> {
  try {
    const projects = await root.getDirectoryHandle("projects");
    const { all, why } = await readTurned<Table>(await projects.getDirectoryHandle(id), "table");
    return !why && !all.some(isBegun);
  } catch {
    // Nobody knows what is in it.
    return false;
  }
}

async function idsIn(projects: Folder | undefined): Promise<string[]> {
  const ids: string[] = [];
  // What has another name is not from here, and nobody touches it.
  if (projects) for await (const id of projects.keys()) if (isId(id)) ids.push(id);
  return ids;
}

const isId = (name: string) => /^br_\w+$/.test(name);

/**
 * Looks at a project and changes nothing, since another page can have it open. With `whole` it
 * brings its files. Gives nothing when it is not there, or was never saved to the end.
 */
export async function peek(
  root: Folder,
  id: string,
  whole = false,
  last?: Map<string, Known>,
): Promise<Seen | undefined> {
  if (!isId(id)) return undefined;
  const projects = await root.getDirectoryHandle("projects").catch(missing);
  const folder = await projects?.getDirectoryHandle(id).catch(missing);
  let seen: Seen | undefined;
  // That other page can change it right now. When it is never right, that is not why.
  for (let times = 0; folder && times < 3; times++) {
    seen = await peekInto(folder, id, whole, last).catch(({ message }: Error) => {
      const why = `it cannot be read here: ${message}`;
      return { id, name: "", at: 0, size: 0, why, files: [] };
    });
    if (!seen?.why) break;
  }
  return seen;
}

/** A file of a project, where it is and as it was. */
type Found = { path: string; handle: FileSystemFileHandle; file: File };

async function peekInto(
  folder: Folder,
  id: string,
  whole: boolean,
  last?: Map<string, Known>,
): Promise<Seen | undefined> {
  const { all: tables, why: broken, sides } = await readTurned<Table>(folder, "table");
  const all = tables.filter(isBegun);
  if (all.length === 0 && !broken) return undefined;
  const parts = await folder.getDirectoryHandle("parts").catch(missing);
  const get = async (path: string, inside = parts, name = path) => {
    // Whatever is wrong with one that is no record, the project opens without it.
    const none = (error: Error) => (isAsset(path) ? undefined : missing(error));
    const handle = await inside?.getFileHandle(name).catch(none);
    const file = await handle?.getFile().catch(none);
    return handle && file ? [{ path, handle, file }] : [];
  };
  let [table, why]: [Table | undefined, string] = [undefined, broken];
  let found: Found[] = [];
  for (const one of all) {
    const named = Object.entries(one.files);
    const there = await forEach(named, ([path, part]) => get(path, parts, String(part)));
    const isWhole = there.every(({ length }, n) => length > 0 || isAsset(named[n]?.[0] ?? ""));
    // Without a whole one, the newest says most about what is still there.
    if (!table || isWhole) [table, found, why] = [one, there.flat(), isWhole ? "" : broken || GONE];
    if (isWhole) break;
  }
  if (!table) {
    // Nobody knows what is what. All of it is still there to be given away.
    const names: string[] = [];
    if (parts) for await (const name of parts.keys()) names.push(name);
    const tables = await forEach(["table.a", "table.b"], (name) => get(name, folder));
    const rest = await forEach(names, (name) => get(`parts/${name}`, parts, name));
    found = [...tables, ...rest].flat();
  }
  const fileOf = (path: string) => found.find((one) => one.path === path)?.file;
  const about = nameIn(await fileOf("project.json")?.text());
  const files = whole ? found : [];
  // Another page can go on with these. All others stay as they are, and can be large.
  const canChange = (path: string) => table && !isAsset(path);
  const seen = {
    id,
    name: about.name,
    at: fileOf(JOURNAL)?.lastModified ?? 0,
    size: found.reduce((sum, { file }) => sum + file.size, 0),
    why: why || about.why,
    ...(table?.moved && { moved: table.moved }),
    files: await forEach(files, async ({ path, file }) => {
      return { path, bytes: canChange(path) ? new Uint8Array(await file.arrayBuffer()) : file };
    }),
  };
  // One of which only the table before it is whole is looked at again each time.
  if (seen.why || !parts || table !== all[0]) last?.delete(id);
  else last?.set(id, { seen: { ...seen, files: [] }, folder, sides, parts, found });
  return seen;
}

/** What a project is called, or why its first file says nothing. */
function nameIn(text: string | undefined): { name: string; why: string } {
  const no = (is: string) => ({ name: "", why: `its project.json ${is}` });
  if (text === undefined) return no("is missing");
  if (!text.trim()) return no("is empty");
  try {
    const name: unknown = JSON.parse(text)?.name;
    return { name: typeof name === "string" ? name : "", why: "" };
  } catch {
    return no("cannot be read");
  }
}

/** The project that was saved last, or why nobody knows, and in which folder more was done. */
export async function readLast(
  root: FileSystemDirectoryHandle,
): Promise<{ project: string | null; folder: string | undefined; why: string }> {
  const read = () => readTurned<Last>(root, "last");
  const { all, why } = await navigator.locks.request(LAST, read);
  return { project: all[0]?.project ?? null, folder: all[0]?.folder, why: all[0] ? "" : why };
}

/**
 * Gives the project that was there before, when it was another one.
 */
export async function writeLast(
  root: FileSystemDirectoryHandle,
  project: string,
): Promise<string | null> {
  const last = await writesLast(root, () => ({ project }));
  return last?.project === project ? null : (last?.project ?? null);
}

/**
 * The same for a folder. The project that was the last in this browser still opens the next time,
 * unless it is the one that went there.
 */
export async function writeLastFolder(
  root: FileSystemDirectoryHandle,
  folder: string,
  moved: string | undefined,
): Promise<void> {
  await writesLast(root, (last) => {
    const project = last?.project ?? null;
    return { project: project === moved ? null : project, folder };
  });
}

/** Gives what was written there before. */
async function writesLast(
  root: FileSystemDirectoryHandle,
  what: (last: Last | undefined) => Pick<Last, "project" | "folder">,
): Promise<Last | undefined> {
  return navigator.locks.request(LAST, async () => {
    const [last] = (await readTurned<Last>(root, "last")).all;
    const now = what(last);
    if (last && last.project === now.project && last.folder === now.folder) return last;
    // Whoever hears this can only read it when it is written, or when this page is gone.
    const all = new BroadcastChannel(LAST);
    all.postMessage(now.project);
    all.close();
    await writeTurned(root, "last", { format: FORMAT, n: (last?.n ?? 0) + 1, ...now });
    return last;
  });
}

/** Those that are whole, the newest first, and why there is none although there should be. */
async function readTurned<T extends Turned>(
  folder: FileSystemDirectoryHandle,
  name: string,
): Promise<{ all: T[]; why: string; sides: Sides }> {
  const all: T[] = [];
  const sides: Sides = {};
  let [damaged, newer] = [0, false];
  for (const side of SIDES) {
    const file = await folder.getFileHandle(`${name}.${side}`).catch(missing);
    if (!file) continue;
    const text = await (await file.getFile()).text();
    sides[side] = text || undefined;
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
  return { all: all.sort((a, b) => b.n - a.n), why, sides };
}

/**
 * The same for a table, but only when both are still as this page knows them. Nobody can change
 * them in between, because both are open for that.
 */
async function writeTable(folder: Folder, table: Table, known: Sides): Promise<void> {
  const turn = table.n % 2 ? "a" : "b";
  const text = await withSum(JSON.stringify(table));
  const bytes = new TextEncoder().encode(text);
  const open: { [side in keyof Sides]: OpenFile } = {};
  try {
    // Always in this order, so that two pages never wait for each other. The other one is not
    // made: two that are empty look damaged.
    for (const side of SIDES) {
      const how = { create: side === turn };
      const file = await folder.getFileHandle(`table.${side}`, how).catch(missing);
      if (file) open[side] = await openFile(file);
    }
    for (const side of SIDES) {
      if (textIn(open[side]) !== known[side]) throw new Taken("another tab has it");
    }
    const file = open[turn] as OpenFile;
    try {
      file.truncate(0);
      put(file, bytes, 0);
      file.flush();
      known[turn] = text;
    } catch (error) {
      known[turn] = textIn(file);
      throw error;
    }
  } finally {
    for (const file of Object.values(open)) file.close();
  }
}

function textIn(file: OpenFile | undefined): string | undefined {
  if (!file) return undefined;
  const bytes = new Uint8Array(file.getSize());
  file.read(bytes, { at: 0 });
  return new TextDecoder().decode(bytes) || undefined;
}

/** Goes into the file whose turn it is, so the one before it stays. */
async function writeTurned(
  folder: FileSystemDirectoryHandle,
  name: string,
  is: Last,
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
  return `${await sumOf(new TextEncoder().encode(json))}\n${json}`;
}

/** The same for the same files, whatever order they come in. */
export async function sumOfAll(files: ProjectFile[]): Promise<string> {
  const all = files.toSorted((a, b) => (a.path < b.path ? -1 : 1));
  const parts = all.flatMap(({ path, bytes }) => [`${path}\n${bytes.length}\n`, bytes]);
  return sumOf(new Uint8Array(await new Blob(parts as BlobPart[]).arrayBuffer()));
}

function put(file: OpenFile, bytes: Uint8Array, at: number): void {
  if (file.write(bytes, { at }) === bytes.length) return;
  // Some browsers do not fail when there is no room.
  throw new DOMException("not all of it was written", "QuotaExceededError");
}

/** Makes these all that is in it. */
async function fill(file: OpenFile, bytes: Uint8Array | Blob): Promise<void> {
  file.truncate(0);
  if (!(bytes instanceof Blob)) return put(file, bytes, 0);
  for (let at = 0; at < bytes.size; at += PIECE) {
    put(file, new Uint8Array(await bytes.slice(at, at + PIECE).arrayBuffer()), at);
  }
}

/** Whether somebody else has a file open, who does not let go of it. */
export const isHeld = (error: unknown): boolean => {
  const { name } = error as Error;
  return name === "NoModificationAllowedError" || name === "InvalidStateError";
};

async function openFile(handle: FileSystemFileHandle): Promise<OpenFile> {
  for (const begin = performance.now(); ; ) {
    try {
      return await (handle as CanOpen).createSyncAccessHandle();
    } catch (error) {
      if (!isHeld(error) || performance.now() - begin > LATE) throw error;
      await new Promise((later) => setTimeout(later, 10));
    }
  }
}
