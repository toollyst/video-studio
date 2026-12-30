import { defaults, type Json } from "./defaults.ts";

/** What a text of commands asks for before it runs, and what that is when nobody says it. */
export type Wish = { name: string; is: Json };

/** What the first line of such a text calls it, and what comes after that name. */
export function titleOf(name: string): [title: string, about: string] {
  const [first = ""] = (defaults.value.projects[name] ?? "").split("\n");
  const [title = "", ...about] = first.replace(/^#\s*/, "").split(": ");
  return first.startsWith("#") && title ? [title, about.join(": ")] : [name, ""];
}

/** One that cannot be read is said when the commands run. */
export function wishesOf(name: string): Wish[] {
  const lines = (defaults.value.projects[name] ?? "").split("\n");
  return lines.flatMap((line) => {
    const [, name, is] = line.match(/^\s*with\s+(\S+)\s+(.+)$/) ?? [];
    try {
      return name && is ? [{ name, is: JSON.parse(is) }] : [];
    } catch {
      return [];
    }
  });
}

/** Everything that a project can begin with. */
export const projectChoices = (): [name: string, title: string][] =>
  Object.keys(defaults.value.projects).map((name) => [name, titleOf(name)[0]]);
