import type { Packed, ProjectFile } from "../bridge/messages.ts";
import sound from "./light.opus?url";

const TEXTS = import.meta.glob<string>("./project/**/*", {
  query: "?raw",
  import: "default",
  eager: true,
});
/** Where a project has its sound. The name is what `kino add` says that is in it. */
const SOUND = "assets/ce/cee839dc9fe66c3488927568c350b0ef395ecc8bbb9c7a4dc655560bb9980429.opus";

/** The film that comes with this program. `kino run` made it out of `tests/commands/example.txt`. */
export async function example(): Promise<{ files: ProjectFile[]; assets: Packed[] }> {
  const answer = await fetch(sound);
  if (!answer.ok) throw new Error(`its sound is not there (${answer.status})`);
  const files = Object.entries(TEXTS).map(([path, text]) => ({
    path: path.replace("./project/", ""),
    bytes: new TextEncoder().encode(text),
  }));
  return { files, assets: [{ path: SOUND, bytes: await answer.blob() }] };
}
