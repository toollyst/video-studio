import { Choice, Texts } from "@kopfkino/ui";
import type { Engine } from "../bridge/engine.ts";
import type { Command, Outline } from "../bridge/messages.ts";
import { countOf, nearestFrame, timeText } from "../bridge/time.ts";
import { ColorField } from "../ColorField.tsx";
import { Do } from "../Do.tsx";
import { Panel } from "../Panel.tsx";
import { Numbers } from "../values/Numbers.tsx";
import { colorOf, type Marker, nameOf, useMarkers } from "./markers.ts";

type Props = {
  engine: Engine | undefined;
  film: Outline["films"][number] | undefined;
  chosen: string;
  /** The moment of the film on screen, when a film is. */
  at: number | undefined;
  run: (command: Command) => Promise<boolean>;
};

/** Every marker of the film, also those that nobody sees, and everything about the chosen one. */
export function Markers({ film, ...more }: Props) {
  return (
    <Panel is="markers" label="Markers">
      <Do name="marker.add">Add a marker</Do>
      {film && <All {...more} film={film} />}
    </Panel>
  );
}

type AllProps = Props & { film: Outline["films"][number] };

function All({ engine, film, chosen, at, run }: AllProps) {
  const all = useMarkers(engine, film.id);
  if (!all?.length) return null;
  const one = all.find(({ marker }) => marker === chosen);
  const lost = all.filter((one) => one.lost);
  const row = (is: Marker) => <Row key={is.marker} {...{ film, is }} isChosen={is === one} />;
  return (
    <>
      <ul aria-label="All markers">{all.filter((one) => !one.lost).map(row)}</ul>
      {lost.length > 0 && (
        <>
          <p>Lost its place:</p>
          <ul aria-label="Lost markers">{lost.map(row)}</ul>
        </>
      )}
      {one && <One key={one.marker} {...{ engine, run, all, at }} film={film.id} is={one} />}
    </>
  );
}

/** What it is called, and when it is. */
function Row({ film, is, isChosen }: { film: AllProps["film"]; is: Marker; isChosen: boolean }) {
  const [first] = is.at;
  const says = (t: number) => timeText(t, { ...countOf(film), zero: film.startTimecode });
  return (
    <li>
      <Do name="view.choose" given={{ id: is.marker }} aria-pressed={isChosen}>
        {nameOf(is)}
      </Do>{" "}
      {first !== undefined && (
        <Do name="view.frame" given={{ n: nearestFrame(first, film.fps) }} data-when>
          {says(first)}
        </Do>
      )}
      {is.at.length > 1 && ` and ${is.at.length - 1} more times`}
      {is.say && <small> {is.say}</small>}
    </li>
  );
}

const GOES: [string, string][] = [
  ["film", "the film"],
  ["shot", "the shot there"],
  ["scene", "the scene there"],
];

function One({
  engine,
  run,
  is,
  all,
  at: now,
  film,
}: Omit<AllProps, "chosen" | "film"> & { film: string; is: Marker; all: Marker[] }) {
  const { marker, to, of, at, after, moves, lost } = is;
  const set = (args: object) => run({ name: "marker.set", args: { marker, ...args } });
  const goes: [string, string][] = [
    ...GOES,
    ...all
      .filter((one) => one.marker !== marker)
      .map((one): [string, string] => [one.marker, `the marker ${nameOf(one)}`]),
  ];
  // What is gone is none of them, so that each can be chosen once more.
  const goesWith = lost ? "gone" : to === "marker" ? (of ?? to) : to;
  const [first] = at;
  const isIn = first !== undefined;
  return (
    <fieldset>
      <legend>{nameOf(is)}</legend>
      <Texts
        labels={["Marker name"]}
        values={[is.name]}
        does="marker.set"
        enter={([name = ""]) => set({ name })}
      />{" "}
      <ColorField
        engine={engine}
        label="Marker color"
        does="marker.set"
        color={colorOf(is)}
        args={(color) => ({ marker, color })}
      />
      <p>
        <Choice
          label="Goes along with"
          does="marker.set"
          value={goesWith}
          options={
            goes.some(([id]) => id === goesWith) ? goes : [[goesWith, "what is gone"], ...goes]
          }
          choose={(id) => {
            const to = id.startsWith("mk_") ? { to: "marker", of: id } : { to: id };
            // One that is nowhere in the film comes to where somebody is.
            set(isIn || now === undefined ? to : { ...to, t: now, film });
          }}
        />{" "}
        {isIn ? (
          <Numbers
            as="film"
            labels={["Moment"]}
            values={[first]}
            does="marker.set"
            args={([t = 0]) => ({ marker, t, film })}
          />
        ) : (
          <Numbers
            as="shift"
            labels={["After it began"]}
            values={[after]}
            does="marker.set"
            args={([at = 0]) => ({ marker, at })}
          />
        )}
      </p>
      <Texts
        labels={["Marker note"]}
        values={[is.note]}
        does="marker.set"
        enter={([note = ""]) => set({ note })}
      />
      {lost && now !== undefined && (
        <p>Choose what it goes along with, and it comes to the moment on screen</p>
      )}
      {moves > 0 && (
        <p>
          {moves} {moves === 1 ? "point or key goes" : "points and keys go"} along with it
        </p>
      )}
      <Do name="marker.delete" given={{ marker }}>
        Delete the marker
      </Do>
    </fieldset>
  );
}
