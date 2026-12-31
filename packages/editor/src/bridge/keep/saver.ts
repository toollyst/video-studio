// The worker that saves. It is apart from the engine, so that what was done is still there when
// the engine is not. What to do in which order is up to `kino_store` in the engine.

import { newId } from "../id.ts";
import type {
  Assets,
  Earlier,
  Editing,
  Kept,
  Packed,
  Project,
  ProjectFile,
  Raw,
  Refused,
  SaverAsk,
  SaverSays,
  Saving,
  Tell,
  Told,
  Turned,
  Used,
} from "../messages.ts";
import { type Does, Turn } from "../turns.ts";
import {
  BrowserDisk,
  copiesOf,
  isHeld,
  isLeftover,
  leftovers,
  list,
  noRoom,
  peek,
  readLast,
  Taken,
  withRoom,
  writeLast,
  writeLastFolder,
} from "./browser.ts";
import {
  assetsIn,
  FolderDisk,
  isAsset,
  LAST,
  NO_FILE,
  type Place,
  type Write,
  whatOf,
} from "./disk.ts";
import { keepFolder, keptFolder } from "./folders.ts";

/** With so many bytes left there is nearly no room. */
const LITTLE = 100_000_000;
/** So long the engine has to stop when another page wants the project, in milliseconds. */
const STOPS = 2000;
/** What an engine said before it stopped is here after this time. */
const HEARD = 50;
/** So long until something that could not be saved is tried once more. */
const AGAIN = 5000;

type InBrowser = { disk: BrowserDisk; turn: Turn };

/** The folder in the browser that all of this is in, when there can be one. */
let root: FileSystemDirectoryHandle | undefined;
/** Why there is none. */
let denied = "";
let place: Place | undefined;
/** The files that are no records, when there is no place for them. */
let memory = new Map<string, Blob>();
/** The same for a project that is about to be opened. */
let carried = new Map<string, Blob>();
/** What still has to be done there. */
let writes: Write[] = [];
/** All of it as it is here, when somebody else changed it there and not all of this is written. */
let ours: ProjectFile[] | undefined;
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
let brought: InBrowser | undefined;
/** An earlier project that was read and can be used after that. */
let ready: InBrowser | undefined;
/** The open one, when it is the turn of this page and the engine still has to open it. */
let coming: InBrowser | undefined;
/** Whose turn it is in the open project, when that is in the browser. */
let turn: Turn | undefined;
/** Says that the project is here, or why not, when all that opening it wrote is done. */
let arrives: ((why: string) => void) | undefined;
/** Whether a command is not certain to stay. */
let ran = false;
/** Whether somebody chose to work on this project here, and not only another page went away. */
let chosen = true;
/** How often the engine went to another project, and who waits until it did what it was told. */
let uses = 0;
const turned: (() => void)[] = [];
/** Why an engine could not open these, by their ids. */
const refusals = new Map<string, string>();
/** Whether more than a word about the project was written since it was saved. */
let wrote = false;
let engine: { port: MessagePort; lock: string } | undefined;

let saving: Saving = {
  editing: "here",
  turnWhy: "",
  state: "none",
  why: "",
  folder: "",
  project: "",
  at: 0,
  full: false,
  exported: true,
  left,
  again: undefined,
  heard: 0,
};
/** How much of what the engine told the page knows to be heard. */
let known = 0;
/** When something is tried once more that could not be saved. */
let soon: ReturnType<typeof setTimeout> | undefined;
/** Whether the last write failed because there was no room, and whether little is left. */
let [refused, little] = [false, false];

function say(now: Partial<Saving>): void {
  const full = !!place && !place.folder && (refused || little);
  const project = place instanceof BrowserDisk ? place.id : "";
  saving = { ...saving, folder: place?.folder ?? "", project, ...now, full, left };
  known = saving.heard;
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

/** Does it, and removes what can be made again when there is no room for it in the browser. */
async function roomy(how: () => Promise<void>, to?: Place): Promise<void> {
  if (!root || to?.folder) return how();
  const own = [place, brought?.disk].map((it) => (it instanceof BrowserDisk ? it.id : ""));
  let went = true;
  try {
    went = await withRoom(root, own, how);
  } finally {
    if (went) measure();
  }
}

/** Does these that belong together, unless somebody else changed one of the files. */
async function together(place: Place, all: Write[]): Promise<void> {
  if (await place.isChanged?.(all)) {
    // Not one of them, or the journal says that they hold what they do not.
    ours = onto(ours ?? (await place.read(all)), all);
    writes.splice(0, 1 + all.length);
    return;
  }
  for (const [n, one] of all.entries()) {
    await roomy(() => place.do(one), place);
    wrote = true;
    // When the next one fails, all that are left are looked at again before another try.
    writes.splice(0, 2, ["files", String(all.length - 1 - n)]);
  }
  writes.shift();
}

async function work(place: Place): Promise<void> {
  try {
    do {
      for (let next = writes[0]; next; next = writes[0]) {
        if (next[0] === "files") {
          await together(place, writes.slice(1, 1 + Number(next[1])));
          continue;
        }
        await roomy(() => place.do(next), place);
        if (ours) ours = onto(ours, [next]);
        wrote ||= next[0] !== "exported";
        writes.shift();
      }
      await roomy(() => place.flush(), place);
      const now = settle;
      // It is written in the browser, wherever the project is.
      if (now) await roomy(now);
      if (settle === now) settle = undefined;
      // More can have come while this was done.
    } while (writes.length > 0);
    if (wrote) place.at = Date.now();
    if (place.outside) throw new Error(place.outside);
    [safe, refused, wrote, ran] = [true, false, false, false];
    say({ state: "saved", at: place.at });
    if (arrives) arrives("");
    else turn?.saved();
  } catch (error) {
    if (error instanceof Taken && turn) {
      busy = undefined;
      arrives?.(ELSEWHERE);
      loses(turn);
      return;
    }
    // It is this one that has the project, also when there is no room to write to it.
    arrives?.("");
    refused = noRoom(error);
    say({ state: "failed", why: whyNot(error) });
    measure();
    // Somebody else has to say which files are right first.
    if (!place.outside) trySoon();
  }
  busy = undefined;
}

/**
 * Whoever made room, or let go of the file, has done what was needed, and maybe changes nothing
 * any more. As long as it fails, the page goes on saying so.
 */
function trySoon(): void {
  clearTimeout(soon);
  soon = setTimeout(() => {
    if (place && !safe && !busy && saving.editing === "here") busy = work(place);
  }, AGAIN);
}

/** Comes back when everything is written, or says that this is not possible. */
async function finish(): Promise<boolean> {
  await busy;
  if (!safe && saving.editing !== "taken") write([]);
  await busy;
  return !safe;
}

/**
 * From here on this is where everything goes. What could not be written before is gone. With
 * `more` to write right after this, it is not saved yet.
 */
function use(next: Place | undefined, its?: Turn, more = false): void {
  place?.close();
  if (place instanceof BrowserDisk && chosen) passed.add(place.id);
  if (turn !== its) {
    coming = undefined;
    arrives?.(ELSEWHERE);
    turn?.close();
  }
  if (turn !== its || !its) chosen = !its || its.holds;
  [place, turn, writes, safe, settle, wrote, ran] = [next, its, [], true, undefined, false, false];
  [refused, little, mine, left, ours] = [false, false, false, "", undefined];
  const state = more ? "saving" : "saved";
  const why = next ? "" : denied;
  // It is only here when that is written down too.
  const editing = arrives ? saving.editing : !its || its.holds ? "here" : "tab";
  const about = { why, at: next?.at ?? 0, exported: true, editing, turnWhy: "" };
  say({ state: next ? state : "none", ...about });
  measure();
}

/** A place in the browser for a project that is not there yet. */
async function beginNew(root: FileSystemDirectoryHandle, more = false, example?: string) {
  const { disk, turn } = brought ?? (await make(root));
  brought = undefined;
  disk.example = example;
  use(disk, turn, more);
  claim();
}

async function make(root: FileSystemDirectoryHandle): Promise<InBrowser> {
  const disk = new BrowserDisk(root, newId("br"));
  const turn = new Turn(disk.id, does);
  await turn.open();
  return { disk, turn };
}

/** Whether what is done here goes to the project. Otherwise another page has it. */
const isOurs = () => saving.editing === "here" || (arrives !== undefined && !coming);

/** Does it after all that the engine said before. */
function inRow<T>(how: () => Promise<T>): Promise<T> {
  const done = telling.then(how);
  telling = done.then(
    () => {},
    () => {},
  );
  return done;
}

/** Comes back when it knows. All that it did before that was heard by then. */
function tellEngine(editing: Editing, files?: ProjectFile[]): Promise<void> {
  if (!engine) return Promise.resolve();
  engine.port.postMessage({ editing, files, uses } satisfies Turned);
  return new Promise((knows) => turned.push(knows));
}

/** Another page wants to go on with the project. Everything is saved first. */
async function gives(its: Turn): Promise<string> {
  const stops = its === turn ? tellEngine("tab") : undefined;
  await Promise.race([stops, new Promise((later) => setTimeout(later, STOPS))]);
  return inRow(async () => {
    if (its !== turn) return "it is just being opened there";
    // It came here just now, and the engine did not open it.
    if (coming) comesNot(true);
    if (saving.editing !== "here") return "";
    const failed = await finish();
    if (saving.editing !== "here") return "";
    if (failed) {
      tellEngine("here");
      return `it cannot be saved there: ${saving.why}`;
    }
    place?.close();
    mine = false;
    say({ editing: "tab" });
    return "";
  });
}

/** It is the turn of this page. What the other one did last is read after it can do no more. */
async function comes(its: Turn): Promise<string> {
  await tellEngine(saving.editing);
  const came = Promise.withResolvers<string>();
  const begin = async () => {
    if (its !== turn || !its.holds || !root || saving.editing === "taken") {
      return came.resolve(ELSEWHERE);
    }
    const disk = await BrowserDisk.find(root, its.id, true);
    const files = await disk.read();
    coming = { disk, turn: its };
    arrives = (why) => {
      arrives = undefined;
      if (!why) say({ editing: "here", turnWhy: "" });
      came.resolve(why);
    };
    tellEngine("here", files);
  };
  for (let again = true; again; ) {
    again = false;
    await inRow(begin).catch((error) => {
      again = isHeld(error);
      if (!again) came.resolve(whyNot(error));
      else if (its === turn) say({ turnWhy: "it is still being written there" });
    });
  }
  const why = await came.promise;
  if (why && its === turn && saving.editing !== "taken") {
    say({ editing: "tab", turnWhy: why });
    if (its.holds) its.leave(false);
  }
  return why;
}

/** The engine did not open the project, although it is the turn of this page. */
function comesNot(waits: boolean, why = "the engine did not open it"): void {
  if (!coming) return;
  coming.turn.leave(waits);
  coming = undefined;
  arrives?.(why);
}

/** Another page took the project, because this one did not answer for so long. */
async function loses(its: Turn): Promise<void> {
  await tellEngine("tab");
  await inRow(async () => {
    await busy;
    if (its === turn && saving.editing !== "taken") lost();
  });
}

/** What was done here and not saved is still here. Otherwise this page only looks from now on. */
function lost(): void {
  mine = false;
  if (ran) {
    turn?.leave(false);
    tellEngine("taken");
    say({ editing: "taken", state: "failed", why: "another tab took this project over" });
  } else look();
}

/** From here on this page only shows what the other one does. */
function look(): void {
  if (!turn) return;
  [writes, safe, ran] = [[], true, false];
  say({ editing: turn.wants ? "waiting" : "tab", state: "saved", why: "" });
  turn.leave(true);
  turn.read = -1;
  readAgain(turn);
}

/** Shows what is saved by now. That is done once at a time, and once more when there is news. */
async function readAgain(its: Turn): Promise<void> {
  if (its.reads) return;
  its.reads = true;
  const isLooking = () => its === turn && !its.holds && saving.editing !== "taken";
  while (isLooking() && its.read !== its.news) {
    its.read = its.news;
    await tellEngine(saving.editing);
    let shown: Promise<void> | undefined;
    const read = async () => {
      if (!isLooking() || !root) return;
      const { disk, files } = await BrowserDisk.watch(root, its.id);
      place = disk;
      say({ at: disk.at, exported: disk.exported, turnWhy: "" });
      shown = tellEngine(saving.editing, files);
    };
    await inRow(read).catch((error) => say({ turnWhy: whatOf(error) }));
    await shown;
  }
  its.reads = false;
}

const does: Does = {
  gives,
  comes,
  loses,
  hears: (its) => {
    if (its === turn) readAgain(its);
  },
};

/** Goes on with the project in this page. Comes back when that is possible, or says why not. */
async function editHere(): Promise<Refused | undefined> {
  const its = turn;
  if (!its || saving.editing === "here") return undefined;
  if (saving.editing === "taken") {
    const fix = "use project.keepInBrowser or project.followOther";
    return { refused: { code: "readOnly", say: "another tab took this project over", fix } };
  }
  chosen = true;
  say({ editing: "waiting", turnWhy: "" });
  const no = await its.take();
  if (no && its === turn && saving.editing === "waiting") {
    say({ editing: "tab", turnWhy: no.refused.say });
  }
  return no;
}

async function followOther(): Promise<Refused | undefined> {
  return inRow(async () => {
    if (saving.editing !== "taken") {
      return { refused: { code: "badValue", say: "nothing is waiting here" } };
    }
    look();
    return undefined;
  });
}

/** Makes such a place with all of these in it, or none. */
async function bring(those: Packed[] | "ours"): Promise<void> {
  const ours = those === "ours";
  const none = (): Assets => ({ all: [], lost: [] });
  const all = ours ? (await assets().catch(none)).all : those;
  const before = brought;
  brought = undefined;
  await before?.disk.remove();
  before?.turn.close();
  carried = new Map();
  if (all.length === 0) return;
  if (!root) {
    for (const { path, bytes } of all) carried.set(path, bytes as Blob);
    return;
  }
  brought = await make(root);
  const { disk } = brought;
  for (const { path, bytes } of all) {
    try {
      await roomy(() => disk.put(path, bytes as Blob));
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

/** The next visit begins with this folder. What is missing for that keeps nobody from saving. */
async function goesOn(root: FileSystemDirectoryHandle, disk: FolderDisk, moved?: string) {
  await keepFolder(disk.root).catch(() => {});
  const last = writeLastFolder(root, disk.folder, moved);
  if (moved === undefined) return last.catch(() => {});
  await last;
  await BrowserDisk.leave(root, moved, disk.folder).catch(() => {});
}

/** Another page can have made its own project the last one. */
async function hear(): Promise<void> {
  const disk = place;
  if (!root || !(disk instanceof BrowserDisk)) return;
  const said = await readLast(root).catch(() => undefined);
  if (!said || !mine || place !== disk) return;
  if (said.project === disk.id) {
    // It opens again, but more was done in a folder. The next change here is later than that.
    mine = !said.folder;
    return;
  }
  [mine, left] = [false, "this"];
  say({});
}
try {
  new BroadcastChannel(LAST).onmessage = hear;
} catch {
  // Then no other page is heard. This one still saves.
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
  uses++;
  // The engine that asked for it can be gone.
  drop();
  comesNot(true);
  root ??= await browser();
  const kept = { browser: !!root, why: "" };
  if (place) {
    await busy;
    const [folder, editing] = [place.folder, isOurs() ? "here" : saving.editing];
    if (root && turn && !isOurs() && editing !== "taken") {
      const { disk, files } = await BrowserDisk.watch(root, turn.id);
      place = disk;
      return { ...kept, files, folder, editing };
    }
    try {
      const files = ours ?? (await place.read(writes));
      return { ...kept, files: onto(files, writes), folder, editing };
    } catch (error) {
      if (!root || !turn || editing !== "taken") throw error;
      // The other one needed the room. Only the engine still had what was done here.
      look();
      const { files } = await BrowserDisk.watch(root, turn.id);
      return { ...kept, files, folder, editing: "tab", why: "What you did here last is lost" };
    }
  }
  if (!root) {
    // Another engine opens the same project again, and cannot bring its files.
    carried = new Map(memory);
    use(undefined);
    return undefined;
  }
  const none = { ...kept, files: [], folder: "", editing: "here" as const };
  try {
    const { project, folder, why } = await readLast(root);
    if (why) throw new Error(why);
    if (folder) saving.again = { name: folder, folder: await keptFolder(folder) };
    if (project) {
      const { files, disk, turn: its } = await openOne(root, project);
      use(disk, its);
      say({ exported: disk.exported });
      if (its.holds) mine = true;
      else goOnLooking(its);
      hear();
      return { ...none, files, editing: saving.editing };
    }
  } catch (error) {
    none.why = `The last project could not be opened: ${whatOf(error)}`;
  }
  await beginNew(root);
  return none;
}

const ELSEWHERE = "another tab has it";

/** Reads one that is there, to go on with it or only to look when another page has it. */
async function openOne(root: FileSystemDirectoryHandle, id: string) {
  const turn = new Turn(id, does);
  try {
    if (!(await turn.open())) return { ...(await BrowserDisk.watch(root, id)), turn };
    const disk = await BrowserDisk.find(root, id);
    return { disk, files: await disk.read(), turn };
  } catch (error) {
    turn.close();
    throw error;
  }
}

/** Waits for the turn of this page, and reads what was saved since the project was read. */
function goOnLooking(its: Turn): void {
  its.wait();
  readAgain(its);
}

/** A page that is closed while it brings a project leaves what it has brought by then. */
async function tidy(root: FileSystemDirectoryHandle): Promise<void> {
  for (const id of await leftovers(root)) {
    await navigator.locks.request(`kino:${id}`, { ifAvailable: true }, async (lock) => {
      // Whoever still works on it holds the lock, and could have been done just before this.
      if (lock && (await isLeftover(root, id))) await new BrowserDisk(root, id).remove();
    });
  }
}

/** Nobody wants the project that was read last any more. */
function drop(): void {
  ready?.turn.close();
  ready = undefined;
}

/** Reads a project that is in the browser. All that can go wrong does so here, and not later. */
async function earlier(project: string): Promise<Earlier> {
  drop();
  if (place instanceof BrowserDisk && place.id === project) return "here";
  const seen = root && (await peek(root, project));
  if (!root || !seen) return "unknown";
  const why = seen.why || refusals.get(project);
  if (why) throw new Error(why);
  const { files, ...it } = await openOne(root, project);
  ready = it;
  return files;
}

/** The same for a copy of an example, as long as nobody changed it. */
async function untouched(example: string): Promise<Earlier> {
  await busy;
  const open = place instanceof BrowserDisk ? place : undefined;
  if (open?.example === example && saving.exported && safe) return "here";
  for (const id of root ? await copiesOf(root, example) : []) {
    const files = !(await isOpen(id)) && (await earlier(id).catch(() => undefined));
    if (files) return files;
  }
  return "unknown";
}

/** What is in the browser, the newest first. */
async function projects(): Promise<Project[]> {
  if (!root) throw new Error(`this browser cannot keep projects${denied && `: ${denied}`}`);
  const all = await list(root);
  const { held = [] } = await navigator.locks.query();
  const taken = new Set(held.map(({ name }) => name));
  const [open, own] = [place instanceof BrowserDisk ? place : undefined, ready?.disk.id];
  const rows = all.map(({ files: _, ...one }) => {
    // What the disk says about this one can be a little older.
    if (open?.id === one.id) {
      return { ...one, at: open.at || one.at, size: open.size, open: "here" as const, why: "" };
    }
    const elsewhere = one.id !== own && taken.has(`kino:${one.id}`);
    const why = one.why || (refusals.get(one.id) ?? "");
    return { ...one, open: elsewhere ? ("elsewhere" as const) : ("" as const), why };
  });
  return rows.sort((a, b) => b.at - a.at || (a.id < b.id ? 1 : -1));
}

/** All that is there of one of them. It does not have to be whole. */
async function raw(project: string): Promise<Raw | undefined> {
  if (place instanceof BrowserDisk && place.id === project) await busy;
  const seen = root && (await peek(root, project, true));
  if (seen?.files.length === 0) throw new Error(seen.why);
  return seen && { name: seen.name, files: seen.files };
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

/** For these somebody waits. */
const ANSWERED: Tell["do"][] = [
  "last",
  "opened",
  "look",
  "bring",
  "finish",
  "file",
  "put",
  "earlier",
];

/** What somebody waits for. */
async function answer(tell: Tell): Promise<Told | undefined> {
  if (tell.do === "last") return { kept: await last() };
  if (tell.do === "opened") {
    // Nobody waits for that, and whoever opened the page did not have to.
    if (root) tidy(root).catch(() => {});
    return undefined;
  }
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
  if (tell.do === "earlier") {
    const { project = "", example } = tell;
    const files = await (example ? untouched(example) : earlier(project));
    return { earlier: files, editing: ready && !ready.turn.holds ? "tab" : "here" };
  }
  if (tell.do !== "look") return undefined;
  const disk = new FolderDisk(tell.folder);
  const files = await disk.read().catch((error) => {
    throw tell.again
      ? new Error(`the folder ${disk.folder} cannot be read: ${whatOf(error)}`)
      : error;
  });
  // The same as `open_to_save` in the engine: where nothing is in this file, there is no project.
  const empty = !files.some(({ path, bytes }) => path === "project.json" && bytes.length > 0);
  if (empty && tell.again) throw new Error(`no project is in the folder ${disk.folder} any more`);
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
  if (!isOurs()) {
    if (isAsset(path)) throw new Error(ELSEWHERE);
    return;
  }
  if (!place) {
    if (isAsset(path)) memory.set(path, bytes);
    return;
  }
  // The names of files change all at once, so nothing else may be on its way.
  if (isAsset(path) && (await finish()))
    throw new Error(`the project cannot be saved: ${saving.why}`);
  const to = place;
  const how = () => to.put(path, bytes);
  // A copy is not worth it to remove others.
  await (isAsset(path) ? roomy(how, to) : how());
}

async function assets(): Promise<Assets> {
  if (place) return assetsIn(place);
  return { all: [...memory].map(([path, bytes]) => ({ path, bytes })), lost: [] };
}

/** With a mark before those that replace files in a folder, which anybody can change. */
function marked(all: Write[]): Write[] {
  if (!place?.folder || !all.some(([what]) => what === "rename" || what === "remove")) return all;
  return [["files", String(all.length)], ...all];
}

async function follow(tell: Tell): Promise<void> {
  if (tell.do === "use") {
    uses++;
    // What is still being written goes to where it was, and nothing after it does.
    await busy;
    // What only the project before this one needed is gone with it.
    [memory, carried] = [carried, new Map()];
    const [more, ours] = [tell.writes.length > 0, isOurs()];
    if (tell.place !== "earlier") drop();
    const it = tell.place === "turn" ? coming : ready;
    [ready, coming] = [undefined, tell.place === "turn" ? undefined : coming];
    if (tell.place === "turn" && !it) {
      // Another page asked for it meanwhile, and got it.
      tellEngine("tab");
    } else if (it) {
      const { holds } = it.turn;
      use(it.disk, it.turn, holds);
      say({ exported: it.disk.exported });
      if (!holds) {
        // Another page has it, or took it while it was opened here.
        tellEngine("tab");
        return goOnLooking(it.turn);
      }
      claim();
      // Also without anything to write it is the last one from now on.
      safe = false;
    } else if (tell.place === "new" && root) await beginNew(root, more, tell.example);
    else if (tell.place === "folder" && looked) {
      const [all, from, { disk, empty }] = [root, place, looked];
      // It moved there from the browser, and what is left behind is an old one now.
      const moved = empty && ours && from instanceof BrowserDisk ? from.id : undefined;
      saving.again = undefined;
      use(disk, undefined, more);
      if (all) {
        settle = () => goesOn(all, disk, moved);
        // Also without anything to write it is the last one from now on.
        safe = false;
      }
    } else use(undefined);
    write(marked(tell.writes));
  } else if (tell.do === "comesNot") comesNot(false, tell.why);
  else if (tell.do === "drop") {
    if (ready && tell.why) refusals.set(ready.disk.id, tell.why);
    drop();
  } else if (!isOurs()) {
    // The engine did this before it knew that another page has the project.
    if (tell.do !== "write" || !(tell.run || saving.editing === "taken")) return;
    writes.push(...tell.writes, ...tell.files);
    ran = true;
    if (saving.editing !== "taken") lost();
  } else if (tell.do === "write" && !tell.run) write([...tell.writes, ...marked(tell.files)]);
  else if (tell.do === "write" || tell.do === "exported") {
    const exported = tell.do === "exported";
    // It has to be written down before the first thing that makes it wrong.
    const news: Write[] = [["exported", "", exported ? "yes" : "no"]];
    const isLeft = !exported && place instanceof BrowserDisk && place.isLeft;
    const all = saving.exported === exported && !isLeft ? [] : news;
    saving.exported = exported;
    if (!exported) claim();
    if (tell.do !== "write") return write(all);
    [ran, chosen] = [true, true];
    write([...all, ...marked(tell.writes), ...marked(tell.files)]);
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
    // An engine that was never there opened nothing.
    if (place || saving.why) say({});
  }
  [engine, uses] = [next, 0];
  for (const knows of turned.splice(0)) knows();
  next.port.onmessage = ({ data }: MessageEvent<Tell>) => {
    if (data.do === "turned") return turned.shift()?.();
    telling = telling.then(async () => {
      if (ANSWERED.includes(data.do)) {
        next.port.postMessage(await answer(data).catch((error) => ({ why: whyNot(error) })));
      } else {
        saving.heard++;
        await follow(data).catch((error) => say({ state: "failed", why: whatOf(error) }));
        // Or the page thinks that something is still on its way.
        if (known < saving.heard) say({});
      }
    });
  };
}

async function answerPage(ask: Extract<SaverAsk, { n: number }>): Promise<SaverSays> {
  const { n } = ask;
  try {
    if (ask.do === "raw") return { n, raw: await raw(ask.project) };
    if (ask.do === "editHere") return { n, refused: await editHere() };
    if (ask.do === "followOther") return { n, refused: await followOther() };
    return { n, list: await projects() };
  } catch (error) {
    return { n, why: whatOf(error) };
  }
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
  } else if ("n" in data) {
    answerPage(data).then((says) => self.postMessage(says));
  } else {
    measure();
    used().then((used) => self.postMessage({ used } satisfies SaverSays));
  }
};
