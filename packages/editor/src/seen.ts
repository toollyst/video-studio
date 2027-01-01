import type { FilmFrames, Outline, Refused } from "./bridge/messages.ts";
import { nearestFrame } from "./bridge/time.ts";
import { camerasIn } from "./names.ts";

/**
 * What was chosen to look at: a film, or a scene and one of its cameras. `instead` is the film in
 * which there was nothing to see yet.
 */
export type Show = { show: string; camera: string; instead?: string };
export type Seen = ReturnType<typeof seen>;

/**
 * The film that was chosen, or the scene and its camera. When it is not there or has no frame,
 * the first scene, and never another film. `frames` are those of the films, in their order. As
 * long as it is not known whether one has a frame, or how many at a new rate, there is `waiting`.
 * `n` is the frame at the moment that is wanted, or the last one there is.
 */
export function seen(
  outline: Outline | undefined,
  frames: (FilmFrames | Refused | undefined)[],
  { show, camera: wanted }: Show,
  moment: number,
) {
  const scenes = outline?.scenes ?? [];
  const framesOf = new Map<string, FilmFrames>();
  const films = (outline?.films ?? []).filter(({ id }, at) => {
    const all = frames[at];
    if (!all || "refused" in all || all.frames === 0) return false;
    framesOf.set(id, all);
    return true;
  });
  let scene = scenes.find(({ id }) => id === show);
  const film = scene ? undefined : films.find(({ id }) => id === show);
  const unknown = !scene && !film && frames.includes(undefined);
  if (!film && !unknown) scene ??= scenes[0];
  const cameras = outline && scene ? camerasIn(outline, scene.id) : [];
  const camera = cameras.find(({ id }) => id === wanted) ?? cameras[0];
  const all = film && framesOf.get(film.id);
  const waiting = unknown || (all !== undefined && all.fps.join() !== film?.fps.join());
  const n = all ? Math.min(nearestFrame(moment, all.fps), all.frames - 1) : 0;
  return { films, film, frames: all, n, scene, cameras, camera, waiting };
}
