import { useEffect, useRef } from "react";
import { turnOf } from "../angles.ts";
import type { Engine } from "../bridge/engine.ts";
import type { Eye, Sight } from "../bridge/messages.ts";
import { defaults } from "../defaults/defaults.ts";
import type { Moment } from "../move/hand.ts";
import { useLastly } from "../use.ts";
import { farFrom, type Limits } from "./around.ts";

/**
 * Where somebody comes to an end who looks around in a scene, as the engine knows it now: the
 * ground that is below, and so far away that hardly anything is seen of it all. `eye` is only
 * there when somebody looks around or can begin with that at once: a quick hand is through the
 * ground before anybody knows where that is. `now` says what is seen from anywhere.
 */
export function useLimits(
  engine: Engine | undefined,
  scene: string | undefined,
  eye: Eye | undefined,
  now: (from: Eye) => Moment | undefined,
  { sight, aspect }: { sight: Sight | null; aspect: number },
) {
  const down = eye && now({ ...eye, q: turnOf([-90, 0, 0]) });
  const point = [0.5, 0.5];
  const ask = { ...down?.ask, point, aspect: 1, pinned: true };
  const below = useLastly(down ? engine : undefined, "view.pick", ask);
  const all = useLastly(eye ? engine : undefined, "view.plan", { scene, aspect });
  const limits = useRef<Limits>({});
  useEffect(() => {
    if (!eye) limits.current = {};
    else {
      const ground = below && "hits" in below && below.hits.find(({ face }) => face !== null);
      const wide = all && "p" in all && sight && all.across !== null ? all.across : undefined;
      const { away } = defaults.value.editor.hand;
      limits.current = {
        ...(ground && { ground: ground.at[1] }),
        ...(wide && sight && all && "p" in all
          ? { all: { middle: all.p, near: farFrom(wide, sight), far: away * farFrom(wide, sight) } }
          : {}),
      };
    }
  }, [eye, below, all, sight]);
  return limits;
}
