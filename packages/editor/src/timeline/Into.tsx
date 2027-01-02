import type { Args, Outline } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND, nearestFrame, type Rate } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { byId, placementName, quietCamera } from "../names.ts";
import { framesText, type Source, sourceWith } from "./into.ts";

export type Puts = "shot.insert" | "shot.overwrite" | "shot.replace";
/** The two parts are not as long, and somebody has to say what counts. */
export type Unlike = { name: Puts; scene: number; film: number };

type Props = {
  outline: Outline;
  source: Source;
  fps: Rate;
  /** The moment of the scene, when it is seen alone. */
  now: number | undefined;
  /** What the moment of the film is called where it would begin, when that is not on screen. */
  at: string | undefined;
  unlike: Unlike | undefined;
};

const seconds = (t: number) => `${(t / FLICKS_PER_SECOND).toFixed(2)} s`;

/** The part of a scene that is meant, and the ways to put it into the film. */
export function Into({ outline, source, fps, now, at, unlike }: Props) {
  const { scene, camera, from, to } = source;
  const both = from !== undefined && to !== undefined;
  // Where nobody hears of a camera, there is none to name.
  const by = quietCamera(outline, scene) ? "" : placementName(outline, camera);
  const here = (end: "from" | "to", t: number) => {
    const { from, to } = sourceWith(source, end, t);
    return { scene, from, to } as Args["view.setPart"];
  };
  const part = both
    ? `${seconds(from)} – ${seconds(to)} · ${framesText(nearestFrame(to - from, fps))}`
    : from !== undefined
      ? `from ${seconds(from)}`
      : to !== undefined
        ? `up to ${seconds(to)}`
        : "from what is seen on";
  const end = { scene, ...(camera && { camera }), from, to } as Args["shot.insert"];
  const fits = (fit: string) => (unlike ? { fit } : {}) as Pick<Args["shot.insert"], "fit">;
  return (
    <p data-into>
      {now !== undefined && (
        <>
          <Do name="view.setPart" given={here("from", now)}>
            Scene part from here
          </Do>{" "}
          <Do name="view.setPart" given={here("to", now)}>
            Scene part to here
          </Do>{" "}
        </>
      )}
      <span data-source>
        {[byId(outline.scenes, scene)?.name, by, part].filter(Boolean).join(" · ")}
      </span>
      {at && ` into the film at ${at}`} <Do name="shot.insert">Insert</Do>{" "}
      <Do name="shot.overwrite">Overwrite</Do> <Do name="shot.replace">Replace the shot</Do>{" "}
      <Do name="shot.insert" given={end} off={both ? undefined : "Choose both ends in the scene"}>
        Put at the end
      </Do>{" "}
      {unlike && (
        <span role="alertdialog" aria-label="The parts are not as long" data-unlike>
          The scene has {framesText(unlike.scene)} and the film {framesText(unlike.film)}:{" "}
          <Do name={unlike.name} given={fits("speed")}>
            Change the speed
          </Do>{" "}
          {unlike.name !== "shot.replace" && (
            <Do name={unlike.name} given={fits("scene")}>
              As long as in the scene
            </Do>
          )}{" "}
          <Do name={unlike.name} given={fits("film")}>
            As long as in the film
          </Do>
        </span>
      )}
    </p>
  );
}
