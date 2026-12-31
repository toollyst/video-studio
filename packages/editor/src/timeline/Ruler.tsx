import { useRef } from "react";
import type { Name, Outline } from "../bridge/messages.ts";
import { type Count, nearestFrame, startOf, timeText } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { useStretch } from "./Stretching.tsx";
import { frameAt, stepOf } from "./stretch.ts";

/** So much room a name needs, in CSS pixels. */
const ROOM = 84;

type Props = {
  film: Outline["films"][number];
  /** How long all of it is, in flicks. */
  whole: number;
  count: Omit<Count, "start">;
  does: Name;
  /** Shows this frame, counted from the beginning. */
  go: (n: number) => void;
};

/** What the frames are called, as many as there is room for. A hand goes through the time there. */
export function Ruler({ film, whole, count, does, go }: Props) {
  const { times = 1, width = 0, near = [0, whole] } = useStretch() ?? {};
  const isHeld = useRef(false);
  if (whole <= 0 || width <= 0) return <div className="ruler" />;
  const step = stepOf(ROOM / (width * times), whole, film.fps);
  const first = Math.ceil(nearestFrame(near[0], film.fps) / step);
  const last = Math.floor(nearestFrame(Math.min(near[1], whole), film.fps) / step);
  const all = Array.from({ length: Math.max(last - first + 1, 0) }, (_, n) => (first + n) * step);
  const to = (box: Element, clientX: number) => {
    const all = box.getBoundingClientRect();
    // What is seen of it. Behind its ends a hand means these.
    const seen = box.parentElement?.parentElement?.getBoundingClientRect() ?? all;
    const x = Math.min(Math.max(clientX, seen.left), seen.right);
    go(frameAt((x - all.left) / all.width, whole, film.fps, 1 / all.width));
  };
  return (
    <div
      className="ruler"
      data-do={does}
      data-step={step}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        isHeld.current = true;
        to(event.currentTarget, event.clientX);
      }}
      onPointerMove={(event) => isHeld.current && to(event.currentTarget, event.clientX)}
      onPointerUp={() => {
        isHeld.current = false;
      }}
      onPointerCancel={() => {
        isHeld.current = false;
      }}
    >
      {all.map((n) => {
        const at = startOf(n, film.fps);
        return (
          <span key={n} style={{ left: `${(at / whole) * 100}%` }}>
            {timeText(at, count)}
          </span>
        );
      })}
    </div>
  );
}

/** Makes everything in the timeline wider and narrower. */
export function Widths() {
  const isWide = (useStretch()?.times ?? 1) > 1;
  const off = isWide ? undefined : "All of it is seen already";
  return (
    <span className="widths">
      <Do name="view.setTimeline" given={{ times: 2 }}>
        Wider
      </Do>{" "}
      <Do name="view.setTimeline" given={{ times: 0.5 }} off={off}>
        Narrower
      </Do>{" "}
      <Do name="view.setTimeline" off={off}>
        Full length
      </Do>
    </span>
  );
}
