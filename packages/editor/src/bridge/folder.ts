import type { ProjectFile } from "./messages.ts";

/** The files that can be records of a project: all others are not read. */
export const OURS = /\.jsonl?$|^entities\/.*\.wgsl$/;

/** Browsers refuse to read tens of thousands of files at once. */
const AT_ONCE = 32;

/**
 * Reads the project in a folder that was chosen on the page. Only its records are read: hidden
 * files, `assets` and whatever else lies there, which can be many gigabytes, are left alone.
 */
export async function readFolder(chosen: File[]): Promise<ProjectFile[]> {
  const wanted = chosen
    // The first part is the name of the folder itself.
    .map((file) => ({ file, path: file.webkitRelativePath.split("/").slice(1).join("/") }))
    .filter(({ path }) => OURS.test(path) && !/^assets\/|(^|\/)\./.test(path));
  const files: ProjectFile[] = [];
  for (let i = 0; i < wanted.length; i += AT_ONCE) {
    const some = wanted.slice(i, i + AT_ONCE).map(async ({ file, path }) => {
      return { path, bytes: new Uint8Array(await file.arrayBuffer()) };
    });
    files.push(...(await Promise.all(some)));
  }
  return files;
}
