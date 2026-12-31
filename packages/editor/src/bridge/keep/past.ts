import type { ProjectFile } from "../messages.ts";

/**
 * What an engine was given to get where it is: the files it opened and the commands it did
 * after that, letter for letter. The same again in another engine leads to the same project.
 * It is only needed where nothing can be saved.
 */
export class Past {
  files: ProjectFile[] = [];
  /** Each is one command, or what is left of a drag: its begin, newest update and commit. */
  readonly changes: string[][] = [];
  /** The begin and the newest update of a drag. Without a commit they are worth nothing. */
  #held: string[] = [];

  get isOpen(): boolean {
    return this.files.length > 0;
  }

  /** Without any files the project is somewhere else, and nothing has to be kept here. */
  opened(files: ProjectFile[]): void {
    this.files = files;
    this.changes.length = 0;
    this.#held = [];
  }

  /** `name` is that of the command in `envelope`, and `done` whether it was not refused. */
  add(name: string, envelope: string, done: boolean): void {
    if (!this.isOpen) return;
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
