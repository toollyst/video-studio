import type { Path, Point } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { useTimeText } from "../values/Numbers.tsx";
import type { Drawn } from "./draw.ts";

/** How to draw a way, and what is said beside the mouse. */
export function Drawing({ beside }: { beside: Drawn["beside"] }) {
  return (
    <>
      <p>
        Press where it goes, one place after another, and drag there: up or down is higher or lower,
        to the side bends. The same place again: what is behind it. Enter: done · Ctrl+Z: one back ·
        Esc: never mind
      </p>
      {beside && (
        <output
          data-beside
          style={{
            ...{ position: "fixed", zIndex: 2, pointerEvents: "none" },
            ...{ left: beside.x + 14, top: beside.y + 14, background: "#1e1e1e" },
          }}
        >
          {beside.text}
        </output>
      )}
    </>
  );
}

const between = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

/** The places up to now, how far it is to each and when it is there, and how to end it. */
export function Places({ count, path }: { count: number; path: Path | undefined }) {
  const textOf = useTimeText();
  const { points = [], line = [] } = path ?? {};
  // The way has as many pieces from each point to the next.
  const pieces = (line.length - 1) / Math.max(1, points.length - 1);
  const rows = points.map(({ id, t }, at) => {
    const leg = line.slice((at - 1) * pieces, at * pieces + 1);
    return { id, t, far: leg.reduce((all, p, i) => all + between(leg[i - 1] ?? p, p), 0) };
  });
  return (
    <section aria-label="The way" data-places={count}>
      <ol>
        {count > 0 &&
          rows.slice(-count).map(({ id, t, far }) => (
            <li key={id}>
              {far.toFixed(1)} m · {t === null ? "" : textOf(t)}
            </li>
          ))}
      </ol>
      <Do name="path.finish">Finish</Do> <Do name="path.back">One back</Do>{" "}
      <Do name="path.cancel">Never mind</Do>
    </section>
  );
}
