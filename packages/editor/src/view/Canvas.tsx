import { type CSSProperties, type ReactNode, useEffect, useEffectEvent, useRef } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Eye, Level, Size, What } from "../bridge/messages.ts";
import { useValue } from "../use.ts";
import { measure, points } from "./measure.ts";

type Props = {
  /** What the engine calls it. */
  id: string;
  engine: Engine | undefined;
  /** Without it there is only grey. */
  what: What | undefined;
  /** From where, when that is not what `what` says. */
  from?: Eye | undefined;
  /** How much is done for it. */
  quality: Level;
  /** How many points wide it is at most. */
  most?: number | undefined;
  /** Whether something lies over all of it, and nobody has to draw it. */
  covered?: boolean;
  /** Whether there are stripes where all is white. */
  stripes?: boolean;
  /** The shape of the film. */
  shape: Size | undefined;
  /** Hears why the engine cannot show anything here. */
  refuse: (why: unknown) => void;
  /** What lies over it. */
  children?: ReactNode;
};

/** Most films are this wide, and one without a size could not be seen. */
export const shapeOf = (size: Size | undefined): Size =>
  size && size[0] > 0 && size[1] > 0 ? size : [16, 9];

/** One picture of the moment that is on screen, in any window. */
export function Canvas(props: Props) {
  const { id, engine, what, from, stripes = false, shape, refuse, children, most } = props;
  const { quality, covered = false } = props;
  const place = useRef<HTMLDivElement>(null);
  const size = useRef<Size>([0, 0]);
  const name =
    typeof what === "object"
      ? "shot" in what
        ? `${what.shot} ${what.k}`
        : what.entity
      : (what ?? "");
  const failed = useEffectEvent(refuse);
  const card = useValue(engine?.cards);
  const wanted = useEffectEvent((page: Document) => {
    const hidden = !what || covered || page.hidden;
    const points = Math.min(quality.points, (most ?? Number.POSITIVE_INFINITY) / size.current[0]);
    const how = { ...quality, points };
    return { ...(what && { what }), from: from ?? null, quality: how, stripes, hidden };
  });
  const tell = useEffectEvent(() => {
    const canvas = place.current?.querySelector("canvas");
    if (!engine || !canvas) return;
    canvas.dataset.what = name;
    engine.setView(id, { ...wanted(canvas.ownerDocument), size: size.current });
  });

  useEffect(() => {
    const at = place.current;
    if (!engine || !at) return;
    const page = at.ownerDocument;
    // A canvas can be handed to the engine only once, so every engine gets a new one. What was
    // shown with a graphics card that is gone never shows anything again.
    const canvas = page.createElement("canvas");
    canvas.dataset.view = id;
    canvas.dataset.ofCard = `${card ?? 0}`;
    at.append(canvas);
    // The right size from the start, so that nothing is drawn twice.
    size.current = points(canvas);
    [canvas.width, canvas.height] = size.current;
    let gone = false;
    engine.addView(id, canvas, wanted(page)).catch((why) => gone || failed(why));
    const stop = measure(canvas, (width, height) => {
      size.current = [width, height];
      tell();
    });
    const seen = () => tell();
    page.addEventListener("visibilitychange", seen);
    const quiet = engine.views.subscribe(() => {
      const all = engine.views.value;
      const is = all?.views.find((view) => view.id === id);
      if (!all || !is) return;
      canvas.dataset.size = is.size.join("x");
      canvas.dataset.stamp = `${is.stamp}`;
      // How many times it is still drawn without anybody doing anything.
      canvas.dataset.coming = `${all.waiting + all.better}`;
    });
    return () => {
      gone = true;
      stop();
      quiet();
      page.removeEventListener("visibilitychange", seen);
      // A stopped engine has dropped it already.
      engine.dropView(id).catch(() => {});
      canvas.remove();
    };
  }, [engine, id, card]);

  // The same numbers are the same, whoever wrote them down anew.
  const how = JSON.stringify(quality);
  // biome-ignore lint/correctness/useExhaustiveDependencies: these are what is told
  useEffect(() => tell(), [engine, name, from, how, stripes, most, covered]);

  const [width, height] = shapeOf(shape);
  const style = { "--width": width, "--height": height } as CSSProperties;
  return (
    <div ref={place} className="canvas" style={style}>
      {!what && <p>Nothing is chosen</p>}
      {children}
    </div>
  );
}
