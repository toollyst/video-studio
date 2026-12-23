import { type CSSProperties, useEffect, useEffectEvent, useRef } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Look, Outline, Size } from "../bridge/messages.ts";
import { Choice } from "../Choice.tsx";
import { placementName, quietCamera } from "../names.ts";
import { Panel } from "../Panel.tsx";
import type { Seen, Show } from "../seen.ts";
import { useValue } from "../use.ts";
import { measure, points } from "./measure.ts";

type Props = {
  /** Starts an engine that draws on this canvas. Gives back how to stop that. */
  start: (canvas: HTMLCanvasElement) => () => void;
  /** Another number whenever it has to be started again. */
  turn: number;
  engine: Engine | undefined;
  outline: Outline | undefined;
  seen: Seen;
  look: Look;
  show: (show: Show) => void;
};

/** What is filmed, as big as it fits, and what to look at. It is there in every room. */
export function View({ start, turn, engine, outline, seen, look, show }: Props) {
  const place = useRef<HTMLDivElement>(null);
  const { film, films, scene, cameras, camera } = seen;
  const size = useValue(engine?.size);
  const begin = useEffectEvent(start);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a turn is when to start again
  useEffect(() => {
    // A canvas can be handed to the engine only once, so every start gets a new one.
    const canvas = document.createElement("canvas");
    place.current?.append(canvas);
    // The right size from the start. Now and then Chrome loses the graphics card over another one.
    [canvas.width, canvas.height] = points(canvas);
    const stop = begin(canvas);
    return () => {
      stop();
      canvas.remove();
    };
  }, [turn]);

  useEffect(() => {
    const canvas = place.current?.querySelector("canvas");
    if (!engine || !canvas) return;
    return measure(canvas, (width, height) => engine.resize(width, height));
  }, [engine]);

  useEffect(() => {
    const canvas = place.current?.querySelector("canvas");
    if (canvas && size) canvas.dataset.size = size.join("x");
  }, [size]);

  const [width, height] = shape((film ?? outline?.films[0])?.size);
  return (
    <Panel is="view" label="Picture">
      <div ref={place} style={{ "--width": width, "--height": height } as CSSProperties} />
      <footer>
        {outline && (film || scene) && (
          <Choice
            label="Show"
            does="view.scene"
            value={film?.id ?? scene?.id ?? ""}
            options={[
              ...films.map(({ id, name }): [string, string] => [id, name]),
              ...outline.scenes.map(({ id, number, name }): [string, string] => [
                id,
                `${number} ${name}`,
              ]),
            ]}
            choose={(id) => show({ show: id, camera: "" })}
          />
        )}{" "}
        {outline && scene && camera && !quietCamera(outline, scene.id) && (
          <Choice
            label="Camera"
            does="view.camera"
            value={camera.id}
            options={cameras.map(({ id }) => [id, placementName(outline, id)])}
            choose={(id) => show({ show: scene.id, camera: id })}
          />
        )}
        {scene && !camera && "This scene has no camera"}
        {outline &&
          (film || scene) &&
          look.leftOut.map(({ placement, say }) => (
            <p key={placement + say}>
              Not shown yet: {placementName(outline, placement)}: {say}
            </p>
          ))}
      </footer>
    </Panel>
  );
}

/** The shape of the picture. Most films are this wide, and one without a size could not be seen. */
function shape(size: Size | undefined): Size {
  return size && size[0] > 0 && size[1] > 0 ? size : [16, 9];
}
