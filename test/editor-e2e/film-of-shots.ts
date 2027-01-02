// Films made of shots that begin at a moment one knows, and what such a film really shows.
import type { Any } from "./a-editor.ts";
import { expect } from "./bc-app.ts";
import type { FilmEditor } from "./bc-editor.ts";

export const FRAME = 29_400_000;

/** A shot: which frame of the scene it begins with, how many it has, and how fast it goes. */
export type Shot = { from: number; frames: number; speed: number };
/** A film whose second shot begins where the first one ends, and the third one somewhere else. */
export const THREE: Shot[] = [
  { from: 24, frames: 48, speed: 1 },
  { from: 48, frames: 24, speed: 1 },
  { from: 24, frames: 48, speed: 1 },
];
export const ALL_SPEEDS: Shot[] = [
  { from: 24, frames: 48, speed: 1 },
  { from: 48, frames: 24, speed: 2 },
  { from: 71, frames: 48, speed: -1 },
  { from: 36, frames: 24, speed: 0 },
  { from: 60, frames: 1, speed: 1 },
  { from: 100, frames: 48, speed: 0.5 },
];

/** Closes the panel again, because a long answer leaves the picture no room. */
export async function command(editor: FilmEditor, name: string, args: object = {}) {
  const answer = (await editor.command(name, args)) as Any;
  await editor.press("All commands");
  return answer;
}
export async function does(editor: FilmEditor, name: string, args: object) {
  expect(JSON.stringify(await editor.command(name, args)), name).toContain("Done");
}
let made = 0;
/** An id of its own kind that is not there yet. */
export const id = (kind: string) =>
  `${kind}_01kdvd${String(Date.now() * 1000 + made++).padStart(20, "0")}`;

/** A film of these shots in place of the first one. Gives the ids. */
export async function shots(editor: FilmEditor, all: Shot[] = THREE) {
  const was = await command(editor, "project.outline");
  const [of, scene] = [was.films[0].id as string, was.scenes[0].id as string];
  const camera = was.entities.find((one: Any) => one.kind === "camera").id;
  const place = was.placements.find((one: Any) => one.entity === camera).id;
  const made: string[] = [];
  for (const { from, frames, speed } of all) {
    const shot = id("sh");
    made.push(shot);
    const length = Math.round(frames * (Math.abs(speed) || 1)) * FRAME;
    // One that goes backwards begins with the last moment of what it takes.
    const t = (speed < 0 ? from - frames * -speed + 1 : from) * FRAME;
    await does(editor, "shot.add", { id: shot, film: of, scene, camera: place, length, t });
    if (speed === 1) continue;
    const rate = speed === 0.5 ? [1, 2] : [speed, 1];
    const keep = speed === 0 && { keep: "length" };
    await does(editor, "shot.setTimeMap", { shot, rate, ...keep });
  }
  await does(editor, "shot.delete", { shot: was.shots[0].id });
  await editor.press("All commands");
  await editor.enter("join");
  return { film: of, scene, shots: made };
}

/** What the film really shows: the first and the last moment of each shot, in frames. */
export async function shown(editor: FilmEditor) {
  const of = (await command(editor, "project.outline")).films[0].id;
  const all = (await command(editor, "film.frames", { film: of })).shots as Any[];
  const at = async (n: number) => {
    const { t } = (await editor.command("film.at", { film: of, T: n * FRAME })) as Any;
    return Math.round((t / FRAME) * 2) / 2;
  };
  const is = [];
  for (const { first, frames } of all)
    is.push({ frames, first: await at(first), last: await at(first + frames - 1) });
  await editor.press("All commands");
  return is;
}
export const expected = (all: Shot[]) =>
  all.map(({ from, frames, speed }) => ({
    frames,
    first: from + 0,
    last: from + (frames - 1) * speed,
  }));
export const lengths = async (editor: FilmEditor) =>
  (await editor.shots()).map(({ frames }) => frames);
