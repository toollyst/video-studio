// The worker that saves. It is apart from the engine, so that what was done is still there when
// the engine is not. What to do in which order is up to `kino_store` in the engine.
import { BrowserDisk, LAST, readLast, writeLast } from "./browser.ts";
import { assetsIn, FolderDisk, isAsset, NO_FILE, type Place, type Write, whatOf } from "./disk.ts";
import { newId } from "./id.ts";
import type {
  Assets,
  Kept,
  Packed,
  ProjectFile,
  SaverAsk,
  SaverSays,
  Saving,
  Tell,
  Told,
  Used,
} from "./messages.ts";

/** With so many bytes left there is nearly no room. */
const LITTLE = 100_000_000;
/** A page that is just gone lets go of its project in this time, in milliseconds. */
const GONE = 2000;
/** What an engine said before it stopped is here after this time. */
const HEARD = 50;

/** The folder in the browser that all of this is in, when there can be one. */
let root: FileSystemDirectoryHandle | undefined;
/** Why there is none. */
let denied = "";
let place: Place | undefined;
/** The files that are no records, when there is no place for them. */
const memory = new Map<string, Blob>();
/** What still has to be done there. */
let writes: Write[] = [];
let busy: Promise<void> | undefined;
/** Whether all that was done is certain to stay. */
let safe = true;
/** What to do once when everything is saved: say which project is the last. */
let settle: (() => Promise<void>) | undefined;
/** Whether this one is, and what is not any more. */
let mine = false;
let left: Saving["left"] = "";
/** The projects in the browser that this page went away from. */
const passed = new Set<string>();
/** The folder that was looked at last, and whether a project was there. */
let looked: { disk: FolderDisk; empty: boolean } | undefined;
/** A place in the browser that has files already, for a project that is about to be opened. */
let brought: { disk: BrowserDisk; release: (() => void) | undefined } | undefined;
let letGo = () => {};
let engine: { port: MessagePort; lock: string } | undefined;

let saving: Saving = {
  state: "none",
  why: "",
  folder: "",
  at: 0,
  full: false,
  exported: true,
  left,
  heard: 0,
};
/** Whether the last write failed because there was no room, and whether little is left. */
let [refused, little] = [false, false];

function say(now: Partial<Saving>): void {
  const full = !!place && !place.folder && (refused || little);
  saving = { ...saving, folder: place?.folder ?? "", ...now, full, left };
  self.postMessage({ saving } satisfies SaverSays);
}

/** Does these after all others. What failed before is tried again first. */
function write(all: Write[]): void {
  if (!place) return;
  writes.push(...all);
  if (writes.length > 0) safe = false;
  if (!safe) {
    say({ state: "saving" });
    busy ??= work(place);
  } else if (!busy) say({});
}

async function work(place: Place): Promise<void> {
  try {
    do {
      for (let next = writes[0]; next; next = writes[0]) {
        await place.do(next);
        writes.shift();
      }
      await place.flush();
      const now = settle;
      await now?.();
      if (settle === now) settle = undefined;
      // More can have come while this was done.
    } while (writes.length > 0);
    place.at = Date.now();
    [safe, refused] = [true, false];
    say({ state: "saved", at: place.at });
  } catch (error) {
    refused = noRoom(error);
    say({ state: "failed", why: whyNot(error) });
    measure();
  }
  busy = undefined;
}

/** Comes back when everything is written, or says that this is not possible. */
async function finish(): Promise<boolean> {
  await busy;
  if (!safe) write([]);
  await busy;
  return !safe;
}

/**
 * From here on this is where everything goes. What could not be written before is gone. With
 * `more` to write right after this, it is not saved yet.
 */
function use(next: Place | undefined, release = () => {}, more = false): void {
  place?.close();
  if (place instanceof BrowserDisk) passed.add(place.id);
  letGo();
  letGo = release;
  [place, writes, safe, settle] = [next, [], true, undefined];
  [refused, little, mine, left] = [false, false, false, ""];
  const state = more ? "saving" : "saved";
  const why = next ? "" : denied;
  say({ state: next ? state : "none", why, at: next?.at ?? 0, exported: true });
  measure();
}

/** A place in the browser for a project that is not there yet. */
async function beginNew(root: FileSystemDirectoryHandle, more = false): Promise<void> {
  const { disk, release } = brought ?? (await make(root));
  brought = undefined;
  use(disk, release, more);
  claim();
}

async function make(root: FileSystemDirectoryHandle): Promise<NonNullable<typeof brought>> {
  const disk = new BrowserDisk(root, newId("br"));
  return { disk, release: await hold(disk.id) };
}

/** Makes such a place with all of these in it, or none. */
async function bring(those: Packed[] | "ours"): Promise<void> {
  const ours = those === "ours";
  const none = (): Assets => ({ all: [], lost: [] });
  const all = ours ? (await assets().catch(none)).all : those;
  const before = brought;
  brought = undefined;
  await before?.disk.remove();
  before?.release?.();
  if (all.length === 0) return;
  if (!root) {
    for (const { path, bytes } of all) memory.set(path, bytes as Blob);
    return;
  }
  brought = await make(root);
  for (const { path, bytes } of all) {
    try {
      await brought.disk.put(path, bytes as Blob);
    } catch (error) {
      // The folder of the open project can be gone. What was on something is missing there then.
      if (ours && !noRoom(error)) continue;
      await bring([]);
      throw new Error(`its files do not get into the browser: ${whyNot(error)}`);
    }
  }
}

/** The project in which something was done last is the one that opens again the next time. */
function claim(): void {
  const [all, disk] = [root, place];
  if (!all || !(disk instanceof BrowserDisk)) return;
  settle = async () => {
    if (mine) return;
    const before = await writeLast(all, disk.id);
    [mine, left] = [true, ""];
    // The page that has it open says so itself.
    if (before && !passed.has(before) && !(await isOpen(before))) left = "before";
  };
}

/** Another page can have made its own project the last one. */
async function hear(): Promise<void> {
  const disk = place;
  if (!root || !(disk instanceof BrowserDisk)) return;
  const said = await readLast(root).catch(() => undefined);
  if (!said || !mine || place !== disk || said.project === disk.id) return;
  [mine, left] = [false, "this"];
  say({});
}
try {
  new BroadcastChannel(LAST).onmessage = hear;
} catch {
  // Then no other page is heard. This one still saves.
}

/**
 * Two pages that write to the same project would break it. Gives how to let go of it, and
 * nothing when another page has it.
 */
async function hold(id: string): Promise<(() => void) | undefined> {
  const signal = AbortSignal.timeout(GONE);
  return new Promise((held) => {
    const keep = () => new Promise<void>(held);
    navigator.locks.request(`kino:${id}`, { signal }, keep).catch(() => held(undefined));
  });
}

const isOpen = (id: string): Promise<boolean> =>
  navigator.locks.request(`kino:${id}`, { ifAvailable: true }, (lock) => !lock);

async function browser(): Promise<FileSystemDirectoryHandle | undefined> {
  try {
    const all = await navigator.storage.getDirectory();
    const root = await all.getDirectoryHandle("kino", { create: true });
    // Without locks two pages could write to the same project and break it.
    await navigator.locks.request("kino-try", () => {});
    return root;
  } catch (error) {
    // A private window, what somebody set, or a page that does not come from a safe address.
    denied = whatOf(error);
    return undefined;
  }
}

/** The project of an engine that is gone, or the one of the last visit, or a new one. */
async function last(): Promise<Kept | undefined> {
  root ??= await browser();
  const kept = { browser: !!root, why: "" };
  if (place) {
    await busy;
    return { ...kept, files: onto(await place.read(), writes), folder: place.folder };
  }
  if (!root) {
    use(undefined);
    return undefined;
  }
  const none = { ...kept, files: [], folder: "" };
  let release: (() => void) | undefined;
  try {
    const { project, why } = await readLast(root);
    if (why) throw new Error(why);
    if (project) {
      release = await hold(project);
      if (!release) throw new Error("it is open in another tab");
      const disk = await BrowserDisk.find(root, project);
      const files = await disk.read();
      use(disk, release);
      mine = true;
      say({ exported: disk.exported });
      hear();
      return { ...none, files };
    }
  } catch (error) {
    release?.();
    none.why = `The last project could not be opened: ${whatOf(error)}`;
  }
  await beginNew(root);
  return none;
}

/** The files as they will be when all of this is done to them. */
function onto(files: ProjectFile[], writes: Write[]): ProjectFile[] {
  const all = new Map(files.map(({ path, bytes }) => [path, bytes]));
  for (const [what, path, rest] of writes) {
    const is = all.get(path) ?? new Uint8Array();
    if (what === "write") all.set(path, rest as Uint8Array);
    else if (what === "append") {
      const more = rest as Uint8Array;
      const bytes = new Uint8Array(is.length + more.length);
      bytes.set(is);
      bytes.set(more, is.length);
      all.set(path, bytes);
    } else if (what === "rename" || what === "remove") {
      all.delete(path);
      if (what === "rename") all.set(rest as string, is);
    }
  }
  return [...all].map(([path, bytes]) => ({ path, bytes }));
}

const ANSWERED: Tell["do"][] = ["last", "look", "bring", "finish", "file", "put"];

/** What somebody waits for. */
async function answer(tell: Tell): Promise<Told | undefined> {
  if (tell.do === "last") return { kept: await last() };
  if (tell.do === "finish") return { failed: await finish() };
  if (tell.do === "file") {
    return { file: await (place ? place.file(tell.path) : memory.get(tell.path)) };
  }
  if (tell.do === "put") {
    await put(tell.path, tell.bytes);
    return { failed: false };
  }
  if (tell.do === "bring") {
    await bring(tell.assets);
    return { failed: false };
  }
  if (tell.do !== "look") return undefined;
  const disk = new FolderDisk(tell.folder);
  const files = await disk.read();
  // The same as `open_to_save` in the engine: where nothing is in this file, there is no project.
  const empty = !files.some(({ path, bytes }) => path === "project.json" && bytes.length > 0);
  if (empty && tell.take) {
    // The open project is about to go there. All that its records name has to be there first.
    // What is gone already is not left behind.
    const { all, lost } = await assets();
    const first = lost.find(({ why }) => why !== NO_FILE);
    if (first) throw new Error(`${first.path} cannot be read: ${first.why}`);
    for (const { path, bytes } of all) await disk.put(path, bytes as Blob);
  }
  looked = { disk, empty };
  return { files };
}

async function put(path: string, bytes: Blob): Promise<void> {
  if (!place) {
    if (isAsset(path)) memory.set(path, bytes);
    return;
  }
  // The names of files change all at once, so nothing else may be on its way.
  if (isAsset(path) && (await finish()))
    throw new Error(`the project cannot be saved: ${saving.why}`);
  await place.put(path, bytes);
}

async function assets(): Promise<Assets> {
  if (place) return assetsIn(place);
  return { all: [...memory].map(([path, bytes]) => ({ path, bytes })), lost: [] };
}

async function follow(tell: Tell): Promise<void> {
  if (tell.do === "use") {
    // What is still being written goes to where it was, and nothing after it does.
    await busy;
    const more = tell.writes.length > 0;
    if (tell.place === "new" && root) await beginNew(root, more);
    else if (tell.place === "folder" && looked) {
      const [all, from, { disk, empty }] = [root, place, looked];
      use(disk, undefined, more);
      // It moved there from the browser, and what is left behind is an old one now.
      if (empty && all && from instanceof BrowserDisk) {
        settle = async () => void (await writeLast(all, null, from.id));
      }
    } else use(undefined);
    write(tell.writes);
  } else if (tell.do === "write" && !tell.run) write(tell.writes);
  else if (tell.do === "write" || tell.do === "exported") {
    const exported = tell.do === "exported";
    // It has to be written down before the first thing that makes it wrong.
    const news: Write[] = [["exported", "", exported ? "yes" : "no"]];
    const all = saving.exported === exported ? [] : news;
    saving.exported = exported;
    if (!exported) claim();
    write(tell.do === "write" ? [...all, ...tell.writes] : all);
  }
}

async function used(): Promise<Used> {
  const { usage } = await estimate();
  return { project: place?.size ?? 0, browser: usage };
}

async function estimate(): Promise<StorageEstimate> {
  try {
    return await navigator.storage.estimate();
  } catch {
    return {};
  }
}

/** Says so when little room is left. Not every browser tells the truth about that. */
async function measure(): Promise<void> {
  if (!place || place.folder) return;
  const { quota, usage } = await estimate();
  const now = quota !== undefined && usage !== undefined && quota - usage < LITTLE;
  if (now === little) return;
  little = now;
  say({});
}

const noRoom = (error: unknown) => error instanceof Error && error.name === "QuotaExceededError";
const whyNot = (error: unknown) => (noRoom(error) ? "there is no room left" : whatOf(error));

/** What the engine tells is done one after another, also when that has to wait for the disk. */
let telling: Promise<void> = Promise.resolve();
let connecting: Promise<void> = Promise.resolve();

/** Another engine takes the place of the one before, when all that one said was heard. */
async function connect(next: { port: MessagePort; lock: string }): Promise<void> {
  if (engine) {
    try {
      await navigator.locks.request(engine.lock, () => {});
    } catch {
      // Where there are no locks the other one held none.
    }
    await new Promise((later) => setTimeout(later, HEARD));
    engine.port.close();
    await telling;
    saving.heard = 0;
    say({});
  }
  engine = next;
  next.port.onmessage = ({ data }: MessageEvent<Tell>) => {
    telling = telling.then(async () => {
      if (ANSWERED.includes(data.do)) {
        next.port.postMessage(await answer(data).catch((error) => ({ why: whyNot(error) })));
      } else {
        saving.heard++;
        await follow(data).catch((error) => say({ state: "failed", why: whatOf(error) }));
      }
    });
  };
}

self.onmessage = ({ data }: MessageEvent<SaverAsk>) => {
  if ("engine" in data) {
    const next = { port: data.engine, lock: data.lock };
    connecting = connecting.then(() => connect(next));
  } else if (data.do === "assets") {
    const say = (assets: Assets) => self.postMessage({ assets } satisfies SaverSays);
    const none = (error: unknown) =>
      say({ all: [], lost: [{ path: "assets", why: whatOf(error) }] });
    // After what the engine said before.
    telling.then(assets).then(say, none);
  } else {
    measure();
    used().then((used) => self.postMessage({ used } satisfies SaverSays));
  }
};
