import { type PointerEvent, useEffect, useRef } from "react";

/**
 * What a hand changes while it moves. `by` is how many pixels to the right it is, and then come
 * the keys that are down, and how many pixels further down it is.
 */
export type Slide = {
  update: (by: number, keys?: Keys, down?: number) => void;
  commit: () => unknown;
  cancel: () => unknown;
};
export type Keys = Pick<PointerEvent, "altKey" | "shiftKey">;
type Held = {
  from: number;
  top: number;
  /** Which of the two ways it has clearly gone. */
  aside: boolean;
  upright: boolean;
  slide?: Promise<Slide | undefined>;
  stop?: () => void;
};

/** A press that goes no further than this is a click. */
const NEAR = 4;

/**
 * Drags to the side. It begins when that is clear, and what it has is below the hand then. With
 * `both` it can also go up and down. A number that is no place does not leap: `soft` counts from
 * where it was clear.
 */
export function useHand(
  begin: () => Promise<Slide | undefined> | undefined,
  click: () => void,
  { both = false, soft = false } = {},
) {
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
      held.current = { from: event.clientX, top: event.clientY, aside: false, upright: false };
    },
    onPointerMove: ({ clientX, clientY, currentTarget, altKey, shiftKey }: PointerEvent) => {
      const mine = held.current;
      if (!mine) return;
      const [far, deep] = [clientX - mine.from, clientY - mine.top];
      // What only trembles upwards does not go there, and what goes up stays at its moment.
      const aside = mine.aside || Math.abs(far) > NEAR;
      const upright = mine.upright || (both && Math.abs(deep) > NEAR);
      if (!mine.slide) {
        if (!aside && !upright) return;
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
      if (soft && aside && !mine.aside) mine.from += Math.sign(far) * NEAR;
      [mine.aside, mine.upright] = [aside, upright];
      const by = aside ? clientX - mine.from : 0;
      const down = upright ? clientY - mine.top : 0;
      mine.slide.then((slide) => slide?.update(by, { altKey, shiftKey }, down));
    },
    onPointerUp: () => {
      const mine = end("commit");
      if (mine && !mine.slide) click();
    },
    onPointerCancel: () => void end("cancel"),
  };
}
