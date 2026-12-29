import { about } from "../all/app.ts";
import type { Answers } from "../bridge/messages.ts";

type One = { name: string; args: object };

/** The layer that was chosen, and what it moves. */
export type Chosen = { placement: string; id: string };

export type LayerRow = Extract<Answers["motion.layers"], { all: unknown }>["all"][number];

/** All layers of what something says about them, from below. */
export const layersIn = (said: Answers["motion.layers"] | undefined): LayerRow[] =>
  said && "all" in said ? said.all : [];

/** What they are called. Whichever has no name keeps its number when it lies somewhere else. */
export function layerNames(all: LayerRow[]) {
  let without = 0;
  return all.map((row) => ({ ...row, name: row.name || `Layer ${++without}` }));
}

/** Which of them a change goes into: the one that was chosen, or the uppermost made by hand. */
export const goesInto = (all: LayerRow[], layer?: Chosen): LayerRow | undefined =>
  all.find(({ id }) => id === layer?.id) ?? all.findLast(({ from }) => from === "hand");

/**
 * Whether a hand that moves it goes into that layer too, also when nothing goes anywhere yet.
 * Otherwise it changes where that stands: when one layer covers all, has no path and nobody chose it.
 */
export function handGoesInto(all: LayerRow[], moves: boolean, layer?: Chosen): boolean {
  const into = goesInto(all, layer);
  const others = all.some(({ id, from }) => from === "hand" && id !== into?.id);
  return moves || (into !== undefined && (into.id === layer?.id || others || into.mode !== "over"));
}

/** The same arguments, which also say that this layer is meant wherever that can be said. */
export function into<Args extends object>(name: string, args: Args, layer?: Chosen): Args {
  const is = args as {
    placement?: unknown;
    camera?: unknown;
    of?: unknown;
    commands?: One[];
  };
  if (!layer) return args;
  if (name === "batch" && is.commands) {
    const inside = (one: One) => ({ ...one, args: into(one.name, one.args, layer) });
    return { ...args, commands: is.commands.map(inside) };
  }
  const can = about(name)?.args.some((arg) => arg.name === "into");
  const isIts = (is.placement ?? is.camera ?? is.of) === layer.placement;
  return can && isIts ? { into: layer.id, ...args } : args;
}
