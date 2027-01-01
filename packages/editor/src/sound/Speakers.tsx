import { useEffect, useRef, useState } from "react";
import { type Device, ears, MOST_LATE } from "../bridge/media/device.ts";
import { Do } from "../Do.tsx";
import { useValue } from "../use.ts";

/**
 * Lets somebody say how much later they hear something than their computer knows: a light and a
 * click come together, and who sees one before the other presses − or +.
 */
export function Speakers({ device }: { device: Device | undefined }) {
  const [open, setOpen] = useState(false);
  const light = useRef<HTMLSpanElement>(null);
  const late = useValue(ears)?.late ?? 0;
  useEffect(() => {
    if (!open) return;
    return device?.clicks(() => {
      light.current?.animate(
        [{ background: "#fff" }, { background: "#fff", offset: 0.8 }, {}],
        120,
      );
    });
  }, [open, device]);
  return (
    <details onToggle={({ currentTarget }) => setOpen(currentTarget.open)}>
      <summary data-do="play.setSound">Match my speakers</summary>
      <p>
        <span ref={light} className="light" /> Press + when the light comes before the click, and −
        when it comes after it. Speakers without a cable are often late.
      </p>
      {[-10, 10].map((by) => (
        <Do
          key={by}
          name="play.setSound"
          given={{ late: Math.min(MOST_LATE, Math.max(-MOST_LATE, late + by)) }}
        >
          {by < 0 ? "− 10" : "+ 10"}
        </Do>
      ))}{" "}
      <b>{late} ms later</b>{" "}
      <Do name="play.setSound" given={{ late: 0 }}>
        As it says
      </Do>
    </details>
  );
}
