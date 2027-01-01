import type { Packed, ProjectFile } from "../bridge/messages.ts";
import bell from "./bell.opus?url";
import music from "./light.opus?url";

const TEXTS = import.meta.glob<string>("./project/**/*", {
  query: "?raw",
  import: "default",
  eager: true,
});
/** Where a project has its sounds. The names are what `kino add` says that is in them. */
const SOUNDS = {
  "assets/ce/cee839dc9fe66c3488927568c350b0ef395ecc8bbb9c7a4dc655560bb9980429.opus": music,
  "assets/36/3678d264788c22c05394262120eaa515915a2cc50294245f9f53529bd9533718.opus": bell,
};

/** The film that comes with this program. `kino run` made it out of `tests/commands/example.txt`. */
export async function example(): Promise<{ files: ProjectFile[]; assets: Packed[] }> {
  const sounds = Object.entries(SOUNDS).map(async ([path, sound]) => {
    const answer = await fetch(sound);
    if (!answer.ok) throw new Error(`its sound is not there (${answer.status})`);
    return { path, bytes: await answer.blob() };
  });
  const files = Object.entries(TEXTS).map(([path, text]) => ({
    path: path.replace("./project/", ""),
    bytes: new TextEncoder().encode(text),
  }));
  return { files, assets: await Promise.all(sounds) };
}
