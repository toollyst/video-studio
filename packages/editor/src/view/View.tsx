import { Choice } from "@kopfkino/ui";
import { type ReactNode, useEffect, useState, useSyncExternalStore } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Answers, Args, Look, Onion, Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import type { Snapping } from "../move/snap.ts";
import { numbered, placementName, quietCamera, titled } from "../names.ts";
import { Panel } from "../Panel.tsx";
import type { Seen, Show } from "../seen.ts";
import { useValue } from "../use.ts";
import { Amount } from "../values/Amount.tsx";
import type { useBelow } from "./below.ts";
import type { Guiding } from "./guiding.ts";
import { Levels } from "./Levels.tsx";
import { MY_OWN, OWN } from "./levels.ts";
import { namesOfSets, type Quality } from "./quality.ts";

type Props = {
  /** The picture itself. */
  children: ReactNode;
  /** What says what it shows. */
  seeing: ReactNode;
  quality: Quality;
  setQuality: (to: Args["view.quality"]) => void;
  /** Whether it is less than it could be, because there is no graphics card. */
  isLess: boolean;
  engine: Engine | undefined;
  outline: Outline | undefined;
  seen: Seen;
  /** Whether a hand on it moves the camera. */
  aims: boolean;
  /** Whether the paths of everything are seen in it, and not only of what is chosen. */
  allPaths: boolean;
  /** Whether what is before and after is seen in it, how often and how far apart. */
  onion: Onion & { on: boolean };
  setOnion: (to: Partial<Onion>) => void;
  /** Whether lines over it help to place things, and what chooses which. */
  guides: Guiding;
  guideChoices: ReactNode;
  /** Whether arrows along all three axes are at what is chosen. */
  precise: boolean;
  /** Whether several are turned around their middle, when there are several. */
  together: boolean | undefined;
  /** Asks whether something that looks somewhere is turned by hand from now on. */
  asks: ReactNode;
  snapping: Snapping;
  setSnapping: (to: Partial<Snapping>) => void;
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
      {props.seeing}
      {children}
      <footer>
        <Choice
          label="Quality"
          does="view.quality"
          value={quality.name}
          options={[
            ...namesOfSets().map((name): [string, string] => [name, titled(name)]),
            [OWN, MY_OWN],
          ]}
          choose={(quality) => setQuality({ quality })}
        />{" "}
        {quality.name === OWN && <Levels level={quality.level} change={setQuality} />}
        {props.isLess && `${titled(quality.name)}, because there is no graphics card. `}
        <Do name="view.aim" aria-pressed={props.aims}>
          Aim
        </Do>{" "}
        <Do name="view.paths" aria-pressed={props.allPaths}>
          All paths
        </Do>{" "}
        <Do name="view.setOnion" aria-pressed={props.onion.on}>
          Before and after
        </Do>{" "}
        {props.onion.on && <Onions {...props.onion} change={props.setOnion} />}
        <Do name="view.setGuides" aria-pressed={props.guides.on}>
          Guides
        </Do>{" "}
        {props.guides.on && props.guideChoices}
        <Do name="view.setArrows" aria-pressed={props.precise}>
          Arrows
        </Do>{" "}
        {props.together !== undefined && (
          <Do name="view.setTogether" aria-pressed={props.together}>
            Together
          </Do>
        )}{" "}
        <Do name="view.setSnap" aria-pressed={props.snapping.on}>
          Snap
        </Do>{" "}
        {props.snapping.on && <Snaps {...props.snapping} change={props.setSnapping} />}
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
            Free view <Do name="view.back">Back</Do>{" "}
            <Do name="view.fit" given={{ what: "all" }}>
              See all
            </Do>{" "}
            <Do name="view.fit" given={{ what: "chosen" }}>
              See the chosen
            </Do>
          </span>
        )}
        <Below hit={hit} outline={outline} />
        {props.carrying && (
          <p>Let go where it should be. Alt: in the air · Shift: one more · Esc: put it back</p>
        )}
        {props.drawing}
        {props.asks}
        <Surfaces engine={engine} />
        <Drawn engine={engine} />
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

type SnapsProps = Snapping & { change: (to: Partial<Snapping>) => void };
/** To what something snaps. */
function Snaps({ grid, things, onto, change }: SnapsProps) {
  const steps = [0, 0.1, 0.5, 1];
  const all = steps.includes(grid) ? steps : [...steps, grid];
  const box = (label: string, name: "things" | "onto", checked: boolean) => (
    <label>
      <input
        type="checkbox"
        data-do="view.setSnap"
        checked={checked}
        onChange={() => change({ [name]: !checked })}
      />
      {label}{" "}
    </label>
  );
  return (
    <>
      <Choice
        label="Steps"
        does="view.setSnap"
        value={String(grid)}
        options={all.map((step) => [String(step), step ? `${step} m` : "None"])}
        choose={(step) => change({ grid: Number(step) })}
      />{" "}
      {box("To others", "things", things)}
      {box("Onto what is there", "onto", onto)}
    </>
  );
}

type OnionsProps = Onion & { change: (to: Partial<Onion>) => void };
/** How many are seen before and after, and how many frames are from one to the next. */
function Onions({ count, every, change }: OnionsProps) {
  const field = (label: string, name: keyof Onion, value: number, max: number) => (
    <Amount
      {...{ label, min: 1, max, value }}
      does="view.setOnion"
      set={(is) => {
        if (!(Number.isInteger(is) && is >= 1 && is <= max))
          return `"${label}" is a whole number from 1 to ${max}`;
        change({ [name]: is });
      }}
    />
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

/** What it took to draw the last picture of each view. */
function Drawn({ engine }: { engine: Engine | undefined }) {
  const [open, setOpen] = useState(false);
  return (
    <details onToggle={({ currentTarget }) => setOpen(currentTarget.open)}>
      <summary data-do="engine.views">What is drawn</summary>
      {open && <Costs engine={engine} />}
    </details>
  );
}

function Costs({ engine }: { engine: Engine | undefined }) {
  const views = engine?.views;
  const said = useSyncExternalStore(views?.subscribe ?? never, () => {
    const all = (views?.value?.views ?? []).filter(({ stamp }) => stamp > 0);
    const lines = all.map(({ size, cost }) => {
      const { uploaded, draws, triangles, moving, still, unseen, hidden, shadows } = cost;
      const drawn = `${count(triangles)} triangles in ${count(draws)} draws`;
      const things = `${count(still)} standing still, ${count(moving)} that may move, ${count(unseen)} of them not in the picture, ${count(hidden)} hidden behind others`;
      return `${size.join(" × ")}: ${drawn} · ${things} · ${count(shadows)} shadow maps drawn anew · ${count(uploaded)} bytes sent`;
    });
    const card = views?.value?.card;
    if (card) {
      const { shapes, pictures, shadows, views, limit } = card;
      const parts = Object.entries({ pictures, shadows, shapes, views });
      const all = parts.map(([name, bytes]) => `${name} ${megabytes(bytes)}`).join(", ");
      const sum = shapes + pictures + shadows + views;
      lines.push(`On the card: ${megabytes(sum)} of ${megabytes(limit)} MB (${all})`);
    }
    return lines.join("\n");
  });
  const [passes, setPasses] = useState<Answers["engine.passes"]>();
  const stamp = useSyncExternalStore(views?.subscribe ?? never, () => views?.value?.stamp);
  // biome-ignore lint/correctness/useExhaustiveDependencies: there are others with every picture
  useEffect(() => {
    let isOld = false;
    // To ask for it is what makes the next picture measure it, and what the card took comes later.
    const ask = () =>
      engine?.ask("engine.passes").then(
        (all) => isOld || setPasses(all),
        // The engine is gone, and others say so.
        () => {},
      );
    ask();
    const timer = setInterval(ask, 500);
    return () => {
      isOld = true;
      clearInterval(timer);
    };
  }, [engine, stamp]);
  // So that there is a next one also where nothing happens.
  useEffect(() => engine?.setView("main", {}), [engine]);
  return (
    <>
      <p style={{ whiteSpace: "pre-line" }}>{said || "Nothing yet"}</p>
      {passes && passes.length > 0 && (
        <table>
          <tbody>
            {passes.map(({ name, draws, ms }) => (
              <tr key={name}>
                <th>{name}</th>
                <td>{count(draws)} draws</td>
                <td>{ms === null ? "" : `${ms.toFixed(2)} ms`}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </>
  );
}

const megabytes = (bytes: number) => (bytes / 1e6).toFixed(1);

const count = (of: number) => of.toLocaleString("en");

const never = () => () => {};
