import { type PointerEvent, useRef, useState } from "react";

/** From where to where a box is, in CSS pixels from the corner of its place. */
type Box = { left: number; top: number; right: number; bottom: number };

/** A press that goes no further than this draws no box. */
const NEAR = 4;

/**
 * Draws a box where there is nothing to take, and with Shift also over bars. `done` hears of it
 * when the hand lets go, with how wide its place is and whether what is in it comes to what is
 * chosen already. `empty` is what else in the place is nothing to take.
 */
export function useBox(
  done: (box: Box & { width: number }, more: boolean) => void,
  empty = ":not(*)",
) {
  const from = useRef<{ x: number; y: number }>(undefined);
  const [box, setBox] = useState<Box>();
  const end = () => {
    from.current = undefined;
    setBox(undefined);
  };
  return {
    box: box && {
      left: box.left,
      top: box.top,
      width: box.right - box.left,
      height: box.bottom - box.top,
    },
    onPointerDown: (event: PointerEvent<HTMLElement>) => {
      const is = event.target as Element;
      const isIn = [is, is.parentElement].includes(event.currentTarget);
      const isEmpty = isIn || is.matches(`${empty}, :is(${empty}) > :not([data-key])`);
      // With Alt too it is the bar that goes, and meets nothing.
      const isOver = event.shiftKey && !event.altKey && is.matches("[data-bar]");
      if (event.button !== 0 || !(isEmpty || isOver)) return;
      event.currentTarget.setPointerCapture(event.pointerId);
      from.current = { x: event.clientX, y: event.clientY };
    },
    onPointerMove: ({ clientX, clientY, currentTarget }: PointerEvent) => {
      const start = from.current;
      if (!start) return;
      if (!box && Math.hypot(clientX - start.x, clientY - start.y) <= NEAR) return;
      const { left, top, width, height } = currentTarget.getBoundingClientRect();
      const within = (x: number, most: number) => Math.min(Math.max(x, 0), most);
      const [x0, x1] = [start.x, clientX].map((x) => within(x - left, width)) as [number, number];
      const [y0, y1] = [start.y, clientY].map((y) => within(y - top, height)) as [number, number];
      setBox({
        ...{ left: Math.min(x0, x1), right: Math.max(x0, x1) },
        ...{ top: Math.min(y0, y1), bottom: Math.max(y0, y1) },
      });
    },
    onPointerUp: (event: PointerEvent) => {
      const { ctrlKey, metaKey, currentTarget } = event;
      const { width } = currentTarget.getBoundingClientRect();
      if (from.current && box) done({ ...box, width }, ctrlKey || metaKey);
      end();
    },
    onPointerCancel: end,
  };
}
