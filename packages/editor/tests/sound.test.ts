import { expect, test } from "vitest";
import { JobList } from "../src/bridge/job-list.ts";
import type { Mixed, Reader, ReaderAsk } from "../src/bridge/media/pictures.ts";
import { SoundWork } from "../src/bridge/media/sounds.ts";
import { inRows, type Sound, type Track } from "../src/sound/Lanes.tsx";
import { cutSilence, putSound } from "../src/sound/put.ts";

const KIND = { format: "wav", rate: 48000, channels: 2, bits: 24, float: false };
const FILE = { ...KIND, asset: "9f", name: "a door.WAV", length: 70, silence: 0 };
const track = (track: string, bus: string, locked = false): Track => {
  return { track, name: "", bus, on: true, solo: false, locked, heard: true };
};
type More = { track?: string; isShot?: boolean; isScene?: boolean; name?: string };
const put = (tracks: Track[], more: More = {}) => {
  const { track, isShot = true, isScene = true, name = FILE.name } = more;
  const file = { ...FILE, name };
  const said = putSound({ id: "au_1", film: "fi_1", file, t: 5, isShot, isScene, tracks, track });
  if (said.name !== "batch") throw new Error();
  return said.args.commands as { name: string; args: Record<string, unknown> }[];
};

test("a sound goes onto the track that is meant, and there is always one", () => {
  const [made, clip, goes] = put([]);
  expect(made).toMatchObject({ name: "audio.addTrack", args: { bus: "effects" } });
  expect(clip?.args).toMatchObject({ track: made?.args.id, asset: "9f", name: "a door", at: 5 });
  expect([clip?.args.len, goes?.args]).toEqual([70, { clip: "au_1", to: "shot" }]);
  const both = [track("tr_1", "music", true), track("tr_2", "music"), track("tr_3", "dialogue")];
  // Not onto a locked one by chance, and music does not go with a shot.
  expect(put(both).map(({ args }) => args.track)).toEqual(["tr_2"]);
  // Whoever asks for that one is told why it cannot be.
  expect(put(both, { track: "tr_1" })[0]?.args.track).toBe("tr_1");
  expect(put(both, { track: "tr_3" }).map(({ name }) => name)).toEqual([
    "audio.addClip",
    "audio.setClip",
  ]);
  // What somebody says belongs to its scene, and what is all around ends with it.
  const goesOf = (bus: string, more?: More) => put([track("tr_1", bus)], more)[1]?.args;
  expect(goesOf("dialogue")).toEqual({ clip: "au_1", to: "scene" });
  expect(goesOf("ambience")).toEqual({ clip: "au_1", to: "scene", onShotEnd: "cut" });
  expect(goesOf("ambience", { isScene: false })).toMatchObject({ to: "shot" });
  // Without a picture there is no shot that it could go with.
  expect(put(both, { track: "tr_3", isShot: false })).toHaveLength(1);
  expect(put(both, { name: `${"😀".repeat(300)}.wav` })[0]?.args.name).toBe("😀".repeat(200));
  expect(put(both, { name: "a.wav.mp3" })[0]?.args.name).toBe("a.wav");
});

test("what is heard comes to where the silence began", () => {
  const said = cutSilence({ sound: "au_1", at: 50 } as Sound, 7);
  expect(said.name === "batch" && said.args.commands).toEqual([
    { name: "audio.trimClip", args: { clip: "au_1", start: 7 } },
    { name: "audio.setClip", args: { clip: "au_1", at: 50 } },
  ]);
});

test("sounds that are heard at the same time stand below each other", () => {
  const sound = (start: number, end: number | null) => ({ start, end }) as Sound;
  const rows = (all: [number, number | null][]) => {
    const [its, rows] = inRows(all.map(([start, end]) => sound(start, end)));
    return [its.map(([{ start }, row]) => [start, row]), rows];
  };
  expect(rows([])).toEqual([[], 1]);
  // One that begins where another one ends does not cover it.
  const all: [number, number | null][] = [
    [5, 9],
    [0, 5],
    [4, 6],
    [6, null],
    [20, 21],
  ];
  expect(rows(all)).toEqual([
    [
      [0, 0],
      [4, 1],
      [5, 0],
      [6, 1],
      [20, 0],
    ],
    2,
  ]);
});

/** Somebody who mixes three pieces, each of them one letter. */
function mixer() {
  const asked: ReaderAsk[] = [];
  let [left, open] = [4, 0];
  const read = () => {
    open++;
    const ask = async (ask: ReaderAsk): Promise<Mixed> => {
      asked.push(ask);
      left--;
      const letter = (is: string | undefined) =>
        new TextEncoder().encode(is) as Uint8Array<ArrayBuffer>;
      const all = { piece: letter("dcba"[left]), needed: left === 2 ? ["9f", "aa"] : [], left };
      // Only at the end anybody knows what stands at the beginning.
      return left ? { ...all, said: "" } : { ...all, said: "2 sounds", head: letter("head ") };
    };
    return { ask, close: () => void open-- } as unknown as Pick<Reader, "ask" | "close">;
  };
  return { asked, read, open: () => open };
}

test("the sounds of a film come in pieces, and get the files that they need", async () => {
  const { asked, read, open } = mixer();
  const told: unknown[] = [];
  const made: [string, Blob | undefined][] = [];
  const door = new Blob(["door"]);
  const list = new Uint8Array([1]);
  const files = new Map([["9f", Promise.resolve<Blob | undefined>(door)]]);
  const says = {
    done: (...how: number[]) => told.push(how),
    made: (what: string, file: Blob | undefined) => made.push([what, file]),
    found: () => {},
  };
  const work = new SoundWork({ list, files }, says, ".flac", read);
  while ((await work.step()) === "more");
  const none = { give: [] };
  // One that is not there is said too, and the one who mixes says why it is silent.
  const give = [
    ["9f", door],
    ["aa", undefined],
  ];
  expect(asked).toEqual([{ list, into: ".flac" }, { give: [] }, { give }, none]);
  expect(told).toEqual([
    [0, 3],
    [1, 3],
    [2, 3],
    [3, 3],
  ]);
  expect([made[0]?.[0], await made[0]?.[1]?.text(), made[0]?.[1]?.type]).toEqual([
    "2 sounds",
    "head abcd",
    "audio/flac",
  ]);
  work.free();
  expect(open()).toBe(0);
});

test("nothing comes of sounds that nobody wants any more", async () => {
  const { read, open } = mixer();
  const made: string[] = [];
  const says = { done: () => {}, made: (what: string) => made.push(what), found: () => {} };
  const work = new SoundWork({ list: new Uint8Array(), files: new Map() }, says, ".flac", read);
  await work.step();
  const last = work.step();
  work.free();
  expect(await last).toBe("done");
  expect([made, open()]).toEqual([[], 0]);
});

test("what is only listened to is not given out as a file", async () => {
  const saved: string[] = [];
  const list = new JobList((_, name) => saved.push(name));
  list.use(async () => "");
  URL.createObjectURL = () => "blob:1";
  const ids: string[] = [];
  list.use(async (ask) => {
    if (ask.do === "addJob") ids.push(ask.id);
    return "";
  });
  for (const as of ["listen", "sound"] as const) await list.add({ film: "fi_1", as }, "Mine");
  for (const id of ids) list.made(id, new Blob());
  expect(saved).toEqual(["Mine.wav"]);
  expect(ids.map((id) => [list.asked(id)?.as, list.file(id)?.url])).toEqual([
    ["listen", "blob:1"],
    ["sound", "blob:1"],
  ]);
});
