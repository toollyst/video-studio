import type { ProjectFile, Saving } from "./messages.ts";

/** What has to be done to a folder, see `kino_store::Disk`. */
export type Write = [what: string, path: string, rest?: Uint8Array | string];

/** What was there before is only replaced when all of it is written. */
const NEW = ".history/new";
const JOURNAL = ".history/journal";
/** Browsers refuse to read tens of thousands of files at once. */
const AT_ONCE = 32;

/** A folder on the computer of the visitor, and what still has to be done to it. */
export class FolderDisk {
  #root: FileSystemDirectoryHandle;
  #say: (saving: Saving) => void;
  #writes: Write[] = [];
  #busy: Promise<void> | undefined;
  #next: Uint8Array | undefined;
  #journal = 0;

  constructor(root: FileSystemDirectoryHandle, say: (saving: Saving) => void) {
    this.#root = root;
    this.#say = say;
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
    const files: ProjectFile[] = [];
    for (let i = 0; i < found.length; i += AT_ONCE) {
      const some = found.slice(i, i + AT_ONCE).map(async ({ path, handle }) => {
        const ours = path === JOURNAL || /\.jsonl?$/.test(path);
        const bytes = ours ? await (await handle.getFile()).arrayBuffer() : new ArrayBuffer(0);
        return { path, bytes: new Uint8Array(bytes) };
      });
      files.push(...(await Promise.all(some)));
    }
    this.#journal = files.find(({ path }) => path === JOURNAL)?.bytes.length ?? 0;
    return files;
  }

  /** Does these after all others. What failed before is tried again first. */
  write(writes: Write[]): void {
    if (writes.length === 0) return;
    this.#writes.push(...writes);
    this.#say({ state: "saving" });
    this.#busy ??= this.#work().finally(() => {
      this.#busy = undefined;
    });
  }

  /** Comes back when everything is written, and throws when that is not possible. */
  async finish(): Promise<void> {
    await this.#busy;
    if (this.#writes.length > 0) {
      this.#busy = this.#work();
      await this.#busy;
      this.#busy = undefined;
    }
    if (this.#writes.length > 0) throw new Error("the last changes could not be saved");
  }

  async #work(): Promise<void> {
    try {
      for (let next = this.#writes[0]; next; next = this.#writes[0]) {
        await this.#do(next);
        this.#writes.shift();
      }
      this.#say({ state: "saved" });
    } catch (error) {
      const why = error instanceof Error ? error.message : String(error);
      this.#say({ state: "failed", why });
    }
  }

  /** Doing one of them twice is the same as once. */
  async #do([what, path, rest]: Write): Promise<void> {
    if (what === "write" && path === NEW) this.#next = rest as Uint8Array;
    else if (what === "rename" && this.#next) {
      const to = rest as string;
      await this.#put(to, this.#next, 0);
      if (to === JOURNAL) this.#journal = this.#next.length;
    } else if (what === "append") {
      const bytes = rest as Uint8Array;
      await this.#put(path, bytes, this.#journal);
      this.#journal += bytes.length;
    } else if (what === "remove") {
      const folder = await this.#folder(path, false).catch(missing);
      await folder?.removeEntry(name(path)).catch(missing);
    } else throw new Error(`cannot ${what} ${path}`);
  }

  /** The file is changed as a whole when it is closed. */
  async #put(path: string, bytes: Uint8Array, position: number): Promise<void> {
    const file = await this.#file(path, true);
    const writer = await file.createWritable({ keepExistingData: position > 0 });
    await writer.write({ type: "write", position, data: bytes as Uint8Array<ArrayBuffer> });
    await writer.close();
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

function name(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

function missing(error: Error): undefined {
  if (error.name !== "NotFoundError") throw error;
}
