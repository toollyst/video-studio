import type { FilmFrames, Outline, Refused } from "./bridge/messages.ts";
import { nearestFrame } from "./bridge/time.ts";

/** What was chosen to look at: a film, or a scene and one of its cameras. */
export type Show = { show: string; camera: string };
export type Seen = ReturnType<typeof seen>;

/**
 * The film that was chosen, or the scene and its camera. When it is not there, the first film
 * that has a frame, and without any the first scene. `frames` are those of the films, in their
 * order. As long as it is not known whether one has a frame, or how many at a new rate, there is
 * `waiting`. `n` is the frame at the moment that is wanted, or the last one there is.
 */
export function seen(
  outline: Outline | undefined,
  frames: (FilmFrames | Refused | undefined)[],
  { show, camera: wanted }: Show,
  moment: number,
) {
  const { scenes = [], entities = [], placements = [] } = outline ?? {};
  const framesOf = new Map<string, FilmFrames>();
  const films = (outline?.films ?? []).filter(({ id }, at) => {
    const all = frames[at];
    if (!all || "refused" in all || all.frames === 0) return false;
    framesOf.set(id, all);
    return true;
  });
  let scene = scenes.find(({ id }) => id === show);
  const film = scene ? undefined : (films.find(({ id }) => id === show) ?? films[0]);
  const unknown = !scene && !film && frames.includes(undefined);
  if (!film && !unknown) scene ??= scenes[0];
  const kinds = new Map(entities.map(({ id, kind }) => [id, kind]));
  const cameras = placements.filter(
    (one) => one.scene === scene?.id && kinds.get(one.entity) === "camera",
  );
  const camera = cameras.find(({ id }) => id === wanted) ?? cameras[0];
  const all = film && framesOf.get(film.id);
  const waiting = unknown || (all !== undefined && all.fps.join() !== film?.fps.join());
  const n = all ? Math.min(nearestFrame(moment, all.fps), all.frames - 1) : 0;
  return { films, film, frames: all, n, scene, cameras, camera, waiting };
}
