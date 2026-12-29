import type { Engine } from "../bridge/engine.ts";
import type { Color, ValueOverTime } from "../bridge/messages.ts";
import { into } from "../move/layer.ts";
import type { Now } from "./OverTime.tsx";

export const BELOW = "changes with time, see below";

/** One whose value is what the chosen layer says, and what is `seen` when another covers that. */
export type Row = ValueOverTime & { seen?: unknown };

/** What a field shows: what the chosen layer says, also when nothing of that is seen. */
export const itsOwn = (row: ValueOverTime): Row =>
  row.coveredBy === null || row.its === null ? row : { ...row, value: row.its, seen: row.value };

// A file can say anything, and what nobody can read has no numbers.
export const isColor = (value: unknown): value is Color =>
  typeof value === "object" &&
  value !== null &&
  "v" in value &&
  Array.isArray(value.v) &&
  value.v.every((x) => typeof x === "number");
/** The numbers in a value, and the same value with others. */
export const numbersIn = (value: unknown): number[] =>
  isColor(value) ? value.v : [value].flat().filter((x) => typeof x === "number");
export const withNumbers = (value: unknown, all: number[]) =>
  isColor(value) ? { ...value, v: all } : Array.isArray(value) ? all : all[0];
/** One number is enough for something that is as large in all directions. */
export const isEven = (field: string, all: number[]) =>
  field === "at.s" && all.every((x) => x === all[0]);

/** The moment of the scene that is on screen by now. The page can know of an earlier one yet. */
export async function timeNow(engine: Engine | undefined, now: Now | undefined) {
  const { ask } = now?.moment ?? {};
  const said = ask && (await engine?.ask("view.pick", { ...ask, point: [0, 0], aspect: 1 }));
  return said && "t" in said ? said.t : undefined;
}

/** The numbers of a value at that moment. */
export async function numbersNow(
  engine: Engine | undefined,
  now: Now | undefined,
  of: string,
  field: string,
) {
  const t = await timeNow(engine, now);
  if (t === undefined) return undefined;
  const asked = into("value.overTime", { of, t }, now?.layer);
  const said = await engine?.ask("value.overTime", asked);
  const is = said && "all" in said && said.all.find((one) => one.field === field);
  return is ? numbersIn(itsOwn(is).value) : undefined;
}

/**
 * Whether it changes with time by now. Somebody can say so just before typing a number, and what
 * is on screen only comes after that.
 */
export async function hasKeysNow(engine: Engine | undefined, now: Now, of: string, field: string) {
  const asked = into("value.overTime", { of, t: now.t ?? 0 }, now.layer);
  const said = await engine?.ask("value.overTime", asked);
  const is = said && "all" in said && said.all.find((one) => one.field === field);
  return is ? is.keys !== null : false;
}
