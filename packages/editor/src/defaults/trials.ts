import type { Engine } from "../bridge/engine.ts";
import { type Defaults, isGroup, type Json, lookOf } from "./defaults.ts";

/** What is made of each of these, as commands, by the way to it. */
function trials({ nights, worlds, library, projects }: Defaults): Map<string, string> {
  const all = new Map<string, string>();
  const make = (name: string, args: object) => `one = ${name} ${JSON.stringify(args)}`;
  const scene = make("scene.create", { name: "Scene" });
  for (const [name, night] of Object.entries(nights)) {
    const look = `scene.applyLook ${JSON.stringify({ scene: "$one", ...lookOf(night) })}`;
    all.set(`nights/${name}`, `${scene}\n${look}`);
  }
  for (const [name, { label, says, ...world }] of Object.entries(worlds)) {
    const sky = `sky.setWorld ${JSON.stringify({ scene: "$one", world })}`;
    all.set(`worlds/${name}`, `${scene}\n${sky}`);
  }
  const { kinds, categories } = library;
  const entity = (name: string, is?: { kind?: Json; body?: Json }, more = {}) =>
    make("entity.create", {
      name,
      ...(is?.kind != null && { kind: is.kind }),
      ...(isGroup(is?.body) && { body: is.body }),
      ...more,
    });
  for (const [name, is] of Object.entries(kinds)) {
    all.set(`library/kinds/${name}`, entity(name, is as object));
  }
  for (const [name, is] of Object.entries(categories)) {
    const { as, body } = is as { as?: string; body?: Json };
    const its = as === undefined ? {} : (kinds[as] as object);
    const one = entity(name, body === undefined ? its : { ...its, body }, { category: name });
    all.set(`library/categories/${name}`, one);
  }
  for (const [name, text] of Object.entries(projects)) all.set(`projects/${name}`, text);
  return all;
}

/**
 * Makes everything once that is made of what is new here, and says what does not go. Only the
 * engine knows what a command takes. The open project stays as it is.
 */
export async function wrongWhenUsed(
  next: Defaults,
  now: Defaults,
  engine: Engine,
): Promise<string | undefined> {
  const before = trials(now);
  for (const [path, text] of trials(next)) {
    if (before.get(path) === text) continue;
    try {
      await engine.create(text, "", undefined);
    } catch (error) {
      const why = error instanceof Error ? error.message : String(error);
      // Which line it is says something only about a text that somebody wrote.
      return `"${path}": ${path.startsWith("projects/") ? why : why.replace(/^line \d+: /, "")}`;
    }
  }
}
