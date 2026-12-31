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
    /** Whether the mouse is over a picture in which somebody can look around. */
    const near = new Value(false);
    let at: Place | undefined;
    let isAsking = false;
    let isHeld = false;
    /** The place that `hit` is about, as long as the picture is the same. */
    let known: Place | undefined;
    /** The same in a picture from somewhere else too: what was there stays where it is. */
    let about: Place | undefined;
    const isSame = (one: Place | undefined, { spot, isPlan }: Place) =>
      one !== undefined && one.isPlan === isPlan && one.spot.every((x, i) => x === spot[i]);
    const hitIn = (said: Answers["view.pick"] | undefined, isPlan?: boolean): Below | undefined => {
      const now = said && "hits" in said ? said.hits[0] : undefined;
      return now && { ...now, far: isPlan ? undefined : now.distance };
    };
    const over = async (to: Place | undefined) => {
      at = to;
      near.value = to !== undefined && !to.isPlan;
      if (isAsking) return;
      isAsking = true;
      let last: Place | undefined;
      do {
        last = at;
        const said = last && !isHeld ? await asks(last)?.catch(() => undefined) : undefined;
        const now = hitIn(said, last?.isPlan);
        if (now || hit.value) hit.value = now;
        known = last === at ? last : undefined;
        about = now && last;
      } while (last !== at);
      isAsking = false;
    };
    /** Something else can be there by now. */
    const again = () => {
      known = undefined;
      return over(at && { ...at });
    };
    /**
     * What is at this place. A hand can come there and take hold before anybody asked, and then
     * it is what it holds a little later.
     */
    const there = (place: Place): (Below | undefined) | Promise<Below | undefined> => {
      if (isSame(known, place)) return hit.value;
      return (asks(place) ?? Promise.resolve(undefined)).then(
        (said) => hitIn(said, place.isPlan),
        () => undefined,
      );
    };
    /**
     * What somebody goes to at this place. As long as they do it is the same one, and asked for
     * when nobody knows it: a thing can have come below a mouse that stays where it is.
     */
    const toward = (place: Place) => (isSame(about, place) ? hit.value : there(place));
    /** Nobody wants to know it as long as a hand is there. */
    const hold = (is: boolean) => {
      isHeld = is;
      if (!is) again();
    };
    return { hit, near, over, again, there, toward, hold };
  });
  return below;
}
