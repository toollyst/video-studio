import type { ProjectFile } from "./messages.ts";

const CRCS = Uint32Array.from({ length: 256 }, (_, n) => {
  let crc = n;
  for (let bit = 0; bit < 8; bit++) crc = crc & 1 ? (crc >>> 1) ^ 0xedb88320 : crc >>> 1;
  return crc;
});

export function crc32(bytes: Uint8Array): number {
  let crc = ~0;
  for (const byte of bytes) crc = (CRCS[(crc ^ byte) & 255] ?? 0) ^ (crc >>> 8);
  return ~crc >>> 0;
}

/** Little-endian numbers, each with how many bytes it has. */
function numbers(...all: [value: number, bytes: 2 | 4][]): Uint8Array {
  const parts = all.flatMap(([value, bytes]) =>
    Array.from({ length: bytes }, (_, at) => (value >>> (8 * at)) & 255),
  );
  return Uint8Array.from(parts);
}

/** A zip that files are put into as they are. There is no clock in it. */
export class Zip {
  #files: Uint8Array[] = [];
  #list: Uint8Array[] = [];
  #count = 0;
  /** How long the files are with all that stands before them, and how long the list is. */
  #at = 0;
  #listed = 0;

  /** How many bytes all of it has. */
  get size(): number {
    return this.#at + this.#listed + 22;
  }

  add({ path, bytes }: ProjectFile, crc = crc32(bytes)): void {
    const name = new TextEncoder().encode(path);
    const about = numbers(
      [20, 2], // the version that can read it
      [0x800, 2], // names are UTF-8
      [0, 2], // stored
      [0, 2],
      [0x21, 2], // 1980-01-01
      [crc, 4],
      [bytes.length, 4],
      [bytes.length, 4],
      [name.length, 2],
      [0, 2],
    );
    this.#list.push(numbers([0x02014b50, 4], [20, 2]), about);
    this.#list.push(numbers([0, 2], [0, 2], [0, 2], [0, 4], [this.#at, 4]), name);
    this.#files.push(numbers([0x04034b50, 4]), about, name, bytes);
    this.#at += 4 + about.length + name.length + bytes.length;
    this.#listed += 6 + about.length + 14 + name.length;
    this.#count++;
  }

  /** The file, in parts. */
  finish(): Uint8Array<ArrayBuffer>[] {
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
    return [...this.#files, ...this.#list, end] as Uint8Array<ArrayBuffer>[];
  }
}

/** All of these files, by the code of the letters of their names. They always give the same. */
export function zip(files: ProjectFile[]): Uint8Array<ArrayBuffer>[] {
  const all = new Zip();
  for (const file of files.toSorted((a, b) => (a.path < b.path ? -1 : 1))) all.add(file);
  return all.finish();
}
