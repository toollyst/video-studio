import { type PointerEvent, useRef } from "react";
import { remember, type Sizes, within } from "./sizes.ts";

type Props = { of: keyof Sizes; sizes: Sizes; change: (sizes: Sizes) => void };

/** The edge between a panel and the picture. Dragging it makes one bigger and the other smaller. */
export function Edge({ of, sizes, change }: Props) {
  const held = useRef<{ from: number; size: number }>(undefined);
  const at = (event: PointerEvent) => (of === "bottom" ? -event.clientY : event.clientX);
  const down = (event: PointerEvent) => {
    if (event.button !== 0) return;
    const edge = event.currentTarget;
    edge.setPointerCapture(event.pointerId);
    // In a small window the panel can be smaller than what is remembered.
    const panel = of === "left" ? edge.previousElementSibling : edge.nextElementSibling;
    const box = panel?.getBoundingClientRect();
    const size = (of === "bottom" ? box?.height : box?.width) ?? sizes[of];
    held.current = { from: at(event), size };
  };
  const move = (event: PointerEvent) => {
    if (!held.current) return;
    const by = (at(event) - held.current.from) * (of === "right" ? -1 : 1);
    const size = held.current.size + by;
    const most = of === "bottom" ? window.innerHeight / 2 : size;
    change(within({ ...sizes, [of]: Math.min(size, most) }));
  };
  const up = () => {
    if (held.current) remember(sizes);
    held.current = undefined;
  };
  return (
    <div
      className="edge"
      data-edge={of}
      data-do="layout.resize"
      onPointerDown={down}
      onPointerMove={move}
      onLostPointerCapture={up}
    />
  );
}
