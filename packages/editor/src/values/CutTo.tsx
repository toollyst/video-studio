import { memo } from "react";
import type { Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { keyOf } from "../keys.ts";
import { camerasIn, numbered, quietCamera } from "../names.ts";

type Props = {
  outline: Outline;
  /** The one on screen. */
  shot: Outline["shots"][number];
};

/** With thousands of buttons all of the page would be slow, also when nobody looks at them. */
const MOST = 40;

/** The cameras that the film can go on with. The number of each is also its key. */
export const CutTo = memo(function CutTo({ outline, shot }: Props) {
  const { scene, camera } = shot;
  if (quietCamera(outline, scene)) return null;
  const cameras = numbered(outline, camerasIn(outline, scene));
  if (cameras.length === 0) return null;
  const shown = cameras.filter(([id], at) => at < MOST || id === camera);
  const more = cameras.length - shown.length;
  return (
    <section className="cameras" aria-label="Cut to">
      Cut to
      {shown.map(([id, name]) => (
        <Do key={id} name="shot.cutTo" given={{ camera: id }} aria-current={id === camera}>
          {name}
        </Do>
      ))}
      {more > 0 &&
        ` and ${more.toLocaleString("en")} more: ${keyOf("find.open")} finds them by their names`}
    </section>
  );
});
