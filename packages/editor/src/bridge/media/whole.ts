// Looks whether the files of the open project are what they were, while nobody needs anything.
// What is in a file has a SHA-256, and that is what the project calls it.
import { sumOf, whatOf } from "../keep/disk.ts";
import type { Reader } from "./pictures.ts";

/** So much is read at once, so that a file can be as large as it wants. */
export const PIECE = 8 << 20;

export type LooksOver = {
  /** The file at this path, when there is one. */
  file: (path: string) => Promise<Blob | undefined>;
  /** Comes back when nobody wants anything. `false` when this is not needed any more. */
  rest: () => Promise<boolean>;
  /** What adds up large files. It fails when the code for that does not come. */
  read: () => Promise<Pick<Reader, "ask" | "close">>;
  /** What is there: where, and its SHA-256, or why nobody can read it. */
  found: (asset: string, path: string | undefined, sum: string | undefined, why: string) => void;
};

/** `all` is what each file is called, and then every place where it can be. */
export async function lookOver(all: string[][], how: LooksOver): Promise<void> {
  let reader: Awaited<ReturnType<LooksOver["read"]>> | undefined;
  const sum = async (file: Blob, reader: Pick<Reader, "ask">) => {
    for (let at = 0; await how.rest(); at += PIECE) {
      const last = at + PIECE >= file.size;
      const said = await reader.ask({ adds: file.slice(at, at + PIECE), last });
      if (last) return "sum" in said ? said.sum : undefined;
    }
    return undefined;
  };
  try {
    for (const [asset = "", ...paths] of all) {
      let there: { path: string; sum?: string | undefined; why: string } | undefined;
      for (const path of paths) {
        if (!(await how.rest())) return;
        const now: typeof there = { path, why: "" };
        try {
          const file = await how.file(path);
          if (!file) continue;
          // The browser does this quicker, but only with all of it in the memory.
          if (file.size <= PIECE && crypto.subtle) now.sum = await sumOf(await file.arrayBuffer());
          else {
            reader ??= await how.read().catch(() => undefined);
            // Nothing is known then, and nothing is said.
            if (!reader) return;
            now.sum = await sum(file, reader);
          }
        } catch (error) {
          now.why = whatOf(error);
          // One that failed in the middle has the beginning of another file.
          reader?.close();
          reader = undefined;
        }
        if (now.sum === asset) there = now;
        there ??= now;
        if (now.sum === asset) break;
      }
      if (!(await how.rest())) return;
      how.found(asset, there?.path, there?.sum, there?.why ?? "");
    }
  } finally {
    reader?.close();
  }
}
