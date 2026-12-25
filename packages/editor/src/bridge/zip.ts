import { whatOf } from "./disk.ts";
import type { Assets, Packed, ProjectFile, Unread } from "./messages.ts";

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
 * was taken back.
 */
export async function pack(
  files: ProjectFile[],
  { all, lost }: Assets,
): Promise<{ parts: Parts; left: string[] }> {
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
  return { parts: packed.parts, left };
}
