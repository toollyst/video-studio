import { useHand, useSteady } from "@kopfkino/ui";
import { memo, use, useEffect, useRef, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Answers, Command, Outline, Refused } from "../bridge/messages.ts";
import { countOf, FLICKS_PER_SECOND, nearestFrame, startOf, timeText } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import type { chosenOn } from "../move/path.ts";
import { placementName } from "../names.ts";
import { useWatch } from "../use.ts";
import { CellsContext } from "../values/cells.ts";
import { Ruler, Widths } from "./Ruler.tsx";
import { type Shown, Stretching, useStretch, Wide } from "./Stretching.tsx";

type Said = Exclude<Answers["timeline.rows"], Refused>;
type Row = Said["rows"][number];
type Mark = Row["marks"][number];

/** How high a row is, in CSS pixels, and how many of them there is room for. */
const HIGH = 18;
const SEEN = 11;
/** So far a hand may tremble before a press takes a row along, in CSS pixels. */
const TREMBLE = 4;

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
  /** Which part of a scene alone somebody asked to see. */
  shown: Shown | undefined;
  choose: (placement: string, point: string | null) => void;
  go: (t: number) => void;
  run: (command: Command) => Promise<boolean>;
};

/**
 * When what moves, right below the shots. In a film every shot shows its part of the scene, so
 * that all of it goes along when the shots change places.
 */
export function Rows(props: Props) {
  const { engine, film, scene } = props;
  // A scene alone has its own time, and it ends when all has happened.
  const [end, setEnd] = useState(0);
  if (!scene) return <Inside {...props} />;
  const whole = Math.max(FLICKS_PER_SECOND, end);
  return (
    <Stretching of={scene} whole={whole} rate={film.fps} at={props.at} shown={props.shown}>
      <Ends key={scene} {...{ engine, film: film.id, scene, setEnd }} />
      <Widths />
      <Wide>
        <Ruler
          film={film}
          whole={whole}
          count={countOf(film)}
          does="view.time"
          go={(n) => props.go(startOf(n, film.fps))}
        />
      </Wide>
      <Inside {...props} whole={whole} />
    </Stretching>
  );
}

type EndsProps = Pick<Props, "engine"> & {
  film: string;
  scene: string;
  setEnd: (end: number) => void;
};

/** Says when the last thing of a scene is over, whichever of its rows are seen. */
function Ends({ engine, film, scene, setEnd }: EndsProps) {
  const last = useWatch(engine, "scene.end", { scene });
  const said = useWatch(engine, "timeline.rows", { film, scene, rows: 0 });
  const ends = last && "t" in last ? last.t : 0;
  const used = said && "used" in said ? said.used.map(({ to }) => to) : [];
  const end = Math.max(ends, ...used);
  useEffect(() => setEnd(end), [end, setEnd]);
  return null;
}

/** What is seen of the rows, in a time that is as wide as everything beside it. */
function Inside({ at, choose, go, run, shown: _, ...more }: Props) {
  const { engine, film, scene, chosen } = more;
  const near = useStretch()?.near;
  /** The first row that is seen, and only every other one, so that less is asked for. */
  const [top, setTop] = useState(0);
  const args = {
    film: film.id,
    ...(scene && { scene }),
    ...(chosen.length > 0 && { chosen: chosen.map(({ id }) => id) }),
    ...(near && { from: near[0], to: near[1] }),
    first: Math.max(top - 1, 0),
    rows: SEEN + 4,
  };
  const said = useWatch(engine, "timeline.rows", args);
  // What a hand holds stays there while the next answer is on its way.
  const [last, setLast] = useState<Said>();
  if (said && "rows" in said && said !== last) setLast(said);
  const [held, hold] = useState<number>();
  const whole = held ?? more.whole;
  const steady = {
    choose: useSteady(choose),
    go: useSteady(go),
    run: useSteady(run),
    hold: useSteady((is: boolean) => hold(is ? whole : undefined)),
  };
  if (!last || whole <= 0) return null;
  const now = <i data-moment-now style={{ left: `${Math.min(at / whole, 1) * 100}%` }} />;
  return (
    <div className="rows" data-moving={last.all}>
      {(scene || last.cameras) && (
        <Wide>
          {scene && <Used used={last.used} whole={whole} />}
          {last.cameras && <Cameras {...more} {...{ whole }} is={last.cameras} {...steady} />}
          {now}
        </Wide>
      )}
      <Wide
        className="list"
        onScroll={({ currentTarget: { scrollTop } }) =>
          setTop(Math.floor(scrollTop / HIGH / 2) * 2)
        }
      >
        <All
          {...more}
          {...{ whole }}
          rows={last.rows}
          first={last.first}
          all={last.all}
          used={last.used}
          {...steady}
        />
        {now}
      </Wide>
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

type AllProps = Omit<Props, "at" | "engine" | "shown"> & {
  rows: Row[];
  /** The how manieth of all the first one is, and how many there are. */
  first: number;
  all: number;
  hold: (is: boolean) => void;
  /** What the film shows of a scene that is seen alone. */
  used: Said["used"];
};

/** Not drawn again only because a film plays. */
const All = memo(function All(props: AllProps) {
  const { rows, first, all, outline, chosen, on, run, used, ...more } = props;
  const isOn = new Set(chosen.map(({ id }) => id));
  const box = useRef<HTMLUListElement>(null);
  /** Which row a hand holds, and how many stand before the place where it would go. */
  const [put, setPut] = useState<{ placement: string; to: number }>();
  const carry = (row: Row) => ({
    move: (y: number) => {
      const above = box.current?.getBoundingClientRect().top ?? 0;
      const to = Math.min(Math.max(Math.round((y - above) / HIGH), 0), all);
      setPut({ placement: row.placement, to });
    },
    end: (is: boolean) => {
      setPut(undefined);
      if (!is || !put) return;
      const others = rows.filter(({ scene }) => scene === row.scene);
      const at = (one: Row) => first + rows.indexOf(one);
      const before = others.filter((one) => one !== row && at(one) < put.to);
      const from = at(row);
      if (put.to === from || put.to === from + 1) return;
      const after = before.at(-1)?.placement ?? null;
      run({ name: "placement.reorder", args: { placement: row.placement, after } });
    },
  });
  return (
    <ul ref={box} aria-label="What moves" style={{ height: all * HIGH }}>
      {rows.map((row, at) => (
        <Line
          key={row.placement}
          {...more}
          row={row}
          top={(first + at) * HIGH}
          name={placementName(outline, row.placement)}
          isChosen={isOn.has(row.placement)}
          points={on?.points ?? NONE}
          used={used}
          carry={carry(row)}
        />
      ))}
      {put && <i data-drop={put.to} style={{ top: put.to * HIGH }} />}
    </ul>
  );
});
const NONE: string[] = [];

type CamerasProps = Omit<AllProps, "rows" | "first" | "all" | "used"> & {
  is: NonNullable<Said["cameras"]>;
};

/** What the camera of each shot does, in one row, whichever of them it is. */
const Cameras = memo(function Cameras({ is, on, outline, chosen, run, ...more }: CamerasProps) {
  return (
    <ul aria-label="Cameras" style={{ height: HIGH }}>
      <Line
        {...more}
        row={is}
        top={0}
        name="Cameras"
        isChosen={false}
        points={on?.points ?? NONE}
      />
    </ul>
  );
});

type LineProps = Pick<AllProps, "film" | "scene" | "whole" | "choose" | "go" | "hold"> & {
  /** `placement` is missing where it is about several. */
  row: Pick<Row, "bars" | "marks" | "of"> & { placement?: string };
  /** How far down it is. */
  top: number;
  name: string;
  isChosen: boolean;
  /** Which points of a path are chosen. */
  points: string[];
  used?: Said["used"];
  /** What a hand does that takes it up or down by its name. */
  carry?: { move: (y: number) => void; end: (is: boolean) => void };
};

/** One that moves: from when to when, and where somebody said something about it. */
function Line({ row, top, name, isChosen, points, used = [], carry, ...more }: LineProps) {
  const { film, whole, choose } = more;
  const { placement } = row;
  /** The mark that a hand holds, and where it is then: what the shots show there does not count. */
  const [held, setHeld] = useState<{ key: string; is: Mark; at: number }>();
  const times = new Map<string, number>();
  const marks = row.marks.map((is): [string, Mark] => {
    const what = `${is.placement} ${is.shot ?? ""} ${is.point ?? is.t}`;
    const n = (times.get(what) ?? 0) + 1;
    times.set(what, n);
    return [`${what} ${n}`, is];
  });
  if (held && !marks.some(([key]) => key === held.key)) marks.push([held.key, held.is]);
  // Always in the same order: one that is moved in the page would slip out of the hand.
  marks.sort(([a], [b]) => (a < b ? -1 : 1));
  return (
    <li data-moves={placement} data-chosen={isChosen || undefined} style={{ top }}>
      {placement && carry ? (
        <Name {...{ name, carry }} choose={() => choose(placement, null)} />
      ) : (
        <b>{name}</b>
      )}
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
          is={is}
          // As long as the film shows something of the scene, the rest of that is pale.
          isOut={used.length > 0 && !used.some(({ from, to }) => from <= is.t && is.t <= to)}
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

type NameProps = { name: string; choose: () => void; carry: NonNullable<LineProps["carry"]> };

/** Chooses what moves in a row, and takes the row to another place. */
function Name({ name, choose, carry }: NameProps) {
  const from = useRef<{ y: number; moves: boolean }>(undefined);
  /** Whether the last press took it somewhere. Then the click at its end is none. */
  const moved = useRef(false);
  const end = (is: boolean) => {
    if (from.current?.moves) carry.end(is);
    from.current = undefined;
  };
  return (
    <Do
      name="view.choose"
      aria-label={`Choose what moves in this row, ${name}`}
      onClick={() => {
        if (!moved.current) choose();
        moved.current = false;
      }}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        moved.current = false;
        from.current = { y: event.clientY, moves: false };
      }}
      onPointerMove={({ clientY }) => {
        const is = from.current;
        if (!is || (!is.moves && Math.abs(clientY - is.y) <= TREMBLE)) return;
        is.moves = true;
        moved.current = true;
        carry.move(clientY);
      }}
      onPointerUp={() => end(true)}
      onPointerCancel={() => end(false)}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || !from.current) return;
        event.stopPropagation();
        end(false);
      }}
    >
      {name}
    </Do>
  );
}

type OneProps = Omit<LineProps, "row" | "name" | "points" | "top" | "carry" | "used"> & {
  is: Mark;
  at: number;
  isOut: boolean;
  says: string;
  held: (at: number | undefined) => void;
};

/** A moment that somebody set. One at which it comes to a point can be dragged. */
function One({ film, whole, is, at, isChosen, isOut, says, ...more }: OneProps) {
  const { choose, go, hold, held } = more;
  const { placement } = is;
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
      data-passes={is.passes || undefined}
      data-out={isOut || undefined}
      aria-label={`${is.point ? (is.passes ? "Passes" : "Is there") : "Key"} at ${says}`}
      aria-pressed={isChosen}
      style={{ left: `${(at / whole) * 100}%` }}
      {...hand}
      // A press comes by way of the hand, and only a key of the keyboard is left for this.
      onClick={({ detail }) => detail === 0 && press()}
    >
      {!is.passes && is.n}
    </Do>
  );
}
