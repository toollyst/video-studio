import { useHand, useSteady } from "@kopfkino/ui";
import { memo, use, useRef, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Answers, Outline, Refused } from "../bridge/messages.ts";
import { countOf, FLICKS_PER_SECOND, nearestFrame, startOf, timeText } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import type { chosenOn } from "../move/path.ts";
import { placementName } from "../names.ts";
import { useWatch } from "../use.ts";
import { CellsContext } from "../values/cells.ts";

type Said = Exclude<Answers["timeline.rows"], Refused>;
type Row = Said["rows"][number];
type Mark = Row["marks"][number];

type Props = {
  engine: Engine | undefined;
  outline: Outline;
  film: Outline["films"][number];
  /** The scene that is seen alone. Without one all is in the time of the film. */
  scene: string | undefined;
  /** How long the film is, in flicks: as wide as the strip of its shots. */
  whole: number;
  chosen: Outline["placements"];
  /** What is chosen of a path. */
  on: ReturnType<typeof chosenOn>;
  /** The moment on screen, of the film or of the scene. */
  at: number;
  choose: (placement: string, point: string | null) => void;
  go: (t: number) => void;
};

/**
 * When what moves, right below the shots. In a film every shot shows its part of the scene, so
 * that all of it goes along when the shots change places.
 */
export function Rows({ at, choose, go, ...more }: Props) {
  const { engine, film, scene, chosen } = more;
  const args = {
    film: film.id,
    ...(scene && { scene }),
    ...(chosen.length > 0 && { chosen: chosen.map(({ id }) => id) }),
  };
  const said = useWatch(engine, "timeline.rows", args);
  // What a hand holds stays there while the next answer is on its way.
  const [last, setLast] = useState<Said>();
  if (said && "rows" in said && said !== last) setLast(said);
  const ends = last?.rows.flatMap(({ bars }) => bars.map(([, to]) => to)) ?? [];
  const used = last?.used.map(({ to }) => to) ?? [];
  const long = scene ? Math.max(FLICKS_PER_SECOND, ...ends, ...used) : more.whole;
  const [held, hold] = useState<number>();
  const whole = held ?? long;
  const steady = {
    choose: useSteady(choose),
    go: useSteady(go),
    hold: useSteady((is: boolean) => hold(is ? whole : undefined)),
  };
  if (!last || whole <= 0) return null;
  return (
    <div className="rows" data-moving={last.rows.length}>
      {scene && <Used used={last.used} whole={whole} />}
      <All {...more} {...{ whole }} rows={last.rows} {...steady} />
      <i data-moment-now style={{ left: `${Math.min(at / whole, 1) * 100}%` }} />
      {last.more > 0 && <p>and {last.more.toLocaleString("en")} more that move</p>}
      <Whole {...{ scene, film }} first={last.rows[0]?.scene} />
    </div>
  );
}

/** Goes to all of a scene and back to the film. */
function Whole({
  scene,
  film,
  first,
}: Pick<Props, "scene" | "film"> & { first: string | undefined }) {
  if (scene) {
    return (
      <Do name="view.scene" given={{ id: film.id }} data-whole>
        Back to the film
      </Do>
    );
  }
  return (
    first && (
      <Do name="view.scene" given={{ id: first }} data-whole>
        All of the scene
      </Do>
    )
  );
}

/** Which parts of the scene the film shows, and in which shots. */
function Used({ used, whole }: { used: Said["used"]; whole: number }) {
  const { numberOf } = use(CellsContext) ?? {};
  return (
    <div data-used>
      {used.map(({ shot, from, to }) => (
        <span
          key={shot}
          style={{ left: `${(from / whole) * 100}%`, width: `${((to - from) / whole) * 100}%` }}
        >
          {numberOf?.(shot)}
        </span>
      ))}
    </div>
  );
}

type AllProps = Omit<Props, "at" | "engine"> & {
  rows: Row[];
  hold: (is: boolean) => void;
};

/** Not drawn again only because a film plays. */
const All = memo(function All({ rows, outline, chosen, on, ...more }: AllProps) {
  const isOn = new Set(chosen.map(({ id }) => id));
  return (
    <ul aria-label="What moves">
      {rows.map((row) => (
        <Line
          key={row.placement}
          {...more}
          row={row}
          name={placementName(outline, row.placement)}
          isChosen={isOn.has(row.placement)}
          points={on?.placement === row.placement ? on.points : NONE}
        />
      ))}
    </ul>
  );
});
const NONE: string[] = [];

type LineProps = Pick<AllProps, "film" | "scene" | "whole" | "choose" | "go" | "hold"> & {
  row: Row;
  name: string;
  isChosen: boolean;
  /** Which points of its path are chosen. */
  points: string[];
};

/** One that moves: from when to when, and where somebody said something about it. */
function Line({ row, name, isChosen, points, ...more }: LineProps) {
  const { film, whole, choose } = more;
  /** The mark that a hand holds, and where it is then: what the shots show there does not count. */
  const [held, setHeld] = useState<{ key: string; is: Mark; at: number }>();
  const times = new Map<string, number>();
  const marks = row.marks.map((is): [string, Mark] => {
    const what = `${is.shot ?? ""} ${is.point ?? is.t}`;
    const n = (times.get(what) ?? 0) + 1;
    times.set(what, n);
    return [`${what} ${n}`, is];
  });
  if (held && !marks.some(([key]) => key === held.key)) marks.push([held.key, held.is]);
  // Always in the same order: one that is moved in the page would slip out of the hand.
  marks.sort(([a], [b]) => (a < b ? -1 : 1));
  return (
    <li data-moves={row.placement} data-chosen={isChosen || undefined}>
      <Do
        name="view.choose"
        aria-label={`Choose what moves in this row, ${name}`}
        onClick={() => choose(row.placement, null)}
      >
        {name}
      </Do>
      {row.bars.map(([from, to]) => (
        <i
          key={from}
          style={{ left: `${(from / whole) * 100}%`, width: `${((to - from) / whole) * 100}%` }}
        />
      ))}
      {marks.map(([key, is]) => (
        <One
          key={key}
          {...more}
          placement={row.placement}
          is={is}
          at={held?.key === key ? held.at : is.at}
          isChosen={is.point !== null && points.includes(is.point)}
          held={(at) => setHeld(at === undefined ? undefined : { key, is, at })}
          says={timeText(is.at, {
            ...countOf(film),
            ...(is.shot && { zero: film.startTimecode }),
          })}
        />
      ))}
      {row.marks.length === 0 && row.of > 0 && row.bars.length > 0 && (
        <small data-count>{row.of} keys</small>
      )}
    </li>
  );
}

type OneProps = Omit<LineProps, "row" | "name" | "points"> & {
  placement: string;
  is: Mark;
  at: number;
  says: string;
  held: (at: number | undefined) => void;
};

/** A moment that somebody set. One at which it comes to a point can be dragged. */
function One({ film, whole, is, at, placement, isChosen, says, ...more }: OneProps) {
  const { choose, go, hold, held } = more;
  const box = useRef<HTMLButtonElement>(null);
  const drag = use(CellsContext)?.drag;
  const slide = useSteady(() => {
    const { point, shot } = is;
    const width = box.current?.parentElement?.getBoundingClientRect().width || 1;
    if (!point || !drag) return undefined;
    // Its shot counts until the end, whatever is shown where the hand comes to.
    const its = drag("motion.setPointTime", shot ?? undefined);
    hold(true);
    choose(placement, point);
    const end = (how: "commit" | "cancel") => () => {
      its[how]().finally(() => {
        held(undefined);
        hold(false);
      });
    };
    return Promise.resolve({
      update: (by: number) => {
        const n = nearestFrame(is.at + (by / width) * whole, film.fps);
        const to = startOf(Math.max(n, 0), film.fps);
        held(to);
        its.update({ placement, point, ...(shot ? { T: to } : { t: to }) });
      },
      commit: end("commit"),
      cancel: end("cancel"),
    });
  });
  const press = () => {
    choose(placement, is.point);
    go(is.at);
  };
  const hand = useHand(slide, press);
  return (
    <Do
      name="view.choose"
      ref={box}
      data-moment={is.point ?? ""}
      aria-label={`${is.point ? "Is there" : "Key"} at ${says}`}
      aria-pressed={isChosen}
      style={{ left: `${(at / whole) * 100}%` }}
      {...hand}
      // A press comes by way of the hand, and only a key of the keyboard is left for this.
      onClick={({ detail }) => detail === 0 && press()}
    />
  );
}
