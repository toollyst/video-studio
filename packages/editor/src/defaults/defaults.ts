import editor from "../../../../defaults/editor.json";
import files from "../../../../defaults/files.json";
import library from "../../../../defaults/library.json";
import marks from "../../../../defaults/marks.json";
import fresh from "../../../../defaults/new.json";
import nights from "../../../../defaults/nights.json";
import quality from "../../../../defaults/quality.json";
import work from "../../../../defaults/work.json";
import worlds from "../../../../defaults/worlds.json";
import { NAMES } from "../bridge/media/codec.ts";
import type { ForFiles, Level } from "../bridge/messages.ts";
import { Value } from "../bridge/watch.ts";
import { MY_OWN, OWN, wrongIn } from "../view/levels.ts";
import { ratioOf } from "../view/ratio.ts";

const texts = import.meta.glob<string>("../../../../defaults/projects/*.txt", {
  eager: true,
  query: "?raw",
  import: "default",
});
const projects = Object.fromEntries(
  Object.entries(texts).map(([path, text]) => [path.replace(/^.*\/|\.txt$/g, ""), text]),
);

/** How large a file becomes. */
export type FileSize = { bits: number; noise: number; coarse: number };
/** Something to make. One without a kind is empty, and gets what it is made of later. */
export type Made = { ko: string; kind?: string; body?: object };
export type Category = {
  one: string;
  /** What the group in the library is called. */
  many: string;
  ko: string;
  /** What stands for one of them until there is something better, and how large that is. */
  as?: string;
  body?: object;
};
export type Night = {
  label: string;
  says: string;
  name: string;
  up: number;
  aside: number;
  power: number;
  color: [number, number, number];
  moon: boolean;
  hour: number;
  haze: number;
  exposure?: number;
};
/**
 * What the sky at an hour can be made of. The rest of it is as the command `sky.setWorld` takes it.
 */
export type World = {
  label: string;
  says: string;
  suns: Record<string, object>;
  air?: object;
};

/**
 * What is done where nobody says anything, and which numbers stand behind a name. The engine knows
 * none of it: it takes numbers. All of this comes from the files in the folder `defaults`, and
 * whoever uses the app can have others.
 */
export type Defaults = {
  quality: {
    sets: Record<string, Level>;
    screen: string;
    screenWithoutCard: string;
    /** The same for the frames of files. */
    films: Record<string, ForFiles>;
    film: string;
    filmWithoutCard: string;
  };
  files: {
    sizes: Record<string, FileSize>;
    size: string;
    codec: string;
    sound: string;
    /** How many points the shorter side can have. */
    shorter: number[];
    /** The same for the size nearest to one that cannot be made, the best first. */
    nearest: number[];
  };
  new: typeof fresh;
  marks: typeof marks;
  /** How the program works, whatever the project is. */
  work: typeof work;
  editor: typeof editor;
  nights: Record<string, Night>;
  worlds: Record<string, World>;
  library: { kinds: Record<string, Made>; categories: Record<string, Category> };
  /** The commands that make a new project, as text. */
  projects: Record<string, string>;
};

export type Json = string | number | boolean | null | Json[] | { [name: string]: Json };
type Group = { [name: string]: Json };

/** What the command takes of a night. How it is called is nothing that the engine knows. */
export const lookOf = ({ label, says, ...numbers }: Night) => numbers;

/** As the app comes. */
export const APP = {
  quality,
  files,
  new: fresh,
  marks,
  work,
  editor,
  nights,
  worlds,
  library,
  projects,
} as unknown as Defaults;

/** Groups in which everybody can have more, each made like the others. */
const OPEN = new Set([
  "quality/sets",
  "quality/films",
  "files/sizes",
  "new/speeds",
  "marks/plan/colors",
  "editor/sensors",
  "nights",
  "worlds",
  "library/kinds",
  "library/categories",
  "projects",
]);
/** Lists that can have any length. */
const LISTS = new Set([
  "files/shorter",
  "files/nearest",
  "marks/paths/every",
  "new/shake/waves",
  "editor/lenses",
  "editor/ratios",
  "editor/guides/ratios",
  "editor/guides/safe",
  "editor/sizes",
]);
/** What only the engine can say something about. */
const ANY = /^(library\/[^/]+\/[^/]+\/body|worlds\/[^/]+)$/;

export const isGroup = (is: unknown): is is Group =>
  typeof is === "object" && is !== null && !Array.isArray(is);
export const isOpen = (path: string) => OPEN.has(path);
export const isAny = (path: string) => ANY.test(path);
const partOf = (path: string, name: string) => (path ? `${path}/${name}` : name);
const same = (a: Json | undefined, b: Json | undefined) => JSON.stringify(a) === JSON.stringify(b);

/** What stands there, or nothing. */
export function at(all: Json, path: string): Json | undefined {
  let is: Json | undefined = all;
  for (const name of path ? path.split("/") : []) {
    is = isGroup(is) && Object.hasOwn(is, name) ? is[name] : undefined;
  }
  return is;
}

/** One with everything that any of those in an open group has. */
export function likeOthers(path: string): Json | undefined {
  const up = path.slice(0, Math.max(0, path.lastIndexOf("/")));
  if (!isOpen(up)) {
    const above = up && likeOthers(up);
    return above ? at(above, path.slice(up.length + 1)) : at(APP as unknown as Json, path);
  }
  const all = Object.values(at(APP as unknown as Json, up) as Group);
  return all.every(isGroup) ? Object.assign({}, ...all) : all[0];
}

/** Whether something there can be left out, because one of the others has none. */
export function canMiss(path: string): boolean {
  const [name = "", one] = path.split("/").toReversed();
  const up = path.split("/").slice(0, -2).join("/");
  if (one === undefined || !isOpen(up)) return false;
  const all = Object.values(at(APP as unknown as Json, up) as Group);
  return all.some((is) => isGroup(is) && !Object.hasOwn(is, name));
}

/** Why this cannot stand there, when it cannot. */
function wrongAt(path: string, is: Json | undefined, like: Json | undefined): string | undefined {
  if (is === undefined) return canMiss(path) ? undefined : `"${path}" is missing`;
  if (like === undefined) return `nothing is called "${path}"`;
  if (isAny(path)) {
    if (!isGroup(is)) return `"${path}" is a group`;
    if (!path.startsWith("worlds/")) return;
    // These are for people, and the engine never sees them.
    const wrong = ["label", "says"].find((one) => typeof is[one] !== "string");
    return wrong && `"${path}/${wrong}" is a text`;
  }
  if (Array.isArray(like)) {
    const long = Array.isArray(is) && (LISTS.has(path) || is.length === like.length);
    if (long && is.every((one) => typeof one === typeof like[0])) return;
    return `"${path}" is a list like ${JSON.stringify(like)}`;
  }
  if (!isGroup(like)) {
    if (typeof is === typeof like) return;
    return `"${path}" is a ${typeof like}, such as ${JSON.stringify(like)}`;
  }
  if (!isGroup(is)) return `"${path}" is a group`;
  if (isOpen(path) && Object.keys(is).length === 0) return `there is nothing left in "${path}"`;
  for (const name of new Set([...Object.keys(is), ...(isOpen(path) ? [] : Object.keys(like))])) {
    const one = partOf(path, name);
    if (isOpen(path) && name.trim() !== name) {
      return `"${name}" cannot be a name in "${path}": it begins or ends with a space`;
    }
    const wrong = wrongAt(one, is[name], isOpen(path) ? likeOthers(one) : like[name]);
    if (wrong) return wrong;
  }
}

/** What two names have in common that nobody can tell apart in a list, however they are written. */
export const looksLike = (name: string) => name.trim().normalize("NFC").toLowerCase();

/** The name `wanted`, or one like it that nothing in there has yet. */
export function free(wanted: string, there: object): string {
  let name = wanted;
  for (let n = 2; Object.hasOwn(there, name); n++) name = `${wanted} ${n}`;
  return name;
}

/** Why these cannot be what is usual, when they cannot. */
export function wrongDefaults(all: Defaults): string | undefined {
  const wrong = wrongAt("", all as unknown as Json, APP as unknown as Json);
  if (wrong) return wrong;
  const { quality, files, library } = all;
  for (const [name, level] of [quality.sets, quality.films].flatMap(Object.entries)) {
    const why = wrongIn(level);
    if (why) return `${name}: ${why}`;
  }
  if ([quality.sets, quality.films, files.sizes].some((all) => Object.hasOwn(all, OWN))) {
    return `"${OWN}" is what numbers are called that are in no set, so none can have that name`;
  }
  const labels = (is: Record<string, { label?: string }>) =>
    Object.entries(is).map(([name, { label }]) => label ?? name);
  for (const names of [
    [...Object.keys(quality.sets), MY_OWN],
    [...Object.keys(quality.films), MY_OWN],
    [...Object.keys(files.sizes), MY_OWN],
    labels(all.nights),
    labels(all.worlds),
  ]) {
    const seen = new Map<string, string>();
    // What is given last is what somebody just named.
    for (const name of names.toReversed()) {
      const other = seen.get(looksLike(name));
      if (other === MY_OWN) return `"${name}" would look the same as numbers that are in no set`;
      if (other) return `"${other}" would look the same as "${name}" in the list`;
      seen.set(looksLike(name), name);
    }
  }
  for (const [name, { bits, noise, coarse }] of Object.entries(files.sizes)) {
    if (![bits, noise].every((is) => is > 0 && is <= 1000)) {
      return `${name}: "bits" and "noise" go from above 0 to 1000`;
    }
    if (!(coarse >= 0 && coarse <= 255)) return `${name}: "coarse" goes from 0 to 255`;
  }
  if ([...files.shorter, ...files.nearest].some((is) => !(Number.isInteger(is) && is > 1))) {
    return '"files/shorter" and "files/nearest" have whole numbers of points, from 2 on';
  }
  const codecs: string[] = ["any", ...NAMES];
  if (!codecs.includes(files.codec)) return `"files/codec" is one of ${codecs.join(", ")}`;
  if (!["AAC", "FLAC"].includes(files.sound)) return '"files/sound" is one of AAC, FLAC';
  const { shots, start, lampEnds, lenses, ratios, sensors, sizes } = all.editor;
  const lengths = [
    shots.first,
    shots.next,
    start.far,
    start.lens,
    lampEnds,
    all.editor.moreTime,
    ...Object.values(all.editor.trim),
    ...lenses,
  ];
  if (
    ![...lengths, ...start.sensor, ...[...Object.values(sensors), ...sizes].flat()].every(
      (is) => is > 0,
    )
  ) {
    return 'lengths, sizes, lenses and sensors in "editor" are more than 0';
  }
  const { ghosts, snap, aside, hand } = all.editor;
  const isWhole = (is: number, most: number) => Number.isInteger(is) && is >= 1 && is <= most;
  if (!isWhole(ghosts.count, 10)) return '"editor/ghosts/count" goes from 1 to 10';
  if (!isWhole(ghosts.every, 240)) return '"editor/ghosts/every" goes from 1 to 240';
  if (!(snap.grid >= 0 && snap.grid <= 100)) return '"editor/snap/grid" goes from 0 to 100';
  if (!(hand.away >= 1 && hand.away <= 1000)) return '"editor/hand/away" goes from 1 to 1000';
  if (!(hand.time >= 0 && hand.time <= 100)) return '"editor/hand/time" goes from 0 to 100';
  const { wide, rests } = all.editor.twoUp;
  if (!isWhole(wide, 16384)) return '"editor/twoUp/wide" goes from 1 to 16384';
  if (!(rests >= 0 && rests <= 10)) return '"editor/twoUp/rests" goes from 0 to 10';
  if (!isWhole(all.editor.trim.far, 1000)) return '"editor/trim/far" goes from 1 to 1000';
  if (!(all.editor.fastest >= 1)) return '"editor/fastest" is 1 or more';
  if (!(aside.tilt >= 0 && aside.tilt <= 89)) return '"editor/aside/tilt" goes from 0 to 89';
  for (const { along, end } of Object.values(all.editor.sounds)) {
    if (!["film", "shot", "scene"].includes(along)) {
      return '"along" in "editor/sounds" is one of film, shot, scene';
    }
    if (!["goOn", "cut", "next"].includes(end)) {
      return '"end" in "editor/sounds" is one of goOn, cut, next';
    }
  }
  if (!ratios.every((is) => ratioOf(is))) return '"editor/ratios" has some like "16:9" or "2.39"';
  const kinds = Object.values(library.categories).map(({ as }) => as);
  const names: [string | undefined, object, string][] = [
    [quality.screen, quality.sets, "quality/sets"],
    [quality.screenWithoutCard, quality.sets, "quality/sets"],
    [quality.film, quality.films, "quality/films"],
    [quality.filmWithoutCard, quality.films, "quality/films"],
    [files.size, files.sizes, "files/sizes"],
    [all.new.world, all.worlds, "worlds"],
    ...kinds.map((as): [string | undefined, object, string] => [
      as,
      library.kinds,
      "library/kinds",
    ]),
  ];
  const lost = names.find(([name, all]) => name !== undefined && !Object.hasOwn(all, name));
  if (lost) return `"${lost[0]}" is not in "${lost[2]}", and something needs it`;
}

/** What is different, by name. What is gone is nothing. RFC 7386 calls that a merge patch. */
export function difference(from: Group, to: Group): Group {
  const all: Group = {};
  for (const name of new Set([...Object.keys(from), ...Object.keys(to)])) {
    const [was, is] = [from[name], to[name]];
    if (is === undefined) all[name] = null;
    else if (isGroup(was) && isGroup(is)) {
      const less = difference(was, is);
      if (Object.keys(less).length > 0) all[name] = less;
    } else if (!same(was, is)) all[name] = is;
  }
  return all;
}

/** The same with these differences. */
export function changed(from: Group, by: Group): Group {
  const all = { ...from };
  for (const [name, is] of Object.entries(by)) {
    const was = all[name];
    if (is === null) delete all[name];
    else all[name] = isGroup(is) ? changed(isGroup(was) ? was : {}, is) : is;
  }
  return all;
}

const KEY = "kopfkino.defaults";

/**
 * One in an open group with all that the app gave such ones since it was kept. Where its own are
 * different it is as in the first of them.
 */
function upToDate(above: string, one: Json): Json {
  if (!isOpen(above) || !isGroup(one)) return one;
  const all = Object.values(at(APP as unknown as Json, above) as Group).filter(isGroup);
  const [first = {}] = all;
  const anew = Object.entries(first).filter(([name]) =>
    all.every((like) => Object.hasOwn(like, name)),
  );
  return { ...Object.fromEntries(anew), ...one };
}

/**
 * What a file says, with everything that is there today and that it says nothing of. It can come
 * from a time when the app had less.
 */
export function asToday(path: string, is: Json): Json {
  if (!isGroup(is) || isAny(path)) return is;
  const all = Object.entries(is).map(([name, one]): [string, Json] => {
    return [name, asToday(partOf(path, name), upToDate(path, one))];
  });
  const like = isOpen(path) ? undefined : likeOthers(path);
  const more = Object.entries(isGroup(like) ? like : {}).filter(
    ([name]) => !Object.hasOwn(is, name) && !canMiss(partOf(path, name)),
  );
  return Object.fromEntries([...all, ...more]);
}

/** As much of these differences as can be. What cannot be any more takes nothing else with it. */
function fitting(all: Group, own: Group, above: string[] = []): Group {
  let is = all;
  // What needs a name can stand before that name.
  for (const _ of [1, 2]) {
    for (const [name, one] of Object.entries(own)) {
      const path = [...above, name];
      const isNew = at(APP as unknown as Json, path.join("/")) === undefined;
      const whole = isNew ? upToDate(above.join("/"), one) : one;
      const only = path.reduceRight<Json>((is, name) => ({ [name]: is }), whole) as Group;
      const next = changed(is, only);
      if (!wrongDefaults(next as unknown as Defaults)) is = next;
      else if (isGroup(one)) is = fitting(is, one, path);
    }
  }
  return is;
}

/** Files had one quality without a name once. Whoever had an own one still makes files with it. */
export function withNames(own: Group): Group {
  const { quality } = own;
  if (!isGroup(quality) || !isGroup(quality.files)) return own;
  const { files, ...rest } = quality;
  const { films: named } = APP.quality;
  const films = { ...named, Mine: { ...named.draft, ...files } } as unknown as Group;
  return { ...own, quality: { films, film: "Mine", filmWithoutCard: "Mine", ...rest } };
}

/** What was there when somebody looked last, as it is written. */
let text: string | null = null;

/** Those that were kept on this device. What they do not say is as the app has it today. */
function kept(): Defaults {
  try {
    text = localStorage.getItem(KEY);
    const own: Json = JSON.parse(text ?? "{}");
    if (isGroup(own) && Object.keys(own).length > 0) {
      return fitting(APP as unknown as Group, withNames(own)) as unknown as Defaults;
    }
  } catch {
    // Then it is as the app comes.
  }
  return APP;
}

export const defaults = new Value(kept());

/** Takes what somebody changed in another window since. Says whether there was anything. */
export function hearOthers(): boolean {
  try {
    if (localStorage.getItem(KEY) === text) return false;
  } catch {
    return false;
  }
  defaults.value = kept();
  return true;
}

/** A color as a page takes it: red, green and blue from 0 to 1. */
export const cssOf = (color: number[]) => `rgb(${color.map((x) => Math.round(x * 255)).join(" ")})`;

/** All with something else there, or without it when that is nothing. */
export function withDefault(path: string, is: Json | undefined): Defaults {
  const isNew = at(defaults.value as unknown as Json, path) === undefined;
  const above = path.slice(0, Math.max(0, path.lastIndexOf("/")));
  const whole = isNew && is !== undefined ? upToDate(above, is) : is;
  const put = (all: Json | undefined, [name = "", ...rest]: string[]): Json => {
    const group: Group = isGroup(all) ? { ...all } : {};
    const next = rest.length > 0 ? put(group[name], rest) : whole;
    if (next === undefined) delete group[name];
    else group[name] = next;
    return group;
  };
  return put(defaults.value as unknown as Json, path.split("/")) as unknown as Defaults;
}

/** From now on it is so, also the next time. */
export function keepDefaults(all: Defaults): void {
  const own = difference(APP as unknown as Group, all as unknown as Group);
  try {
    const next = Object.keys(own).length > 0 ? JSON.stringify(own) : null;
    if (next === null) localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, next);
    text = next;
  } catch {
    // Some browsers do not let a page keep anything. Then it is only so until it is closed.
  }
  // One that was typed back is as the app has it, and not another one that says the same.
  defaults.value = Object.keys(own).length > 0 ? all : APP;
}
