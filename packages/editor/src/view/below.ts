import { useSteady } from "@kopfkino/ui";
import { useState } from "react";
import type { Answers, Refused } from "../bridge/messages.ts";
import { Value } from "../bridge/watch.ts";
import type { Spot } from "../move/plane.ts";

/** Where the mouse is over the picture, and how wide that is for its height. */
export type Place = { spot: Spot; aspect: number };
type Picked = Exclude<Answers["view.pick"], Refused>;

/**
 * What is seen below the mouse. Only one question is on its way, and after it only the last place
 * counts, however fast somebody moves. `ask` gives nothing when this is no time to ask.
 */
export function useBelow(ask: (at: Place) => Promise<Answers["view.pick"]> | undefined) {
  const asks = useSteady(ask);
  const [below] = useState(() => {
    const hit = new Value<Picked["hits"][number] | undefined>(undefined);
    let at: Place | undefined;
    let isAsking = false;
    const over = async (to: Place | undefined) => {
      at = to;
      if (isAsking) return;
      isAsking = true;
      let last: Place | undefined;
      do {
        last = at;
        const said = last && (await asks(last)?.catch(() => undefined));
        const now = said && "hits" in said ? said.hits[0] : undefined;
        if (now || hit.value) hit.value = now;
      } while (last !== at);
      isAsking = false;
    };
    /** Something else can be there by now. */
    const again = () => over(at && { ...at });
    return { hit, over, again };
  });
  return below;
}
