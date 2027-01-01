import type { Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { placementName, quietCamera } from "../names.ts";
import type { Seen } from "../seen.ts";

type Props = {
  outline: Outline;
  seen: Seen;
  /** The shot on screen, and its place in the film. */
  shot: Outline["shots"][number] | undefined;
  number: number;
  /** The camera that the shot is only seen by, when it is not its own. */
  preview: string | undefined;
  /** Whether somebody looks from anywhere right now. */
  free: boolean;
};

/** Says what the big picture shows: the film, or something that is not in it. */
export function Seeing({ outline, seen, shot, number, preview, free }: Props) {
  const { film, scene, camera } = seen;
  const name = (id: string | null | undefined) => (id ? placementName(outline, id) : "no camera");
  // Where nobody hears of a camera, there is none to name.
  const by = (scene: string | null | undefined, text: string) =>
    quietCamera(outline, scene) ? "" : ` · ${text}`;
  const line = () => {
    if (film && shot && preview) {
      return (
        <>
          {/* First, because the small picture can lie over the end of this line. */}
          <Do name="shot.setCamera" given={{ shot: shot.id, camera: preview }}>
            Use it in this shot
          </Do>{" "}
          <Do name="view.camera" given={{ id: "" }}>
            Back to the film
          </Do>{" "}
          <strong>Preview of {name(preview)}</strong>
          {` · shot ${number} is taken with ${name(shot.camera)}`}
        </>
      );
    }
    if (film) {
      const what = shot?.scene ? name(shot.camera) : "a color";
      return shot && `Film · shot ${number}${by(shot.scene, what)}`;
    }
    if (!scene) return undefined;
    const from = free ? "looking around" : name(camera?.id);
    return `${scene.name} alone, not the film${by(scene.id, from)}`;
  };
  return (
    <p className="seeing" data-seeing={preview ? "preview" : film ? "film" : "scene"}>
      {line()}
    </p>
  );
}
