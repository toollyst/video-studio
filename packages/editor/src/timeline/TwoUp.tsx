import type { CSSProperties } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Level, Size } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { Canvas } from "../view/Canvas.tsx";
import type { Two } from "./two.ts";

type Props = {
  engine: Engine | undefined;
  two: Two;
  /** Whether one lies on the other. */
  over: boolean;
  quality: Level;
  /** How many points wide each is at most while something changes. */
  most: number | undefined;
  shape: Size | undefined;
  refuse: (why: unknown) => void;
};

/**
 * Two frames of a film at once, as they are with what is only tried. They lie over the picture
 * of the moment, side by side or one on the other.
 */
export function TwoUp({ engine, two, over, quality, most, shape, refuse }: Props) {
  // A hand here means neither the picture below nor anything in it.
  const keeps = (event: { stopPropagation: () => void }) => event.stopPropagation();
  return (
    <div
      className="two"
      data-do="trim.two"
      data-over={over}
      onPointerDown={keeps}
      onPointerMove={keeps}
      onWheel={keeps}
    >
      {two.map(({ says, of }, at) => (
        <figure
          key={at === 0 ? "left" : "right"}
          style={
            {
              "--place": over ? "1 / 1 / 2 / 3" : `1 / ${at + 1}`,
              // Half of the one that is above is half of both.
              "--seen": over && at === 1 ? 0.5 : 1,
              textAlign: at === 1 ? "right" : undefined,
            } as CSSProperties
          }
        >
          <Canvas
            id={at === 0 ? "left" : "right"}
            {...{ engine, quality, most, shape, refuse }}
            what={of}
          />
          <figcaption>{says}</figcaption>
        </figure>
      ))}
      <p>
        <Do name="trim.two" given={{ over: !over }} aria-pressed={over}>
          One on the other
        </Do>{" "}
        <Do name="trim.two" given={{ on: false }}>
          One picture
        </Do>
      </p>
    </div>
  );
}
