import { deflateRawSync } from "node:zlib";
import { expect, test } from "vitest";
import { crc32, unzip, zip } from "../src/bridge/keep/zip.ts";

const text = (bytes: Uint8Array) => new TextDecoder().decode(bytes);
const bytes = (text: string) => new TextEncoder().encode(text);

test("what is put into a zip comes out of it", async () => {
  const files = [
    { path: "a/ö.json", bytes: bytes('{"a":1}') },
    { path: "b.txt", bytes: bytes("") },
  ];
  const { parts } = await zip(files);
  const all = await unzip(new Blob(parts));
  expect(all.map(({ path, bytes }) => [path, text(bytes)])).toEqual([
    ["a/ö.json", '{"a":1}'],
    ["b.txt", ""],
  ]);
  // Not all of it, something else, and one letter that is another one.
  const whole = new Uint8Array(await new Blob(parts).arrayBuffer());
  const broken = whole.slice();
  const at = text(whole).indexOf('{"a":1}');
  broken[at + 1] = 0x41 + (broken[at + 1] ?? 0);
  for (const wrong of [whole.slice(40), whole.slice(0, -30), bytes("{}"), broken]) {
    await expect(unzip(new Blob([wrong]))).rejects.toThrow();
  }
});

test("a zip that another program made smaller is read too", async () => {
  const is = bytes("again and again and again and again");
  const small = deflateRawSync(is);
  const { parts } = await zip([{ path: "x.txt", bytes: small }]);
  const all = new Uint8Array(await new Blob(parts).arrayBuffer());
  const view = new DataView(all.buffer);
  const list = view.getUint32(all.length - 6, true);
  view.setUint16(list + 10, 8, true);
  view.setUint32(list + 16, crc32(is), true);
  view.setUint32(list + 24, is.length, true);
  const [one] = await unzip(new Blob([all]));
  expect(one && text(one.bytes)).toBe("again and again and again and again");
});
