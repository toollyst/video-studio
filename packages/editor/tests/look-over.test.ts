import { createHash } from "node:crypto";
import { expect, test } from "vitest";
import { type LooksOver, lookOver, PIECE } from "../src/bridge/media/whole.ts";

const sumOf = (bytes: Uint8Array) => createHash("sha256").update(bytes).digest("hex");
const bytes = (size: number, of: number) => new Uint8Array(size).fill(of);

type Found = Parameters<LooksOver["found"]>;

/** Looks over these files, and says what was found and how large each piece was. */
async function look(
  all: string[][],
  files: Record<string, Uint8Array<ArrayBuffer> | Error>,
  how: Partial<LooksOver> = {},
) {
  const found: Found[] = [];
  const pieces: number[] = [];
  const count = { open: 0 };
  await lookOver(all, {
    file: async (path) => {
      const file = files[path];
      if (file instanceof Error) throw file;
      return file && new Blob([file]);
    },
    rest: async () => true,
    read: async () => {
      count.open++;
      let hash = createHash("sha256");
      return {
        ask: async (ask) => {
          if (typeof ask === "string" || !("adds" in ask))
            throw new Error("This is another question");
          pieces.push(ask.adds.size);
          hash.update(new Uint8Array(await ask.adds.arrayBuffer()));
          if (!ask.last) return { sum: "" };
          const sum = hash.digest("hex");
          hash = createHash("sha256");
          return { sum };
        },
        close: () => count.open--,
      };
    },
    found: (...what) => found.push(what),
    ...how,
  });
  // Whatever happens, nobody is left behind that still reads.
  expect(count.open).toBe(0);
  return { found, pieces };
}

test("a file that is what it was is found wherever it is", async () => {
  const [right, other] = [bytes(9, 1), bytes(9, 2)];
  const is = sumOf(right);
  const files = { "a.wav": other, "a.mp3": right };
  const { found } = await look([[is, "a.ogg", "a.wav", "a.mp3"]], files);
  expect(found).toEqual([[is, "a.mp3", is, ""]]);
});

test("another file is told with what it is, and one that is not there without a path", async () => {
  const other = bytes(9, 2);
  const files = { "a.wav": other, "c.wav": new Error("the disk is gone") };
  const { found } = await look([["a", "a.wav"], ["b", "b.wav"], ["c", "c.wav"], ["d"]], files);
  expect(found).toEqual([
    ["a", "a.wav", sumOf(other), ""],
    ["b", undefined, undefined, ""],
    ["c", "c.wav", undefined, "the disk is gone"],
    ["d", undefined, undefined, ""],
  ]);
});

test("a large file is read in pieces", async () => {
  const sizes = [PIECE, PIECE + 1, 2 * PIECE, 2 * PIECE + 5];
  const files = Object.fromEntries(sizes.map((size, n) => [`${n}`, bytes(size, n)]));
  const all = Object.entries(files).map(([path, file]) => [sumOf(file), path]);
  const { found, pieces } = await look(all, files);
  expect(found.map(([asset, , sum]) => asset === sum)).toEqual([true, true, true, true]);
  // The first one is not larger than a piece, and the browser does it.
  expect(pieces).toEqual([PIECE, 1, PIECE, PIECE, PIECE, PIECE, 5]);
});

test("nothing is said once nobody wants it, and when the code for it does not come", async () => {
  const large = bytes(PIECE + 1, 1);
  const files = { a: bytes(3, 1), b: large, c: bytes(3, 2) };
  const all = [
    ["a", "a"],
    ["b", "b"],
    ["c", "c"],
  ];
  // It ends in the middle of the large one.
  let left = 4;
  const { found, pieces } = await look(all, files, { rest: async () => left-- > 0 });
  expect([found.map(([asset]) => asset), pieces]).toEqual([["a"], [PIECE]]);
  const none = await look(all, files, { read: () => Promise.reject(new Error("no network")) });
  expect(none.found.map(([asset]) => asset)).toEqual(["a"]);
});

test("a piece that cannot be read is told, and the next file is begun anew", async () => {
  const large = bytes(PIECE + 1, 1);
  const after = bytes(PIECE + 2, 3);
  let asked = 0;
  const closed: number[] = [];
  const read = async () => ({
    ask: async () => {
      if (asked++ === 0) throw new Error("the file changed");
      return { sum: "right" };
    },
    close: () => closed.push(asked),
  });
  const { found } = await look(
    [
      ["a", "a"],
      ["b", "b"],
    ],
    { a: large, b: after },
    { read },
  );
  expect(found).toEqual([
    ["a", "a", undefined, "the file changed"],
    ["b", "b", "right", ""],
  ]);
  expect(closed).toEqual([1, 3]);
});
