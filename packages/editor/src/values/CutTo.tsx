import { memo } from "react";
import type { Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { camerasIn, numbered, quietCamera } from "../names.ts";

type Props = {
  outline: Outline;
  /** The one on screen. */
  shot: Outline["shots"][number];
};

/** The cameras that the film can go on with. The number of each is also its key. */
export const CutTo = memo(function CutTo({ outline, shot }: Props) {
  const { scene, camera } = shot;
  if (quietCamera(outline, scene)) return null;
  const cameras = numbered(outline, camerasIn(outline, scene));
  if (cameras.length === 0) return null;
  return (
    <section className="cameras" aria-label="Cut to">
      Cut to
      {cameras.map(([id, name]) => (
        <Do key={id} name="shot.cutTo" given={{ camera: id }} aria-current={id === camera}>
          {name}
        </Do>
      ))}
    </section>
  );
});
