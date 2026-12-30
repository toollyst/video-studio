import { useEffect, useRef } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { SmallOf } from "../bridge/messages.ts";
import { useValue } from "../use.ts";

/** The middle of a shot, or an entity alone. Empty until the engine had time for it. */
export function SmallPicture({ engine, of }: { engine: Engine | undefined; of: SmallOf }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const small = useValue(engine?.smallPicture(of));
  useEffect(() => {
    if (!small || !canvas.current) return;
    const { width, height, points } = small;
    // Also the same size again would make the browser lay out the page once more.
    const { width: wide, height: high } = canvas.current;
    if (wide !== width || high !== height) Object.assign(canvas.current, { width, height });
    const image = new ImageData(new Uint8ClampedArray(points.buffer), width, height);
    // This keeps it where it is not lost with the graphics card. Nobody would draw it again.
    const kept = { willReadFrequently: true };
    canvas.current.getContext("2d", kept)?.putImageData(image, 0, 0);
  }, [small]);
  return <canvas ref={canvas} data-drawn={small?.drawn ?? 0} />;
}
