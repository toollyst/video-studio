import type { ProjectFile } from "./messages.ts";

/**
 * What an engine was given to get where it is: the files it opened and the commands it did
 * after that, letter for letter. The same again in another engine leads to the same project.
 * Once all of it is saved in a folder, that folder is enough.
 */
export class Past {
  files: ProjectFile[] = [];
  /** Each is one command, or what is left of a drag: its begin, newest update and commit. */
  readonly changes: string[][] = [];
  folder: FileSystemDirectoryHandle | undefined;
  /** Whether everything is in the folder. */
  saved = false;
  /** The begin and the newest update of a drag. Without a commit they are worth nothing. */
  #held: string[] = [];

  get isOpen(): boolean {
    return this.files.length > 0 || this.folder !== undefined;
  }

  opened(files: ProjectFile[]): void {
    this.files = files;
    this.folder = undefined;
    this.changes.length = 0;
    this.#held = [];
  }

  /** What came before stays until it is saved, because it may have moved into this folder. */
  openedToSave(folder: FileSystemDirectoryHandle, saved: boolean): void {
    this.folder = folder;
    this.saving(saved);
  }

  saving(saved: boolean): void {
    this.saved = saved;
    if (!this.folder || !saved) return;
    this.files = [];
    this.changes.length = 0;
  }

  /** `name` is that of the command in `envelope`, and `done` whether it was not refused. */
  add(name: string, envelope: string, done: boolean): void {
    // It was saved before, so this goes to the folder and nowhere else.
    if (this.folder && this.files.length === 0) return;
    if (name === "drag.commit" || name === "drag.cancel") {
      if (done && name === "drag.commit") this.changes.push([...this.#held, envelope]);
      this.#held = [];
    } else if (!done) {
      return;
    } else if (name === "drag.begin") {
      this.#held = [envelope];
    } else if (name === "drag.update") {
      this.#held.splice(1, 1, envelope);
    } else {
      this.changes.push([envelope]);
    }
  }
}
