import { expect, test } from "vitest";
import { BrowserDisk, readLast, writeLast } from "../src/bridge/browser.ts";
import { JOURNAL, NEW, type Write } from "../src/bridge/disk.ts";

/** The files inside a browser that is gone after so many more things were done to them. */
class Inside {
  left = Number.POSITIVE_INFINITY;
  readonly all: Map<string, Uint8Array>;

  constructor(all = new Map<string, Uint8Array>()) {
    this.all = all;
  }

  /** Does as much of it as there is still time for. */
  #part(length: number): number {
    if (this.left <= 0) throw new Error("the page is gone");
    if (--this.left > 0) return length;
    return length >> 1;
  }

  #file(path: string): object {
    const { all } = this;
    const change = (bytes: Uint8Array, at: number) => {
      const old = all.get(path) ?? new Uint8Array();
      const now = new Uint8Array(Math.max(old.length, at + bytes.length));
      now.set(old);
      now.set(bytes, at);
      all.set(path, now);
    };
    const open = {
      write: (bytes: Uint8Array, { at }: { at: number }) => {
        const length = this.#part(bytes.length);
        change(bytes.subarray(0, length), at);
        if (this.left <= 0) throw new Error("the page is gone");
        return bytes.length;
      },
      truncate: () => {
        this.#part(0);
        all.set(path, new Uint8Array());
      },
      flush: () => this.#part(0),
      close: () => {},
    };
    return {
      getFile: async () => new File([(all.get(path) ?? new Uint8Array()) as BlobPart], "it"),
      createSyncAccessHandle: async () => open,
    };
  }

  folder(inside = ""): FileSystemDirectoryHandle {
    const { all } = this;
    const gone = () => Object.assign(new Error("not there"), { name: "NotFoundError" });
    const folder = {
      getDirectoryHandle: async (name: string) => this.folder(`${inside}${name}/`),
      getFileHandle: async (name: string, how?: { create: boolean }) => {
        const path = inside + name;
        if (!all.has(path)) {
          if (!how?.create) throw gone();
          this.#part(0);
          all.set(path, new Uint8Array());
        }
        return this.#file(path);
      },
      removeEntry: async (name: string) => {
        this.#part(0);
        if (!all.delete(inside + name)) throw gone();
      },
      keys: async function* () {
        for (const path of [...all.keys()]) {
          if (path.startsWith(inside)) yield path.slice(inside.length);
        }
      },
    };
    return folder as unknown as FileSystemDirectoryHandle;
  }
}

const bytes = (text: string) => new TextEncoder().encode(text);

/** The way `kino_store` changes files: the journal first, then all of them, then the names. */
function change(n: number, paths: string[], gone: string[] = []): Write[] {
  return [
    ["append", JOURNAL, bytes(`files ${n}\n`)],
    ["sync", JOURNAL],
    ...paths.flatMap((path): Write[] => [
      ["write", NEW, bytes(`${path} is ${n}`)],
      ["sync", NEW],
      ["rename", NEW, path],
    ]),
    ...gone.map((path): Write => ["remove", path]),
    ["sync", ""],
    ["sync", "scenes"],
    ["append", JOURNAL, bytes(`settled ${n}\n`)],
    ["sync", JOURNAL],
  ];
}

const journal = (n: number): Write[] => [
  ["write", NEW, bytes(`head ${n}\n`)],
  ["sync", NEW],
  ["rename", NEW, JOURNAL],
  ["sync", ".history"],
  ["sync", ""],
];

const ALL: Write[] = [
  ...journal(0),
  ...change(1, ["project.json", "scenes/a.json", "scenes/b.json"]),
  ["append", JOURNAL, bytes("a command\n")],
  ["exported", "", "no"],
  ...change(2, ["scenes/a.json", "scenes/c.json"], ["scenes/b.json"]),
  ...journal(3),
  ...change(4, ["project.json"]),
];

/** Everything that was ever in the journal. At any time some of it is there, and in this order. */
const LINES = ALL.map(([, path, rest]) => {
  const text = rest instanceof Uint8Array ? new TextDecoder().decode(rest) : "";
  return path === JOURNAL || text.startsWith("head") ? text : "";
}).join("");

async function read(root: FileSystemDirectoryHandle): Promise<Record<string, string>> {
  const files = await (await BrowserDisk.find(root, "br_1")).read();
  const text = new TextDecoder();
  return Object.fromEntries(files.map(({ path, bytes }) => [path, text.decode(bytes)]));
}

/** What the files are, apart from the journal, which is added to between two tables. */
function without(files: Record<string, string>): string {
  const { [JOURNAL]: _, ...others } = files;
  return JSON.stringify(Object.entries(others).sort());
}

test("wherever the page stops, the files are those before or those after", async () => {
  // What there is after each table, when nothing stops.
  const [right, states] = [new Inside(), ["none"]];
  const disk = new BrowserDisk(right.folder(), "br_1");
  for (const write of ALL) {
    await disk.do(write);
    if (write[0] !== "sync" && write[0] !== "exported") continue;
    await disk.flush();
    const there = [...right.all.keys()].some((path) => path.includes("table"));
    if (!there) continue;
    // Reading also removes what no table has, so that is done somewhere else.
    const files = await read(new Inside(new Map(right.all)).folder());
    if (without(files) !== states.at(-1)) states.push(without(files));
  }
  expect(states).toHaveLength(5);

  let [cuts, reached] = [0, 0];
  for (let cut = 1; ; cut++) {
    const inside = new Inside();
    inside.left = cut;
    const disk = new BrowserDisk(inside.folder(), "br_1");
    let done = 0;
    try {
      for (const write of ALL) {
        await disk.do(write);
        done++;
      }
      break;
    } catch {
      cuts++;
    }
    const later = new Inside(inside.all);
    const files = await read(later.folder()).catch((error: Error) => error.message);
    if (typeof files === "string") {
      // Before the first table nothing was ever called saved.
      expect(done, files).toBeLessThan(journal(0).length);
      continue;
    }
    const at = states.indexOf(without(files));
    expect(at, `cut ${cut}`).toBeGreaterThanOrEqual(reached);
    reached = at;
    expect(LINES).toContain(files[JOURNAL]);
    // It can go on from there, and nothing is left that nobody needs.
    const again = await BrowserDisk.find(later.folder(), "br_1");
    await again.read();
    for (const write of [...journal(8), ...change(9, ["project.json"])]) await again.do(write);
    const now = await read(later.folder());
    expect(now["project.json"]).toBe("project.json is 9");
    expect(now[JOURNAL]).toBe("head 8\nfiles 9\nsettled 9\n");
    const parts = [...later.all.keys()].filter((path) => path.includes("/parts/"));
    expect(parts.length).toBeLessThanOrEqual(Object.keys(now).length + 1);
  }
  expect(cuts).toBeGreaterThan(60);
  expect(reached).toBe(4);
});

test("when a new part is gone, the table before it still counts", async () => {
  const inside = new Inside();
  const disk = new BrowserDisk(inside.folder(), "br_1");
  for (const write of [...journal(0), ...change(1, ["project.json", "scenes/a.json"])]) {
    await disk.do(write);
  }
  const before = without(await read(inside.folder()));
  const old = new Set(inside.all.keys());
  for (const write of change(2, ["project.json", "scenes/a.json"])) await disk.do(write);
  const parts = [...inside.all.keys()].filter((path) => path.includes("/parts/"));
  const [gone, other] = parts.filter((path) => !old.has(path));
  if (!gone || !other) throw new Error("nothing new was written");
  inside.all.delete(gone);
  expect(without(await read(inside.folder()))).toBe(before);

  // Going on from there never makes the table whole again with other things in its parts.
  const again = await BrowserDisk.find(inside.folder(), "br_1");
  await again.do(["write", NEW, bytes("new")]);
  expect(inside.all.has(gone)).toBe(false);
  expect(without(await read(inside.folder()))).toBe(before);
});

test("what cannot be read is said, and only a first try that was never finished is not", async () => {
  const inside = new Inside();
  const root = inside.folder();
  expect(await readLast(root)).toEqual({ project: null, why: "" });
  inside.all.set("last.a", bytes("half"));
  expect(await readLast(root)).toEqual({ project: null, why: "" });
  expect(await writeLast(root, "br_1")).toBe(null);
  expect(await writeLast(root, "br_2")).toBe("br_1");
  expect(await writeLast(root, "br_2")).toBe(null);
  expect(await readLast(root)).toEqual({ project: "br_2", why: "" });
  // Another project is not forgotten because this one moved away.
  await writeLast(root, null, "br_1");
  expect((await readLast(root)).project).toBe("br_2");
  inside.all.set("last.b", bytes("half"));
  expect((await readLast(root)).project).toBe("br_1");
  inside.all.set("last.a", bytes("half"));
  expect(await readLast(root)).toEqual({ project: null, why: "it is damaged" });
  await expect(read(root)).rejects.toThrow("gone");
});
