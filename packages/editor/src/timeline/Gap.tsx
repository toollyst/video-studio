import { type ReactNode, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { FilmFrames, FilmLook, Look, Outline } from "../bridge/messages.ts";
import { flicks, nearestFrame, startOf } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { defaults } from "../defaults/defaults.ts";
import { byId } from "../names.ts";
import { useLastly } from "../use.ts";
import { Amount } from "../values/Amount.tsx";
import type { Part } from "./play.ts";

/** A day is more than anybody adds at once by hand. */
const MOST = 86_400;

type Props = {
  engine: Engine | undefined;
  outline: Outline;
  /** What is on screen: this scene, and a film when it shows its shots. */
  scene: string | undefined;
  film: Outline["films"][number] | undefined;
  frames: FilmFrames | undefined;
  look: Look | FilmLook;
  /** The moment of a scene that is seen alone. */
  seconds: number;
  part: Part;
  playing: boolean;
  /** What is to be said about what was done, where nothing else says it. */
  children: ReactNode;
};

/** More time in the scene on screen, or a part of it taken out. All that comes later goes along. */
export function Gap(props: Props) {
  const { engine, outline, film, frames, look, seconds, part, playing } = props;
  const [open, setOpen] = useState(false);
  const [more, setMore] = useState(defaults.value.editor.moreTime);
  const scene = ("scene" in look ? look.scene : props.scene) ?? undefined;
  const t = "t" in look ? look.t : flicks(seconds);
  const shot = "shot" in look ? byId(outline.shots, look.shot ?? "") : undefined;
  const d = wholeFrames(flicks(more), film && shot?.rate, film?.fps);
  // While it plays this would be about another moment all the time.
  const asks = open && !playing && scene ? engine : undefined;
  const longer = useLastly(asks, "scene.timeEffect", { scene, t, d });

  const isPart = film && frames && (part.from !== null || part.to !== null);
  const end = part.to === null ? frames?.frames : nearestFrame(part.to, frames?.fps ?? [24, 1]) + 1;
  const its = isPart && {
    part: [part.from ?? 0, startOf(end ?? 0, frames.fps)] as [number, number],
    film: film.id,
  };
  const shorter = useLastly(its ? asks : undefined, "scene.timeEffect", { scene, ...its });
  const gone = shorter && "gone" in shorter ? shorter.gone : [];
  const numbers = gone.map((id) => byId(outline.shots, id)?.number).filter(Boolean);
  const off = its
    ? shorter && "refused" in shorter
      ? shorter.refused.say
      : undefined
    : film
      ? 'Choose the part with "Part from here" and "Part to here"'
      : "A part is chosen in a film";
  return (
    <details data-gap onToggle={({ currentTarget }) => setOpen(currentTarget.open)}>
      <summary data-do="view.hide">More or less time</summary>
      {open && (
        <>
          <p>
            <Amount
              label="Seconds"
              does="scene.insertTime"
              value={more}
              min={0.001}
              max={MOST}
              step={0.1}
              set={(is) => {
                if (!(is >= 0.001 && is <= MOST)) return `It is 0.001 to ${MOST} seconds`;
                setMore(is);
                return undefined;
              }}
            />{" "}
            <Do
              name="scene.insertTime"
              given={{ scene, d }}
              off={scene ? undefined : "This shot shows no scene"}
            >
              Add time here
            </Do>{" "}
            <output>{playing ? "" : says(longer)}</output>
          </p>
          <p>
            <Do
              name="scene.removeTime"
              given={{ scene, ...its, ...(gone.length > 0 && { shots: "delete" }) }}
              off={off}
            >
              {gone.length > 0 ? "Take the part and these shots out" : "Take the part out"}
            </Do>{" "}
            <output>
              {!its || playing ? "" : says(shorter)}
              {its && numbers.length > 0 && ` Nothing is left of ${numbers.join(", ")}.`}
            </output>
          </p>
        </>
      )}
      {props.children}
    </details>
  );
}

/**
 * So much time that the shot on screen gets whole frames of it. Only those can be chosen as a part,
 * and so the same can be taken out again.
 */
function wholeFrames(d: number, speed?: readonly number[] | null, fps?: FilmFrames["fps"]): number {
  const [a = 1, b = 1] = speed ?? [];
  if (!fps || a === 0) return d;
  const times = Math.abs(a / b);
  return Math.round(startOf(Math.max(nearestFrame(d / times, fps), 1), fps) * times);
}

/** What it does to the shots, in words. */
function says(is: ReturnType<typeof useLastly<"scene.timeEffect">>): string {
  if (!is || "refused" in is) return "";
  const { shots, frames } = is;
  if (shots === 0) return "No shot changes.";
  const many = Math.abs(frames);
  const how = many === 1 ? "1 frame" : `${many} frames`;
  const which = shots === 1 ? "1 shot changes" : `${shots} shots change`;
  if (frames === 0) return `${which}, and the films stay as long as they are.`;
  return `${which}, ${how} ${frames > 0 ? "more" : "less"} in all films.`;
}
