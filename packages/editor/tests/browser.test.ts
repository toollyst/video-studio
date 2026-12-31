import { expect, test, vi } from "vitest";
import {
  BrowserDisk,
  copiesOf,
  list,
  peek,
  readLast,
  Taken,
  withRoom,
  writeLast,
  writeLastFolder,
} from "../src/bridge/keep/browser.ts";
import { assetsIn, JOURNAL, NEW, NO_FILE, type Write } from "../src/bridge/keep/disk.ts";

/** The files inside a browser that is gone after so many more things were done to them. */
class Inside {
  left = Number.POSITIVE_INFINITY;
  /** Which files were read. */
  read: string[] = [];
  /** So many files cannot be read, because somebody else is just writing to them. */
  written = 0;
  /** Whether there is no room for what is written now. Then half of it gets there. */
  full = (_path: string): boolean => false;
  /** Whether a browser only says then how much was written. */
  quiet = false;
  /** What is open, which nobody can remove. */
  open: string[] = [];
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
      getSize: () => all.get(path)?.length ?? 0,
      read: (bytes: Uint8Array) => bytes.set(all.get(path) ?? new Uint8Array()),
      write: (bytes: Uint8Array, { at }: { at: number }) => {
        const isFull = this.full(path);
        const length = isFull ? bytes.length >> 1 : this.#part(bytes.length);
        change(bytes.subarray(0, length), at);
        if (isFull && !this.quiet) throw new DOMException("full", "QuotaExceededError");
        if (this.left <= 0) throw new Error("the page is gone");
        return isFull ? length : bytes.length;
      },
      truncate: () => {
        this.#part(0);
        all.set(path, new Uint8Array());
      },
      flush: () => this.#part(0),
      close: () => {
        this.open = this.open.filter((it) => it !== path);
      },
    };
    return {
      name: path.split("/").at(-1),
      getFile: async () => {
        if (this.written > 0 && this.written--) throw new DOMException("no", "NotReadableError");
        if (!all.has(path)) throw new DOMException("gone", "NotFoundError");
        this.read.push(path);
        return new File([(all.get(path) ?? new Uint8Array()) as BlobPart], "it", {
          lastModified: 1,
        });
      },
      createSyncAccessHandle: async () => {
        this.open.push(path);
        return open;
      },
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
        const isOpen = this.open.includes(inside + name);
        if (isOpen) throw new DOMException("open", "NoModificationAllowedError");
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

/** What there is after each table, when nothing stops. */
async function saves(): Promise<string[]> {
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
  return states;
}

test("wherever the page stops, the files are those before or those after", async () => {
  const states = await saves();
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
    expect(await read(new Inside(new Map(inside.all)).folder())).toEqual(before);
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
  const before = without(await read(new Inside(new Map(inside.all)).folder()));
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
  expect(await readLast(root)).toEqual({ project: null, folder: undefined, why: "" });
  inside.all.set("last.a", bytes("half"));
  expect(await readLast(root)).toEqual({ project: null, folder: undefined, why: "" });
  expect(await writeLast(root, "br_1")).toBe(null);
  expect(await writeLast(root, "br_2")).toBe("br_1");
  expect(await writeLast(root, "br_2")).toBe(null);
  expect(await readLast(root)).toEqual({ project: "br_2", folder: undefined, why: "" });
  // Another project is not forgotten because this one moved away.
  await writeLastFolder(root, "one", "br_1");
  expect(await readLast(root)).toEqual({ project: "br_2", folder: "one", why: "" });
  // What is done in it after that is the last again, and what goes to a folder is not.
  expect(await writeLast(root, "br_2")).toBe(null);
  expect(await readLast(root)).toEqual({ project: "br_2", folder: undefined, why: "" });
  await writeLastFolder(root, "two", "br_2");
  expect(await readLast(root)).toEqual({ project: null, folder: "two", why: "" });
  expect(await writeLast(root, "br_1")).toBe(null);
  expect(await writeLast(root, "br_2")).toBe("br_1");
  inside.all.set("last.a", bytes("half"));
  expect((await readLast(root)).project).toBe("br_1");
  inside.all.set("last.b", bytes("half"));
  expect(await readLast(root)).toEqual({ project: null, folder: undefined, why: "it is damaged" });
  await expect(read(root)).rejects.toThrow("gone");
});

test("a look at the projects changes nothing, and says what is wrong with them", async () => {
  const inside = new Inside();
  const root = inside.folder();
  expect(await list(root)).toEqual([]);
  const make = async (id: string, project = `{"name":"${id}"}`) => {
    const disk = new BrowserDisk(root, id);
    disk.example = "sum";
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

const COPY = ".cache/pictures/9f-srgb-2";
const cacheOf = (id: string, name = "9f-srgb-2") => `projects/${id}/cache/${name}`;
const copiesIn = ({ all }: Inside) => [...all.keys()].filter((path) => path.includes("/cache/"));
const partsIn = ({ all }: Inside) => [...all.keys()].filter((path) => path.includes("/parts/"));

test("a list that is read again says the same as one that is read for the first time", async () => {
  const inside = new Inside();
  // The same place, as the worker has it.
  const root = inside.folder();
  const disks = ["br_1", "br_2", "br_3"].map((id) => new BrowserDisk(root, id));
  const isRight = async (reads: number) => {
    const all = await list(root);
    inside.read = [];
    // Nothing is known about a place that is new.
    const [again, first] = [await list(root), await list(inside.folder())];
    expect(again).toEqual(first);
    expect(all).toEqual(first);
    inside.read = [];
    await list(root);
    expect(inside.read.length).toBe(reads);
  };
  // Only one that can be read is not read again.
  const all = ALL.map(([what, path, is]): Write => {
    const text = is instanceof Uint8Array ? new TextDecoder().decode(is) : "";
    if (text.startsWith("project.json")) return ["write", NEW, bytes(`{"name":"${text}"}`)];
    return [what, path, is] as Write;
  });
  for (const write of all) for (const disk of disks) await disk.do(write);
  // Both tables of each, its journal and its first file.
  await isRight(12);
  for (const write of all) {
    await disks[1]?.do(write);
    await isRight(12);
  }
  await disks[0]?.do(["append", JOURNAL, bytes("much more\n")]);
  await isRight(12);
  // A part can be gone, or empty, and nothing else says so.
  const parts = [...inside.all].filter(([path]) => path.startsWith("projects/br_1/parts/"));
  for (const [path, is] of parts) {
    for (const now of [undefined, new Uint8Array()]) {
      // The list says nothing of others that are empty. Only opening the project does.
      const text = new TextDecoder().decode(is);
      if (now && !text.startsWith('{"name"')) continue;
      now ? inside.all.set(path, now) : inside.all.delete(path);
      expect((await list(root))[0]).toEqual((await list(inside.folder()))[0]);
      inside.all.set(path, is);
      expect((await list(root))[0]?.why).toBe("");
    }
  }
  // One that is damaged is always read again.
  inside.all.set("projects/br_3/table.a", bytes("nothing"));
  inside.all.set("projects/br_3/table.b", bytes("nothing"));
  await list(root);
  expect((await list(root)).map(({ why }) => !!why)).toEqual([false, false, true]);
  // Another page takes one away.
  for (const path of inside.all.keys()) if (path.includes("br_2/")) inside.all.delete(path);
  expect((await list(root)).map(({ id }) => id)).toEqual(["br_1", "br_3"]);
});

test("wherever there is no more room, copies go and it is saved, or it is as before", async () => {
  const states = await saves();
  const right = new Inside();
  const all = new BrowserDisk(right.folder(), "br_1");
  for (const write of ALL) await all.do(write);
  const parts = partsIn(right).length;
  const whole = await read(right.folder());

  for (const quiet of [false, true]) {
    for (const helps of [true, false]) {
      let reached = 0;
      for (let from = 1; ; from++) {
        const inside = new Inside(
          new Map([cacheOf("br_1"), cacheOf("br_2")].map((it) => [it, bytes("levels")])),
        );
        let writes = 0;
        inside.quiet = quiet;
        inside.full = () => ++writes >= from && (!helps || copiesIn(inside).length > 0);
        const disk = new BrowserDisk(inside.folder(), "br_1");
        let [done, most, why] = [0, 0, ""];
        for (const write of ALL) {
          let tries = 0;
          const how = () => {
            tries++;
            return disk.do(write);
          };
          await withRoom(inside.folder(), ["br_1"], how).catch((error: Error) => {
            why = error.name;
          });
          most = Math.max(most, tries);
          if (why) break;
          done++;
        }
        const about = `write ${from}, quiet ${quiet}`;
        if (writes < from) {
          expect(from).toBeGreaterThan(20);
          expect(copiesIn(inside), "there was always room").toHaveLength(2);
          break;
        }
        expect([copiesIn(inside), most], about).toEqual([[], 3]);
        expect(why, about).toBe(helps ? "" : "QuotaExceededError");
        if (helps) expect(partsIn(inside), about).toHaveLength(parts);
        // The page is gone now, and another one opens it.
        const files = await read(new Inside(inside.all).folder()).catch(() => undefined);
        if (helps) expect(files, about).toEqual(whole);
        else if (!files) expect(done, about).toBeLessThan(journal(0).length);
        else {
          const at = states.indexOf(without(files));
          expect(at, about).toBeGreaterThanOrEqual(reached);
          reached = at;
          expect(LINES).toContain(files[JOURNAL]);
        }
      }
      expect(reached).toBe(helps ? 0 : 4);
    }
  }
});

test("copies of other projects go first, and nothing but copies ever goes", async () => {
  const inside = new Inside();
  const root = inside.folder();
  const project: Write[] = [
    ["write", "project.json", bytes("{}")],
    ["sync", ""],
  ];
  for (const id of ["br_own", "br_other", "br_begun", "br_damaged"]) {
    const disk = new BrowserDisk(root, id);
    for (const write of journal(0)) await disk.do(write);
    if (id !== "br_begun") for (const write of project) await disk.do(write);
    await disk.put("assets/aa/a.png", new Blob(["a picture"]));
    for (const name of ["a", "b"]) await disk.put(`.cache/pictures/${name}`, new Blob([name]));
  }
  for (const side of ["a", "b"]) inside.all.set(`projects/br_damaged/table.${side}`, bytes("half"));
  // It is not from here.
  inside.all.set("projects/mine/cache/a", bytes("mine"));
  // Another page is just reading this one.
  const held = cacheOf("br_other", "a");
  inside.open.push(held);
  const seen = async () => (await list(root)).map(({ id, size, why }) => [id, size, why]);
  const [before, listed] = [new Map(inside.all), await seen()];

  /** What is gone when it fails for as long as one of these is there, and whether that helped. */
  const without = async (...these: string[]) => {
    const how = async () => {
      if (these.some((path) => inside.all.has(path)))
        throw new DOMException("", "QuotaExceededError");
    };
    const went = await withRoom(root, ["br_own"], how).catch(({ name }: Error) => name);
    for (const [path, is] of inside.all) expect(is, path).toBe(before.get(path));
    expect(await seen()).toEqual(listed);
    return [went, [...before.keys()].filter((path) => !inside.all.has(path)).sort()];
  };
  const others = [
    ...["a", "b"].map((name) => cacheOf("br_begun", name)),
    ...["a", "b"].map((name) => cacheOf("br_damaged", name)),
    cacheOf("br_other", "b"),
  ];
  const own = ["a", "b"].map((name) => cacheOf("br_own", name));
  expect(await without()).toEqual([false, []]);
  expect(await without(cacheOf("br_other", "b"))).toEqual([true, others]);
  expect(await without(cacheOf("br_own", "b"))).toEqual([true, [...others, ...own]]);
  // Now there is nothing left that could go.
  expect(await without(held)).toEqual(["QuotaExceededError", [...others, ...own]]);
  // Whatever else is wrong is no reason to remove anything.
  inside.all.set(cacheOf("br_own"), bytes("levels"));
  const other = async () => Promise.reject(new DOMException("", "InvalidStateError"));
  await expect(withRoom(root, [], other)).rejects.toThrow();
  expect(inside.all.has(cacheOf("br_own"))).toBe(true);
});

test("a picture is still there later when only the table had no room at first", async () => {
  const path = "assets/9f/9f.png";
  for (const before of [[], ALL]) {
    const inside = new Inside();
    const root = inside.folder();
    const disk = new BrowserDisk(root, "br_1");
    for (const write of before) await disk.do(write);
    await disk.put(COPY, new Blob(["levels"]));
    let refused = 0;
    inside.full = (path) => path.includes("table") && copiesIn(inside).length > 0 && ++refused > 0;
    const put = () => disk.put(path, new Blob(["a picture"]));
    expect(await withRoom(root, ["br_1"], put)).toBe(true);
    expect(refused).toBe(1);
    const again = await BrowserDisk.find(root, "br_1");
    expect(await (await again.file(path))?.text()).toBe("a picture");
  }
});

test("what is saved waits for a copy that is just being written, and takes its room", async () => {
  const whole = new Inside();
  const first = new BrowserDisk(whole.folder(), "br_1");
  for (const write of ALL) await first.do(write);
  for (const isGood of [true, false]) {
    const inside = new Inside();
    const root = inside.folder();
    const disk = new BrowserDisk(root, "br_1");
    inside.full = (path) => !path.includes("/cache/") && copiesIn(inside).length > 0;
    let end = () => {};
    const ended = new Promise<ArrayBuffer>((good, bad) => {
      end = () => (isGood ? good(new ArrayBuffer(6)) : bad(new Error("no")));
    });
    class Slow extends Blob {
      override slice = () => ({ arrayBuffer: () => ended }) as Blob;
    }
    const copy = disk.put(COPY, new Slow(["levels"])).catch(({ message }: Error) => message);
    await vi.waitFor(() => expect(inside.open).toEqual([cacheOf("br_1")]));
    let saved = 0;
    const all = (async () => {
      for (const write of ALL)
        saved += Number(await withRoom(root, ["br_1"], () => disk.do(write)));
    })();
    await new Promise((later) => setTimeout(later, 20));
    expect([saved, copiesIn(inside)]).toEqual([0, [cacheOf("br_1")]]);
    end();
    await all;
    expect(await copy).toBe(isGood ? undefined : "no");
    // Only one of them had to make room.
    expect([saved, copiesIn(inside)]).toEqual([1, []]);
    expect(await read(root)).toEqual(await read(whole.folder()));
  }
});

test("whoever had a project before can write nothing to it any more", async () => {
  // It wakes up after so many of these were done, and the other one took it at that point.
  for (let begun = journal(0).length + 1; begun < ALL.length - 1; begun++) {
    const inside = new Inside();
    const root = inside.folder();
    const first = new BrowserDisk(root, "br_1");
    for (const write of ALL.slice(0, begun)) await first.do(write);
    const looks = new Map(inside.all);
    const { files } = await BrowserDisk.watch(root, "br_1");
    expect(inside.all).toEqual(looks);
    const second = await BrowserDisk.find(root, "br_1", true);
    expect(await second.read()).toEqual(files);
    for (const write of journal(8)) await second.do(write);
    const mine = await second.read();
    const wakes = async () => {
      for (const write of ALL.slice(begun)) {
        await first.do(write);
        await first.flush();
      }
    };
    await expect(wakes(), `after ${begun}`).rejects.toThrow(Taken);
    expect(await second.read()).toEqual(mine);
    for (const write of change(9, ["project.json"])) await second.do(write);
    const { files: now } = await BrowserDisk.watch(root, "br_1");
    const text = new Map(now.map(({ path, bytes }) => [path, new TextDecoder().decode(bytes)]));
    expect(text.get(JOURNAL)).toBe("head 8\nfiles 9\nsettled 9\n");
    expect(text.get("project.json")).toBe("project.json is 9");
  }
});
