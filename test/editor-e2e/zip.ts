import { inflateRawSync } from "node:zlib";

/** What is in a ZIP file, by name. */
export function unzip(all: Buffer): Map<string, Buffer> {
  const end = all.lastIndexOf(Buffer.from("PK\x05\x06", "latin1"));
  const files = new Map<string, Buffer>();
  let at = all.readUInt32LE(end + 16);
  for (let i = all.readUInt16LE(end + 10); i > 0; i--) {
    const [size, name, extra, note] = [
      all.readUInt32LE(at + 20),
      all.readUInt16LE(at + 28),
      all.readUInt16LE(at + 30),
      all.readUInt16LE(at + 32),
    ];
    const from = all.readUInt32LE(at + 42);
    const begin = from + 30 + all.readUInt16LE(from + 26) + all.readUInt16LE(from + 28);
    const data = all.subarray(begin, begin + size);
    files.set(
      all.toString("utf8", at + 46, at + 46 + name),
      all.readUInt16LE(at + 10) ? inflateRawSync(data) : data,
    );
    at += 46 + name + extra + note;
  }
  return files;
}
