import { useSteady } from "@kopfkino/ui";
import { useState } from "react";
import type { Answers, Refused } from "../bridge/messages.ts";
import { Value } from "../bridge/watch.ts";
import type { Spot } from "../move/plane.ts";

/**
 * Where the mouse is over a picture, and how wide that is for its height. A plan can be seen from
 * somewhere else by the time it is asked.
 */
export type Place = { spot: Spot; aspect: number; isPlan: boolean };
type Picked = Exclude<Answers["view.pick"], Refused>;
/** `far` is how many meters. In a plan everything is as far away. */
type Below = Omit<Picked["hits"][number], "distance"> & { far: number | undefined };

/**
 * What is seen below the mouse. Only one question is on its way, and after it only the last place
 * counts, however fast somebody moves. `ask` gives nothing when this is no time to ask.
 */
export function useBelow(ask: (at: Place) => Promise<Answers["view.pick"]> | undefined) {
  const asks = useSteady(ask);
  const [below] = useState(() => {
    const hit = new Value<Below | undefined>(undefined);
    let at: Place | undefined;
    let isAsking = false;
    let isHeld = false;
    const over = async (to: Place | undefined) => {
      at = to;
      if (isAsking) return;
      isAsking = true;
      let last: Place | undefined;
      do {
        last = at;
        const said = last && !isHeld ? await asks(last)?.catch(() => undefined) : undefined;
        const now = said && "hits" in said ? said.hits[0] : undefined;
        const far = last?.isPlan ? undefined : now?.distance;
        if (now || hit.value) hit.value = now && { ...now, far };
      } while (last !== at);
      isAsking = false;
    };
    /** Something else can be there by now. */
    const again = () => over(at && { ...at });
    /** Nobody wants to know it as long as a hand is there. */
    const hold = (is: boolean) => {
      isHeld = is;
      if (!is) again();
    };
    return { hit, over, again, hold };
  });
  return below;
}
