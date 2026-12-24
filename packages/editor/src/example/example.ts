import type { ProjectFile } from "../bridge/messages.ts";

const TEXTS = import.meta.glob<string>("./project/**/*", {
  query: "?raw",
  import: "default",
  eager: true,
});

/** The film that comes with this program. `kino run` made it out of `tests/commands/example.txt`. */
export const EXAMPLE: ProjectFile[] = Object.entries(TEXTS).map(([path, text]) => ({
  path: path.replace("./project/", ""),
  bytes: new TextEncoder().encode(text),
}));
