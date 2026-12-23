import { memo } from "react";
import type { Outline } from "../bridge/messages.ts";
import { camerasIn, numbered, quietCamera } from "../names.ts";

type Props = {
  outline: Outline;
  /** The one on screen. */
  shot: Outline["shots"][number];
  /** Goes on with another camera from the frame on screen. */
  cutTo: (camera: string) => void;
};

/** The cameras that the film can go on with. The number of each is also its key. */
export const CutTo = memo(function CutTo({ outline, shot, cutTo }: Props) {
  const { scene, camera } = shot;
  if (quietCamera(outline, scene)) return null;
  const cameras = numbered(outline, camerasIn(outline, scene));
  if (cameras.length === 0) return null;
  return (
    <section className="cameras" aria-label="Cut to">
      Cut to
      {cameras.map(([id, name]) => (
        <button
          key={id}
          type="button"
          data-do="shot.cutTo"
          aria-current={id === camera}
          onClick={() => cutTo(id)}
        >
          {name}
        </button>
      ))}
    </section>
  );
});
