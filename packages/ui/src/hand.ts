import { type PointerEvent, useEffect, useRef } from "react";

/**
 * What a hand changes while it moves. `by` is how many pixels to the right it is, and then come
 * the keys that are down.
 */
export type Slide = {
  update: (by: number, keys?: Keys) => void;
  commit: () => unknown;
  cancel: () => unknown;
};
type Keys = Pick<PointerEvent, "altKey" | "shiftKey">;
type Held = { from: number; slide?: Promise<Slide | undefined>; stop?: () => void };

/** A press that goes no further than this is a click. */
const NEAR = 4;

/** Drags to the side. It begins when that is clear, and counts from there. */
export function useHand(begin: () => Promise<Slide | undefined> | undefined, click: () => void) {
  const held = useRef<Held>(undefined);
  const end = (how: "commit" | "cancel") => {
    const mine = held.current;
    held.current = undefined;
    mine?.stop?.();
    mine?.slide?.then((slide) => slide?.[how]());
    return mine;
  };
  // When it goes away, nobody can let go of it any more.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only then
  useEffect(() => () => void end("cancel"), []);
  return {
    onPointerDown: (event: PointerEvent) => {
      if (event.button !== 0 || held.current) return;
      // Then the hand may leave it, and the page.
      event.currentTarget.setPointerCapture(event.pointerId);
      held.current = { from: event.clientX };
    },
    onPointerMove: ({ clientX, currentTarget, altKey, shiftKey }: PointerEvent) => {
      const mine = held.current;
      if (!mine) return;
      const far = clientX - mine.from;
      if (!mine.slide) {
        if (Math.abs(far) <= NEAR) return;
        mine.from += Math.sign(far) * NEAR;
        mine.slide = Promise.resolve(begin());
        const page = currentTarget.ownerDocument;
        const press = (event: KeyboardEvent) => {
          if (event.key !== "Escape") return;
          // It is about nothing else then.
          event.stopPropagation();
          end("cancel");
        };
        page.addEventListener("keydown", press, true);
        mine.stop = () => page.removeEventListener("keydown", press, true);
      }
      const by = clientX - mine.from;
      mine.slide.then((slide) => slide?.update(by, { altKey, shiftKey }));
    },
    onPointerUp: () => {
      const mine = end("commit");
      if (mine && !mine.slide) click();
    },
    onPointerCancel: () => void end("cancel"),
  };
}
