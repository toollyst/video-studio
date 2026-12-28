import { Choice } from "@kopfkino/ui";
import { type ReactNode, useSyncExternalStore } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Args, Look, Onion, Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { numbered, placementName, quietCamera } from "../names.ts";
import { Panel } from "../Panel.tsx";
import type { Seen, Show } from "../seen.ts";
import { useValue } from "../use.ts";
import type { useBelow } from "./below.ts";

export type Quality = Args["view.quality"]["quality"];

type Props = {
  /** The picture itself. */
  children: ReactNode;
  quality: Quality;
  setQuality: (quality: Quality) => void;
  engine: Engine | undefined;
  outline: Outline | undefined;
  seen: Seen;
  /** Whether the paths of everything are seen in it, and not only of what is chosen. */
  allPaths: boolean;
  /** Whether what is before and after is seen in it, how often and how far apart. */
  onion: Onion & { on: boolean };
  setOnion: (to: Partial<Onion>) => void;
  look: Look;
  show: (show: Show) => void;
  /** Whether somebody looks from anywhere right now. */
  free: boolean;
  /** Whether a hand carries something that it can put there. */
  carrying: boolean;
  /** The way that is being drawn. */
  drawing: ReactNode;
  /** What the mouse is over. */
  hit: ReturnType<typeof useBelow>["hit"];
};

/** What is filmed, as big as it fits, and what to look at. It is there in every room. */
export function View(props: Props) {
  const { children, quality, setQuality, outline, seen, look, show, free, engine, hit } = props;
  const { film, films, scene, cameras, camera } = seen;
  return (
    <Panel is="view" label="Picture">
      {children}
      <footer>
        <Choice
          label="Quality"
          does="view.quality"
          value={quality}
          options={[
            ["full", "Full"],
            ["half", "Half"],
            ["quarter", "Quarter"],
          ]}
          choose={(quality) => setQuality(quality as Quality)}
        />{" "}
        <Do name="view.paths" aria-pressed={props.allPaths}>
          All paths
        </Do>{" "}
        <Do name="view.setOnion" aria-pressed={props.onion.on}>
          Before and after
        </Do>{" "}
        {props.onion.on && <Onions {...props.onion} change={props.setOnion} />}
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
            value={free ? "" : camera.id}
            options={[
              ...(free ? [["", "None"] as [string, string]] : []),
              ...numbered(outline, cameras),
            ]}
            choose={(id) => show({ show: scene.id, camera: id })}
          />
        )}
        {scene && !camera && "This scene has no camera"}
        {free && (
          <span>
            {" "}
            Free view <Do name="view.back">Back</Do>
          </span>
        )}
        <Below hit={hit} outline={outline} />
        {props.carrying && (
          <p>Let go where it should be. Alt: in the air · Shift: one more · Esc: put it back</p>
        )}
        {props.drawing}
        <Surfaces engine={engine} />
        {outline &&
          (film || scene) &&
          look.leftOut.map(({ placement, say, box }) => (
            <p key={placement + say}>
              {!box && "Not as it should be yet: "}
              {placementName(outline, placement)}: {say}
            </p>
          ))}
      </footer>
    </Panel>
  );
}

type OnionsProps = Onion & { change: (to: Partial<Onion>) => void };
/** How many are seen before and after, and how many frames are from one to the next. */
function Onions({ count, every, change }: OnionsProps) {
  const field = (label: string, name: keyof Onion, value: number, max: number) => (
    <label>
      {label}{" "}
      <input
        type="number"
        data-do="view.setOnion"
        {...{ min: 1, max, value }}
        onChange={({ target }) => {
          const is = Math.round(target.valueAsNumber);
          if (is >= 1 && is <= max) change({ [name]: is });
        }}
      />{" "}
    </label>
  );
  return (
    <>
      {field("Times", "count", count, 10)}
      {field("Every so many frames", "every", every, 240)}
    </>
  );
}

/** What the mouse is over, which side of it, and how far that is. */
function Below({
  hit,
  outline,
}: { hit: ReturnType<typeof useBelow>["hit"] } & Pick<Props, "outline">) {
  const is = useValue(hit);
  if (!is || !outline) return null;
  const { placement, side, far } = is;
  const meters = (far: number) =>
    far < 100 ? far.toFixed(1) : Math.round(far).toLocaleString("en");
  return (
    <span data-below={placement}>
      {" "}
      {placementName(outline, placement)}
      {side && ` · ${side}`}
      {far !== undefined && ` · ${meters(far)} m`}
    </span>
  );
}

/** Which surfaces do not look as they should: those that are not ready, and those that are wrong. */
function Surfaces({ engine }: { engine: Engine | undefined }) {
  const views = engine?.views;
  // Of every picture, but it is only drawn when something else is said.
  const said = useSyncExternalStore(views?.subscribe ?? never, () => {
    const { waiting = 0, wrong = [], pictures = 0, badPictures = [] } = views?.value ?? {};
    const all = wrong.map(({ name, line, why }) => `"${name}", line ${line}: ${why}`);
    all.push(...badPictures.map(({ name, why }) => `${name}: ${why}`));
    if (pictures > 0) all.unshift(`Preparing ${pictures} pictures…`);
    if (waiting > 0) all.unshift(`Preparing ${waiting} surfaces…`);
    return all.join("\n");
  });
  return said && <p style={{ whiteSpace: "pre-line" }}>{said}</p>;
}

const never = () => () => {};
