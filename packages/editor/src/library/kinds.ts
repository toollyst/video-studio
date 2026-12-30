import { type Category, defaults, type Json } from "../defaults/defaults.ts";

/** What something is for whoever makes the film, and what stands for it. */
export type Of = Category & { is: string };

/** What can be made, with the usual measures. */
export const kinds = () => defaults.value.library.kinds;

/** What something can be for whoever makes the film, in the order of the library. */
export const allCategories = (): Of[] =>
  Object.entries(defaults.value.library.categories).map(([is, one]) => ({ is, ...one }));

/** What is given to make one of these out of that, which can be the usual thing for it. */
export function madeOf(name: string, of?: Of): { [arg: string]: Json } {
  const { kind, body } = kinds()[name] ?? {};
  const its = (name === of?.as && of.body) || body;
  return {
    ...(kind && { kind }),
    ...(its && { body: its as Json }),
    ...(of && { category: of.is }),
  };
}

/** What something can count as, and what it does, if only a newer version knows that. */
export function categories(is?: string): [is: string, name: string][] {
  const all = allCategories().map(({ is, one }): [string, string] => [is, one]);
  return !is || all.some(([one]) => one === is) ? all : [...all, [is, is]];
}
