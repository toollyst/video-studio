import type { ProjectFile } from "./messages.ts";

const CRCS = Uint32Array.from({ length: 256 }, (_, n) => {
  let crc = n;
  for (let bit = 0; bit < 8; bit++) crc = crc & 1 ? (crc >>> 1) ^ 0xedb88320 : crc >>> 1;
  return crc;
});

function crc32(bytes: Uint8Array): number {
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

/**
 * Puts files into a zip as they are, by the code of the letters of their names. The same files
 * always give the same bytes: there is no clock in it.
 */
export function zip(files: ProjectFile[]): Uint8Array<ArrayBuffer>[] {
  const sorted = files.toSorted((a, b) => (a.path < b.path ? -1 : 1));
  const [out, list]: [Uint8Array[], Uint8Array[]] = [[], []];
  const size = (all: Uint8Array[]) => all.reduce((sum, { length }) => sum + length, 0);
  let at = 0;
  for (const { path, bytes } of sorted) {
    const name = new TextEncoder().encode(path);
    const about = numbers(
      [20, 2], // the version that can read it
      [0x800, 2], // names are UTF-8
      [0, 2], // stored
      [0, 2],
      [0x21, 2], // 1980-01-01
      [crc32(bytes), 4],
      [bytes.length, 4],
      [bytes.length, 4],
      [name.length, 2],
      [0, 2],
    );
    list.push(numbers([0x02014b50, 4], [20, 2]), about);
    list.push(numbers([0, 2], [0, 2], [0, 2], [0, 4], [at, 4]), name);
    const file = [numbers([0x04034b50, 4]), about, name, bytes];
    out.push(...file);
    at += size(file);
  }
  const count = sorted.length;
  const end = numbers(
    [0x06054b50, 4],
    [0, 2],
    [0, 2],
    [count, 2],
    [count, 2],
    [size(list), 4],
    [at, 4],
    [0, 2],
  );
  return [...out, ...list, end] as Uint8Array<ArrayBuffer>[];
}
