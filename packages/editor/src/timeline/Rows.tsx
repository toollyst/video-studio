import { useSame, useSteady } from "@kopfkino/ui";
import { memo, use, useEffect, useRef, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Answers, Command, Outline, Refused } from "../bridge/messages.ts";
import { countOf, FLICKS_PER_SECOND, nearestFrame, startOf } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { defaults } from "../defaults/defaults.ts";
import { Flags } from "../markers/Flags.tsx";
import { seenAt, useMarkers } from "../markers/markers.ts";
import type { chosenOn } from "../move/path.ts";
import { placementName } from "../names.ts";
import { useWatch } from "../use.ts";
import { CellsContext } from "../values/cells.ts";
import { CAMERAS, type Fold, gapAt, HIGH, type Rooms, rowAt, topOf } from "./folds.ts";
import { type Hands, Line, type Row, type Taking } from "./Line.tsx";
import { meet, othersIn } from "./meet.ts";
import { Ruler, Widths } from "./Ruler.tsx";
import { type Shown, Stretching, useStretch, Wide } from "./Stretching.tsx";
import { type Copied, Unfolded } from "./Unfolded.tsx";
import { useBox } from "./useBox.ts";

type Said = Exclude<Answers["timeline.rows"], Refused>;

/** How many rows there is room for, and how many when some of them are unfolded. */
const SEEN = 11;
const SEEN_UNFOLDED = 23;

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
  /** With `more` it comes to what is chosen already, or is taken away from that. */
  choose: (placement: string, point: string | null, more?: boolean) => void;
  /** The same for several at once, which only come to it. */
  chooseAll: (placements: string[], more: boolean) => void;
  /** When the shots of the film begin. */
  cuts: number[];
  /** Whether what a hand moves meets other moments. */
  snaps: boolean;
  /** Which rows are unfolded, and from where to where their lines go. */
  unfolded: string[];
  rooms: Rooms;
  go: (t: number) => void;
  /** The marker that is chosen. */
  marker: string;
  chooseMarker: (marker: string) => void;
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
      <Flags
        {...{ engine, film, scene, whole }}
        {...{ at: props.at, cuts: [], snaps: props.snaps, go: props.go }}
        chosen={props.marker}
        choose={props.chooseMarker}
      />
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
function Inside(props: Props) {
  const { at, choose, chooseAll, go, run, cuts, snaps, shown: _, ...rest } = props;
  const { marker: _marker, chooseMarker: _choose, ...more } = rest;
  const { engine, film, scene, chosen, outline } = more;
  const near = useStretch()?.near;
  /** The first row that is seen, and only every other one, so that less is asked for. */
  const [top, setTop] = useState(0);
  const isOpen = more.unfolded.some((id) => id !== CAMERAS);
  const args = {
    film: film.id,
    ...(scene && { scene }),
    ...(chosen.length > 0 && { chosen: chosen.map(({ id }) => id) }),
    ...(near && { from: near[0], to: near[1] }),
    first: Math.max(top - 1, 0),
    rows: (isOpen ? SEEN_UNFOLDED : SEEN) + 4,
    ...(isOpen && { find: more.unfolded.filter((id) => id !== CAMERAS) }),
  };
  const said = useWatch(engine, "timeline.rows", args);
  const markers = useMarkers(engine, film.id);
  // What a hand holds stays there while the next answer is on its way.
  const [last, setLast] = useState<Said>();
  if (said && "rows" in said && said !== last) setLast(said);
  const [held, hold] = useState<number>();
  const whole = held ?? more.whole;
  /** How much is below each unfolded row. */
  const [high, setHigh] = useState<Record<string, number>>({});
  const tall = useSteady((id: string, much: number) =>
    setHigh((is) => (is[id] === much ? is : { ...is, [id]: much })),
  );
  const folds = useSame(
    (last?.found ?? [])
      .filter(({ placement }) => more.unfolded.includes(placement))
      .map(({ placement, at }): Fold => ({ at, high: high[placement] ?? 0 })),
  );
  const [copied, copy] = useState<Copied>();
  /** The moment that is met right now. */
  const [met, setMet] = useState<number>();
  const drag = use(CellsContext)?.drag;
  const grab = useSteady((is: Taking, width: number) => {
    if (!drag || !last || width <= 0) return undefined;
    const its = drag(is.name, is.shot ?? undefined);
    hold(whole);
    const flags = (markers ?? []).flatMap((is) => seenAt(is, scene));
    const others = snaps ? othersIn(last, at, cuts, is.along, [...flags, ...(is.more ?? [])]) : [];
    const reach = (defaults.value.editor.hand.time / width) * whole;
    const end = (how: "commit" | "cancel") => () => {
      setMet(undefined);
      its[how]().finally(() => {
        is.shows(undefined);
        hold(undefined);
      });
    };
    return {
      update: (x: number, { altKey, shiftKey } = { altKey: false, shiftKey: false }, y = 0) => {
        const isOne = is.both && shiftKey && !altKey;
        const isAside = Math.abs(x) >= Math.abs(y);
        const down = isOne && isAside ? 0 : y;
        const by = isOne && !isAside ? 0 : (x / width) * whole;
        // What only goes up and down does not come to a frame by that.
        const isStill = !!is.both && by === 0;
        const isFree = is.isFree || isStill || (altKey && shiftKey);
        const free = { ref: 0, at: Math.round((is.its[0] ?? 0) + by), met: false };
        const come = isFree ? free : meet(by, is.its, others, reach, film.fps);
        if (!come) return;
        is.shows(come.at);
        setMet(come.met ? come.at : undefined);
        const when = is.shot ? { T: come.at } : { t: come.at };
        its.update(is.args(come.ref, when, altKey && !shiftKey, { by, down, isStill }));
      },
      commit: end("commit"),
      cancel: end("cancel"),
    };
  });
  /** What the film shows at a moment, or what a scene does then. */
  const find = useSteady(async (moment: number) => {
    const at = startOf(Math.max(nearestFrame(moment, film.fps), 0), film.fps);
    if (scene) return { at, t: at, shot: null, camera: null };
    const said = await engine?.ask("film.at", { film: film.id, T: at });
    if (!said || "refused" in said || said.t === null) return undefined;
    const shot = outline.shots.find(({ id }) => id === said.shot);
    return { at, t: said.t, shot: said.shot, camera: shot?.camera ?? null };
  });
  /** All that moves of what is chosen, when this is one of them, wherever its row is. */
  const along = useSteady(async (id: string) => {
    const ids = chosen.map(({ id }) => id);
    if (!ids.includes(id) || ids.length === 1) return [id];
    const args = { film: film.id, ...(scene && { scene }), chosen: ids, rows: 0 };
    const said = await engine?.ask("timeline.rows", args);
    const rows = said && "rows" in said ? said.rows.filter(({ of }) => of > 0) : [];
    const moves = rows.map(({ placement }) => placement).filter((id) => ids.includes(id));
    return moves.includes(id) ? moves : [id];
  });
  const steady = {
    choose: useSteady(choose),
    chooseAll: useSteady(chooseAll),
    go: useSteady(go),
    run: useSteady(run),
    ...{ grab, find, along, tall, copied, copy: useSteady(copy) },
    paste: useSteady(async (to: string | undefined) => {
      const seen = await find(at);
      const id = to ?? seen?.camera;
      if (!copied || !seen || !id) return;
      const when = scene ? { t: at } : { T: at };
      const ids = { take: newId("tk"), layer: newId("ly") };
      const args = { ...copied, to: id, ...when, ...ids };
      run({ name: "motion.copyKeys", args, ...(seen.shot && { seenShot: seen.shot }) });
    }),
  };
  if (!last || whole <= 0) return null;
  const now = (
    <>
      <i data-moment-now style={{ left: `${Math.min(at / whole, 1) * 100}%` }} />
      {met !== undefined && <i data-met style={{ left: `${(met / whole) * 100}%` }} />}
    </>
  );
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
        className={isOpen ? "list unfolded" : "list"}
        onScroll={({ currentTarget: { scrollTop } }) =>
          setTop(Math.floor(rowAt(folds, scrollTop) / 2) * 2)
        }
      >
        <All
          {...more}
          {...{ whole }}
          rows={last.rows}
          first={last.first}
          all={last.all}
          used={last.used}
          folds={folds}
          {...steady}
        />
        {now}
      </Wide>
      <Whole {...{ outline, scene, film }} first={last.rows[0]?.scene} />{" "}
      <Do name="view.setSnap" given={{ moments: !snaps }} aria-pressed={snaps}>
        Meet other moments
      </Do>
    </div>
  );
}

/** Goes to all of a scene and back to the film. */
function Whole({
  outline,
  scene,
  film,
  first,
}: Pick<Props, "outline" | "scene" | "film"> & { first: string | undefined }) {
  if (scene) {
    const isEmpty = !outline.shots.some((shot) => shot.film === film.id && !shot.off);
    const off = isEmpty ? "No shot of this film is shown yet" : undefined;
    return (
      <Do name="view.scene" given={{ id: film.id }} off={off} data-whole>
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

type AllProps = Omit<Props, "at" | "shown" | "cuts" | "snaps" | "marker" | "chooseMarker"> &
  Pick<Parameters<typeof Unfolded>[0], "tall" | "copied" | "copy" | "paste"> &
  Hands & {
    rows: Row[];
    /** The how manieth of all the first one is, and how many there are. */
    first: number;
    all: number;
    /** What the film shows of a scene that is seen alone. */
    used: Said["used"];
    folds: Fold[];
  };

/** Not drawn again only because a film plays. */
const All = memo(function All(props: AllProps) {
  const { rows, first, all, outline, chosen, chooseAll, on, used, folds, unfolded, ...more } =
    props;
  const { run } = more;
  const isOn = new Set(chosen.map(({ id }) => id));
  const list = useRef<HTMLUListElement>(null);
  const { box, ...hand } = useBox(({ left, right, top, bottom, width }, isMore) => {
    const [from, to] = [left, right].map((x) => (x / width) * props.whole) as [number, number];
    const touched = rows.filter(({ bars, marks }, at) => {
      const y = topOf(folds, first + at);
      const isAt = marks.some(({ at, until }) => at <= to && (until ?? at) >= from);
      return (
        y < bottom && y + HIGH > top && (isAt || bars.some((is) => is[0] <= to && is[1] >= from))
      );
    });
    chooseAll(
      touched.map(({ placement }) => placement),
      isMore,
    );
  });
  /** Which row a hand holds, and how many stand before the place where it would go. */
  const [put, setPut] = useState<{ placement: string; to: number }>();
  const carry = (row: Row) => ({
    move: (y: number) => {
      const above = list.current?.getBoundingClientRect().top ?? 0;
      const to = gapAt(folds, y - above, all);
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
    <ul
      ref={list}
      aria-label="What moves"
      data-do="view.choose"
      style={{ height: topOf(folds, all) }}
      {...hand}
    >
      {rows.map((row, at) => (
        <Line
          key={row.placement}
          {...more}
          row={row}
          top={topOf(folds, first + at)}
          name={placementName(outline, row.placement)}
          isChosen={isOn.has(row.placement)}
          points={on?.points ?? NONE}
          used={used}
          carry={carry(row)}
          isUnfolded={unfolded.includes(row.placement)}
        />
      ))}
      {rows.map(
        ({ placement }, at) =>
          unfolded.includes(placement) && (
            <Unfolded
              key={placement}
              {...more}
              outline={outline}
              placement={placement}
              top={topOf(folds, first + at) + HIGH}
            />
          ),
      )}
      {put && <i data-drop={put.to} style={{ top: topOf(folds, put.to) }} />}
      {box && <i data-box style={box} />}
    </ul>
  );
});
const NONE: string[] = [];

type CamerasProps = Omit<AllProps, "rows" | "first" | "all" | "used" | "chooseAll" | "folds"> & {
  is: NonNullable<Said["cameras"]>;
};

/** What the camera of each shot does, in one row, whichever of them it is. */
const Cameras = memo(function Cameras(props: CamerasProps) {
  const { is, on, outline: _, chosen: __, unfolded, tall: ___, ...more } = props;
  const [below, setBelow] = useState(0);
  const isUnfolded = unfolded.includes(CAMERAS);
  const tall = useSteady((_: string, high: number) => setBelow(high));
  return (
    <ul aria-label="Cameras" style={{ height: HIGH + (isUnfolded ? below : 0) }}>
      <Line
        {...more}
        row={is}
        top={0}
        name="Cameras"
        isChosen={false}
        points={on?.points ?? NONE}
        isUnfolded={isUnfolded}
      />
      {isUnfolded && <Unfolded {...more} outline={props.outline} top={HIGH} tall={tall} />}
    </ul>
  );
});
