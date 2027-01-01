import { inflateRawSync } from "node:zlib";
import type { File } from "./bc-editor.ts";

/** Every file of a ZIP. */
export function unzip({ bytes }: File): File[] {
  let end = bytes.length - 22;
  while (end >= 0 && bytes.readUInt32LE(end) !== 0x06054b50) end--;
  if (end < 0) throw new Error("no ZIP");
  const files: File[] = [];
  let at = bytes.readUInt32LE(end + 16);
  for (let left = bytes.readUInt16LE(end + 10); left > 0; left--) {
    const [packed, names, extra, note] = [20, 28, 30, 32].map((o) =>
      o === 20 ? bytes.readUInt32LE(at + o) : bytes.readUInt16LE(at + o),
    ) as [number, number, number, number];
    const name = bytes.toString("utf8", at + 46, at + 46 + names);
    const head = bytes.readUInt32LE(at + 42);
    const from = head + 30 + bytes.readUInt16LE(head + 26) + bytes.readUInt16LE(head + 28);
    const inside = bytes.subarray(from, from + packed);
    if (!name.endsWith("/"))
      files.push({ name, bytes: bytes.readUInt16LE(at + 10) ? inflateRawSync(inside) : inside });
    at += 46 + names + extra + note;
  }
  return files.sort((a, b) => (a.name < b.name ? -1 : 1));
}

export const sizeOfPng = ({ bytes }: File) => [bytes.readUInt32BE(16), bytes.readUInt32BE(20)];

const RATE = 48_000;
/** A WAV file with one tone, as loud all the time, or with silence at its end. */
export function tone(name: string, seconds: number, loud = 0.25, high = 440): File {
  const count = Math.round(seconds * RATE);
  const bytes = Buffer.alloc(44 + count * 4);
  bytes.write("RIFF");
  bytes.writeUInt32LE(36 + count * 4, 4);
  bytes.write("WAVEfmt ", 8);
  bytes.writeUInt32LE(16, 16);
  bytes.writeUInt16LE(1, 20);
  bytes.writeUInt16LE(2, 22);
  bytes.writeUInt32LE(RATE, 24);
  bytes.writeUInt32LE(RATE * 4, 28);
  bytes.writeUInt16LE(4, 32);
  bytes.writeUInt16LE(16, 34);
  bytes.write("data", 36);
  bytes.writeUInt32LE(count * 4, 40);
  for (let i = 0; i < count; i++) {
    const is = Math.round(Math.sin((2 * Math.PI * high * i) / RATE) * loud * 32767);
    bytes.writeInt16LE(is, 44 + i * 4);
    bytes.writeInt16LE(is, 46 + i * 4);
  }
  return { name, bytes };
}

export type Heard = { seconds: number; loud: (from: number, to: number) => number };
/** How loud a WAV file is between two moments, as the root of the mean square. */
export function hear(bytes: Buffer): Heard {
  let [at, channels, rate, bits, kind] = [12, 2, RATE, 16, 1];
  while (at + 8 <= bytes.length) {
    const id = bytes.toString("latin1", at, at + 4);
    const long = bytes.readUInt32LE(at + 4);
    if (id === "fmt ") {
      kind = bytes.readUInt16LE(at + 8);
      channels = bytes.readUInt16LE(at + 10);
      rate = bytes.readUInt32LE(at + 12);
      bits = bytes.readUInt16LE(at + 22);
      if (kind === 0xfffe) kind = bytes.readUInt16LE(at + 32);
    }
    if (id === "data") {
      const step = (bits / 8) * channels;
      const data = bytes.subarray(at + 8, at + 8 + long);
      const count = Math.floor(data.length / step);
      const one = (i: number) =>
        kind === 3
          ? data.readFloatLE(i * step)
          : data.readIntLE(i * step, bits / 8) / 2 ** (bits - 1);
      const loud = (from: number, to: number) => {
        let [sum, n] = [0, 0];
        for (let i = Math.round(from * rate); i < Math.min(count, to * rate); i++, n++)
          sum += one(i) ** 2;
        return n ? Math.sqrt(sum / n) : 0;
      };
      return { seconds: count / rate, loud };
    }
    at += 8 + long + (long % 2);
  }
  throw new Error("no WAV");
}
