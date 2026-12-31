import type { AppName, Args, Refused } from "@kopfkino/api";
import { type About, TABLE } from "@kopfkino/api/table";

/** What the page does itself, by name. Without a handler for every one it is not even built. */
export type App = { [Name in AppName]: (args: Args[Name]) => unknown };

const ALL: readonly About[] = TABLE;

const BY_NAME = new Map<string, About>(ALL.map((one) => [one.name, one]));

export const about = (name: string) => BY_NAME.get(name);

export function refused(code: Refused["refused"]["code"], say: string, fix?: string): Refused {
  return { refused: fix ? { code, say, fix } : { code, say } };
}

export const unknownId = (id: string) => refused("unknownId", `"${id}" is not here`);

/** Whether these are arguments at all. */
export function noGroup(given: unknown): Refused | undefined {
  if (typeof given === "object" && given && !Array.isArray(given)) return;
  return refused("badValue", "the arguments are not a group", "write them like { }");
}

/** Why these are not the arguments of something the page does, the way the engine says it. */
export function wrong({ args }: About, given: unknown): Refused | undefined {
  const none = noGroup(given);
  if (none) return none;
  const strange = Object.keys(given as object).find(
    (name) => !args.some((arg) => arg.name === name),
  );
  if (strange) return refused("badValue", `"${strange}" is not known here`);
  for (const { name, is, needed } of args) {
    const value = (given as Record<string, unknown>)[name] ?? undefined;
    if (value === undefined && !needed) continue;
    if (value === undefined) return refused("badValue", `"${name}" is missing`);
    if (!fits(is, value)) return refused("badValue", `"${name}" is not ${is}`);
  }
}

/** Whether a value is what the table says. Only the few shapes that the page itself needs. */
function fits(is: string, value: unknown): boolean {
  if (is === "as in the example") return true;
  if (is.startsWith('"')) return is.split(" or ").includes(JSON.stringify(value));
  const long = is.match(/^a list of (\d), each a number$/)?.[1];
  if (long) {
    return Array.isArray(value) && value.length === Number(long) && value.every(Number.isFinite);
  }
  if (is === "a list, each a text") {
    return Array.isArray(value) && value.every((one) => typeof one === "string");
  }
  if (is.startsWith("a whole number")) return Number.isSafeInteger(value);
  if (is === "a number" || is === "a time in flicks") return Number.isFinite(value);
  return typeof value === (is === "true or false" ? "boolean" : "string");
}

/** An example with ids in it: new ones, or those of what is chosen or seen, or none. */
export function example(
  { args, example }: About,
  here: Record<string, string | undefined>,
  make: (kind: string) => string,
): string {
  const news = new Set(args.filter(({ is }) => is.startsWith("a new ")).map(({ name }) => name));
  return example
    .replace(/"(\w+)":"(\w\w)_…"/g, (_, name, kind) => {
      return `"${name}":${JSON.stringify(news.has(name) ? make(kind) : (here[kind] ?? ""))}`;
    })
    .replace(/"(\w\w)_…"/g, (_, kind) => JSON.stringify(here[kind] ?? ""));
}
