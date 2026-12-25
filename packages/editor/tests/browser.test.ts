import { expect, test } from "vitest";
import { BrowserDisk, copiesOf, list, peek, readLast, writeLast } from "../src/bridge/browser.ts";
import { assetsIn, JOURNAL, NEW, NO_FILE, type Write } from "../src/bridge/disk.ts";

/** The files inside a browser that is gone after so many more things were done to them. */
class Inside {
  left = Number.POSITIVE_INFINITY;
  /** So many files cannot be read, because somebody else is just writing to them. */
  written = 0;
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
      getFile: async () => {
        if (this.written > 0 && this.written--) throw new DOMException("no", "NotReadableError");
        return new File([(all.get(path) ?? new Uint8Array()) as BlobPart], "it");
      },
      createSyncAccessHandle: async () => open,
    };
  }

  folder(inside = ""): FileSystemDirectoryHandle {
    const { all } = this;
    const gone = () => Object.assign(new Error("not there"), { name: "NotFoundError" });
    const folder = {
      getDirectoryHandle: async (name: string, how?: { create: boolean }) => {
        const path = `${inside}${name}/`;
        if (!how?.create && ![...all.keys()].some((it) => it.startsWith(path))) throw gone();
        return this.folder(path);
      },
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
        const here = [...all.keys()].filter((path) => path.startsWith(inside));
        yield* new Set(here.map((path) => path.slice(inside.length).split("/")[0]));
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

test("a file that is kept is whole or not there, and is never read with the project", async () => {
  const path = `assets/9f/${"9f".repeat(32)}.png`;
  const file = new Blob(["a picture"]);
  for (let cut = 1; ; cut++) {
    const inside = new Inside();
    const disk = new BrowserDisk(inside.folder(), "br_1");
    for (const write of ALL) await disk.do(write);
    const before = await read(new Inside(new Map(inside.all)).folder());
    inside.left = cut;
    const put = disk.put(path, file);
    const isDone = await put.then(
      () => true,
      () => false,
    );
    const root = new Inside(inside.all).folder();
    expect(await read(root), `cut ${cut}`).toEqual(before);
    const again = await BrowserDisk.find(root, "br_1");
    const there = await (await again.file(path))?.text();
    expect(isDone ? ["a picture"] : [undefined, "a picture"]).toContain(there);
    if (!isDone) continue;
    expect(cut).toBeGreaterThan(5);
    const count = inside.all.size;
    await again.put(path, file);
    await again.put(".cache/pictures/9f-srgb-1", new Blob(["levels"]));
    expect([inside.all.size, await again.assets()]).toEqual([count + 1, [path]]);
    expect(await (await again.file(".cache/pictures/9f-srgb-1"))?.text()).toBe("levels");
    expect(await again.file("assets/9f/other.png")).toBeUndefined();
    return;
  }
});

test("one file that cannot be read does not hide the others", async () => {
  const [inside, a, b] = [new Inside(), "assets/aa/a.png", "assets/bb/b.png"];
  const disk = new BrowserDisk(inside.folder(), "br_1");
  await disk.put(a, new Blob(["a"]));
  const old = new Set(inside.all.keys());
  await disk.put(b, new Blob(["b"]));
  const part = [...inside.all.keys()].find((path) => path.includes("/parts/") && !old.has(path));
  inside.all.delete(part ?? "");
  const { all, lost } = await assetsIn(disk);
  expect(all.map(({ path }) => path)).toEqual([a]);
  expect(lost).toEqual([{ path: b, why: "its file is missing" }]);
});

test("a project without one of its pictures opens as it was last, and takes it back", async () => {
  const [inside, a, b] = [new Inside(), "assets/aa/a.png", "assets/bb/b.png"];
  const root = inside.folder();
  const first = new BrowserDisk(root, "br_1");
  for (const write of ALL) await first.do(write);
  await first.put(a, new Blob(["a picture"]));
  await first.put(b, new Blob(["b"]));
  // Both tables name it by now.
  for (const write of change(9, ["project.json"])) await first.do(write);
  // The last one is as long as the right one.
  for (const left of [undefined, bytes("a pic"), bytes("a pigture")]) {
    const before = await read(new Inside(new Map(inside.all)).folder());
    expect(before["project.json"]).toBe("project.json is 9");
    const isIt = (is: Uint8Array) => new TextDecoder().decode(is) === "a picture";
    const part = [...inside.all].find(([, is]) => isIt(is))?.[0] ?? "";
    expect(part).toContain("/parts/");
    if (left) inside.all.set(part, left);
    else inside.all.delete(part);
    const disk = await BrowserDisk.find(root, "br_1");
    const files = await disk.read();
    expect(files.map(({ path }) => path).sort()).toEqual(Object.keys(before).sort());
    expect(await read(root)).toEqual(before);
    const { all, lost } = await assetsIn(disk);
    expect(all.map(({ path }) => path)).toEqual(left ? [a, b] : [b]);
    expect(lost).toEqual(left ? [] : [{ path: a, why: NO_FILE }]);
    // It goes on without it, and the same file can be brought again.
    for (const write of change(9, ["project.json"])) await disk.do(write);
    const without = disk.size;
    await disk.put(a, new Blob(["a picture"]));
    expect(disk.size).toBe(without + 9 - (left?.length ?? 0));
    const again = await BrowserDisk.find(root, "br_1");
    expect(await (await again.file(a))?.text()).toBe("a picture");
  }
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

test("a look at the projects changes nothing, and says what is wrong with them", async () => {
  const inside = new Inside();
  const root = inside.folder();
  expect(await list(root)).toEqual([]);
  const make = async (id: string, project = `{"name":"${id}"}`) => {
    const disk = new BrowserDisk(root, id, "sum");
    const files: Write[] = [
      ["write", "project.json", bytes(project)],
      ["write", NEW, bytes("a scene")],
      ["rename", NEW, "scenes/a.json"],
      ["sync", ""],
    ];
    for (const write of [...journal(0), ...files]) await disk.do(write);
    return disk;
  };
  const damage = (path: string) => inside.all.set(`projects/${path}`, bytes("half"));
  await make("br_whole");
  await (await make("br_changed")).do(["exported", "", "no"]);
  await make("br_damaged");
  for (const table of ["table.a", "table.b"]) damage(`br_damaged/${table}`);
  await make("br_gone");
  // The first part is the journal, and both tables have it.
  inside.all.delete("projects/br_gone/parts/1");
  await make("br_empty", "");
  await make("br_other", "{");
  await make("br_nameless", "{}");
  const picture = "assets/aa/a.png";
  for (const id of ["br_picture", "br_bare"]) await (await make(id)).put(picture, new Blob(["a"]));
  const itsPart = ([path, is]: [string, Uint8Array]) => /bare.*parts/.test(path) && is.length === 1;
  inside.all.delete([...inside.all].find(itsPart)?.[0] ?? "");
  const only = new BrowserDisk(root, "br_without");
  for (const write of journal(0)) await only.do(write);
  damage("br_never/table.a");

  const before = new Map(inside.all);
  const all = new Map((await list(root)).map((one) => [one.id, one]));
  expect([...all].map(([id, { name, why }]) => [id, name, why])).toEqual([
    ["br_whole", "br_whole", ""],
    ["br_changed", "br_changed", ""],
    ["br_damaged", "", "it is damaged"],
    ["br_gone", "br_gone", "some of its files are gone"],
    ["br_empty", "", "its project.json is empty"],
    ["br_other", "", "its project.json cannot be read"],
    ["br_nameless", "", ""],
    ["br_picture", "br_picture", ""],
    // It opens all the same, and only the picture is missing.
    ["br_bare", "br_bare", ""],
  ]);
  expect(all.get("br_whole")).toMatchObject({ size: 7 + 19 + 7, files: [] });
  // Whoever takes it away gets the picture too, and that is not read before.
  const whole = await peek(root, "br_picture", true);
  expect(whole?.files.at(-1)).toEqual({ path: picture, bytes: expect.any(File) });
  // Of the one with nothing but a journal, the project itself never came.
  for (const id of ["br_none", "br_never", "br_without", "", "../kino", "table.a"]) {
    expect(await peek(root, id), id).toBeUndefined();
  }
  expect(inside.all).toEqual(before);

  // Another page writes there right now. Only when it never ends, that is why.
  inside.written = 2;
  expect(await peek(root, "br_whole")).toMatchObject({ name: "br_whole", why: "" });
  inside.written = 3;
  expect(await peek(root, "br_whole")).toMatchObject({ why: "it cannot be read here: no" });

  // The tables are enough to find the copies of an example that nobody changed.
  for (const path of before.keys()) if (path.includes("/parts/")) inside.all.delete(path);
  const none = ["br_changed", "br_damaged"];
  const copies = [...all.keys()].filter((id) => !none.includes(id));
  expect(await copiesOf(root, "sum")).toEqual(copies);
  expect(await copiesOf(root, "another")).toEqual([]);
});
