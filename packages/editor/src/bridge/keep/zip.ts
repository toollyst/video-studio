import type { Assets, Packed, ProjectFile, Unread } from "../messages.ts";
import { whatOf } from "./disk.ts";

/** How many files and bytes a zip can hold. Its numbers are not longer. */
export const ZIP = { files: 0xffff, bytes: 0xffffffff };

const CRCS = Uint32Array.from({ length: 256 }, (_, n) => {
  let crc = n;
  for (let bit = 0; bit < 8; bit++) crc = crc & 1 ? (crc >>> 1) ^ 0xedb88320 : crc >>> 1;
  return crc;
});

/** `before` is that of the bytes that come before these. */
export function crc32(bytes: Uint8Array, before = 0): number {
  let crc = ~before;
  for (const byte of bytes) crc = (CRCS[(crc ^ byte) & 255] ?? 0) ^ (crc >>> 8);
  return ~crc >>> 0;
}

/** Of a file that does not have to be in the memory. */
async function crcOf(bytes: Uint8Array | Blob): Promise<number> {
  if (!(bytes instanceof Blob)) return crc32(bytes);
  let crc = 0;
  const reader = bytes.stream().getReader();
  for (let next = await reader.read(); !next.done; next = await reader.read()) {
    crc = crc32(next.value, crc);
  }
  return crc;
}

const sizeOf = (bytes: Uint8Array | Blob) => (bytes instanceof Blob ? bytes.size : bytes.length);

/** Little-endian numbers, each with how many bytes it has. */
function numbers(...all: [value: number, bytes: 2 | 4][]): Uint8Array {
  const parts = all.flatMap(([value, bytes]) =>
    Array.from({ length: bytes }, (_, at) => (value >>> (8 * at)) & 255),
  );
  return Uint8Array.from(parts);
}

/** A zip that files are put into as they are. There is no clock in it. */
export class Zip {
  #files: (Uint8Array | Blob)[] = [];
  #list: Uint8Array[] = [];
  #count = 0;
  /** How long the files are with all that stands before them, and how long the list is. */
  #at = 0;
  #listed = 0;

  /** How many bytes all of it has. */
  get size(): number {
    return this.#at + this.#listed + 22;
  }

  add({ path, bytes }: Packed, crc: number): void {
    const [name, size] = [new TextEncoder().encode(path), sizeOf(bytes)];
    if (this.#count === ZIP.files) throw new Error(`a zip holds up to ${ZIP.files} files`);
    const about = numbers(
      [20, 2], // the version that can read it
      [0x800, 2], // names are UTF-8
      [0, 2], // stored
      [0, 2],
      [0x21, 2], // 1980-01-01
      [crc, 4],
      [size, 4],
      [size, 4],
      [name.length, 2],
      [0, 2],
    );
    this.#list.push(numbers([0x02014b50, 4], [20, 2]), about);
    this.#list.push(numbers([0, 2], [0, 2], [0, 2], [0, 4], [this.#at, 4]), name);
    this.#files.push(numbers([0x04034b50, 4]), about, name, bytes);
    this.#at += 4 + about.length + name.length + size;
    this.#listed += 6 + about.length + 14 + name.length;
    this.#count++;
    if (this.size > ZIP.bytes) throw new Error("it is more than 4 GB, too much for a zip");
  }

  /** The file, in parts. */
  finish(): (Uint8Array<ArrayBuffer> | Blob)[] {
    const end = numbers(
      [0x06054b50, 4],
      [0, 2],
      [0, 2],
      [this.#count, 2],
      [this.#count, 2],
      [this.#listed, 4],
      [this.#at, 4],
      [0, 2],
    );
    return [...this.#files, ...this.#list, end] as (Uint8Array<ArrayBuffer> | Blob)[];
  }
}

type Parts = (Uint8Array<ArrayBuffer> | Blob)[];

/** What is in a zip, also in one that another program made. Folders are left out. */
export async function unzip(file: Blob): Promise<{ path: string; bytes: Uint8Array }[]> {
  const bytes = new Uint8Array(await file.arrayBuffer());
  const is = new DataView(bytes.buffer);
  const no = () => new Error("this is no zip, or not all of it is there");
  // Its list is at the end, before a few words that somebody can have added.
  let end = bytes.length - 22;
  while (end >= 0 && is.getUint32(end, true) !== 0x06054b50) end--;
  if (end < 0) throw no();
  let at = is.getUint32(end + 16, true);
  const all: { path: string; bytes: Uint8Array }[] = [];
  try {
    for (let left = is.getUint16(end + 10, true); left > 0; left--) {
      if (is.getUint32(at, true) !== 0x02014b50) throw no();
      const how = is.getUint16(at + 10, true);
      const [crc, small, size] = [16, 20, 24].map((to) => is.getUint32(at + to, true));
      const [name = 0, more = 0, said = 0] = [28, 30, 32].map((to) => is.getUint16(at + to, true));
      const path = new TextDecoder().decode(bytes.subarray(at + 46, at + 46 + name));
      const head = is.getUint32(at + 42, true);
      const from = head + 30 + is.getUint16(head + 26, true) + is.getUint16(head + 28, true);
      at += 46 + name + more + said;
      if (path.endsWith("/")) continue;
      const kept = bytes.subarray(from, from + (small ?? 0));
      if (how !== 0 && how !== 8) throw new Error(`"${path}" is packed in a way nobody knows here`);
      const open = () =>
        new Blob([kept]).stream().pipeThrough(new DecompressionStream("deflate-raw"));
      const one = how === 0 ? kept : new Uint8Array(await new Response(open()).arrayBuffer());
      if (one.length !== size || crc32(one) !== crc) throw new Error(`"${path}" is broken`);
      all.push({ path, bytes: one });
    }
  } catch (error) {
    throw error instanceof RangeError ? no() : error;
  }
  return all;
}

/**
 * All of these files, by the code of the letters of their names. They always give the same. Those
 * that cannot be read are not in it.
 */
export async function zip(files: Packed[]): Promise<{ parts: Parts; lost: Unread[] }> {
  const [all, lost]: [Zip, Unread[]] = [new Zip(), []];
  for (const file of files.toSorted((a, b) => (a.path < b.path ? -1 : 1))) {
    const { path } = file;
    const crc = await crcOf(file.bytes).catch(
      (error) => void lost.push({ path, why: whatOf(error) }),
    );
    if (crc !== undefined) all.add(file, crc);
  }
  return { parts: all.finish(), lost };
}

/** What files in `assets/` are called by: what is in them. */
const hashOf = (path: string) => path.slice(path.lastIndexOf("/") + 1).split(".", 1)[0] ?? "";

const HASH = /^[0-9a-f]{64}$/;

/** What people call something in the records, and its files by their hash. */
type Named = { name: string; hashes: string[] };

/** All that has files: those with one by its hash, and data, which has many pieces, by its id. */
function named(records: string[]): Map<string, Named> {
  const all = new Map<string, Named>();
  const add = (key: string, name: unknown, files: unknown[]) => {
    const hashes = files.filter((is) => typeof is === "string").filter((is) => HASH.test(is));
    const called = all.get(key)?.name || (typeof name === "string" ? name : "");
    if (hashes.length > 0) all.set(key, { name: called, hashes });
  };
  const look = (_: string, is: unknown): unknown => {
    const { asset, id, name, parts } = (is ?? {}) as { [key: string]: unknown };
    if (typeof asset === "string") add(asset, name, [asset]);
    if (typeof id === "string" && Array.isArray(parts)) {
      add(
        id,
        name,
        parts.map((part) => part?.hash),
      );
    }
    return is;
  };
  for (const line of records.flatMap((text) => [text, ...text.split("\n")])) {
    try {
      JSON.parse(line, look);
    } catch {
      // Some have one record on every line, and others are no JSON.
    }
  }
  return all;
}

/**
 * A whole project as one file. `left` is what should be in there and is not, by name and with the
 * reason, and pieces of the same data together. Files that no record names are left over from what
 * was taken back. `has` says whether what a file of the project is called is in there.
 */
export async function pack(
  files: ProjectFile[],
  { all, lost }: Assets,
): Promise<{ parts: Parts; left: string[]; has: (path: string) => boolean }> {
  const text = new TextDecoder();
  const records = files.map(({ bytes }) => text.decode(bytes));
  const hashes = new Set(records.flatMap((text) => text.match(/[0-9a-f]{64}/g) ?? []));
  const used = all.filter(({ path }) => hashes.has(hashOf(path)));
  const packed = await zip([...files, ...used]);
  const whys = new Map([...lost, ...packed.lost].map(({ path, why }) => [hashOf(path), why]));
  const there = new Set(used.map(({ path }) => hashOf(path)).filter((hash) => !whys.has(hash)));
  // When nobody can say what is in `assets` at all, that is why.
  const none = whys.get("assets") ?? "its file is missing";
  const left: string[] = [];
  for (const [key, { name, hashes }] of named(records)) {
    const gone = new Map<string, number>();
    for (const hash of hashes.filter((hash) => !there.has(hash))) {
      const why = whys.get(hash) ?? none;
      gone.set(why, (gone.get(why) ?? 0) + 1);
    }
    const pieces = (count: number) => ` (${count} of its ${hashes.length} pieces)`;
    const say = [...gone].map(([why, count]) => why + (HASH.test(key) ? "" : pieces(count)));
    if (say.length > 0) left.push(`${name || key}: ${say.join(", ")}`);
  }
  return { parts: packed.parts, left, has: (path) => there.has(hashOf(path)) };
}
