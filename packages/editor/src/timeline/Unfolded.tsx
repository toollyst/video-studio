import { Choice, useHand, useSteady } from "@kopfkino/ui";
import { memo, type PointerEvent, type ReactNode, use, useEffect, useRef, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Args, Command, Outline } from "../bridge/messages.ts";
import { countOf, timeText } from "../bridge/time.ts";
import { Do, DoingContext } from "../Do.tsx";
import { GoesWith } from "../markers/GoesWith.tsx";
import { byId } from "../names.ts";
import { useWatch } from "../use.ts";
import { labelOf, SHAPES } from "../values/labels.ts";
import { short } from "../values/Numbers.tsx";
import {
  AXES,
  bandOf,
  downOf,
  groupsOf,
  idOf,
  type keysOf as KeysOf,
  keysOf,
  LANE,
  type Lane,
  type LaneKey,
  nameOf,
  pathsOf,
  perPixel,
  type Range,
  rangeOf,
  round,
  shownOf,
  unitOf,
  widened,
  wordsOf,
  writtenOf,
} from "./curve.ts";
import { CAMERAS, HIGH, type Rooms, roomOf } from "./folds.ts";
import type { Hands, Line, Taking } from "./Line.tsx";
import { useStretch } from "./Stretching.tsx";
import { useBox } from "./useBox.ts";

type FromLine = Pick<Parameters<typeof Line>[0], "film" | "whole" | "choose" | "go" | "grab">;
/** Keys that somebody wants to say again elsewhere. */
export type Copied = { from: string; keys: ReturnType<typeof KeysOf> };

type Props = FromLine &
  Pick<Hands, "find"> & {
    engine: Engine | undefined;
    outline: Outline;
    scene: string | undefined;
    /** Whose row it is. Nothing for that of all cameras. */
    placement?: string;
    /** How far down it is. */
    top: number;
    rooms: Rooms;
    /** Hears how much room it takes, in CSS pixels. */
    tall: (placement: string, high: number) => void;
    copied: Copied | undefined;
    copy: (keys: Copied) => void;
    /** Says the keys again at the moment on screen. */
    paste: (to: string | undefined) => void;
    run: (command: Command) => Promise<boolean>;
  };

/** Where the buttons for the chosen keys are. */
const BAR = 22;
/** For a picture that is not as wide as it will be. */
const COLUMNS = 600;
const PACES: Record<string, string> = { auto: "Auto", even: "Evenly", slow: "Gently" };

type Picked = { lane: Lane; key: LaneKey };

type Each = Args["batch"]["commands"][number];
/** One command for all of these, as one step. */
const together = (name: string, commands: Each[]): Command | undefined =>
  commands.length > 1 ? { name: "batch", args: { name, commands } } : commands[0];

/** Below a row: how fast it goes, and each of its values that changes, one line below the other. */
export function Unfolded(props: Props) {
  const { engine, film, scene, whole, placement, top, rooms, tall, run, ...more } = props;
  const stretch = useStretch();
  const [from, to] = stretch?.near ?? [0, whole];
  const wide = stretch ? (stretch.width * stretch.times * (to - from)) / whole : COLUMNS;
  const said = useWatch(engine, "timeline.curves", {
    film: film.id,
    ...(scene && { scene }),
    ...(placement && { placement }),
    ...{ from, to: Math.max(to, from + 1) },
    columns: Math.max(Math.ceil(wide), 1),
  });
  // What is seen stays until the next answer.
  const [lanes, setLanes] = useState<Lane[]>();
  if (said && "lanes" in said && said.lanes !== lanes) setLanes(said.lanes);
  const high = BAR + (lanes?.length ? lanes.length * LANE : HIGH);
  const id = placement ?? CAMERAS;
  useEffect(() => tall(id, high), [tall, id, high]);

  const [picks, setPicks] = useState<string[]>([]);
  const all = (lanes ?? []).flatMap((lane) => lane.keys.map((key) => ({ lane, key })));
  const seen = new Set<string>();
  const picked = all.filter(({ lane, key }) => {
    const id = idOf(lane, key);
    // One that two shots show is one all the same.
    if (!picks.includes(id) || seen.has(id)) return false;
    return !!seen.add(id);
  });
  const pickedNow = useSteady(() => picked);
  const steady = {
    pick: useSteady((ids: string[], more: boolean) =>
      setPicks((is) => {
        const others = is.filter((id) => !ids.includes(id));
        const has = others.length < is.length;
        return !more ? ids : has && ids.length === 1 ? others : [...others, ...ids];
      }),
    ),
    choose: useSteady(more.choose),
    go: useSteady(more.go),
    grab: useSteady(more.grab),
  };
  const does = doing(picked, run, more, placement);
  /** One box takes keys of all the lines that it goes over. */
  const { box, ...draws } = useBox(({ left, right, top, bottom, width }, more) => {
    const [from, to] = [left, right].map((x) => (x / width) * whole) as [number, number];
    const isIn = ({ lane, key }: Picked) => {
      const above = (lanes ?? []).indexOf(lane) * LANE;
      const range = rooms[roomOf(id, nameOf(lane))] ?? rangeOf(lane);
      return (
        from <= key.at &&
        key.at <= to &&
        shownOf(lane, key.v)
          .map((v) => above + (lane.kind === "color" ? LANE / 2 : downOf(range, v)))
          .some((y) => top <= y && y <= bottom)
      );
    };
    steady.pick(
      all.filter(isIn).map(({ lane, key }) => idOf(lane, key)),
      more,
    );
  }, "[data-lane]");
  return (
    <li
      data-lanes={id}
      data-do="motion.deleteKeys"
      style={{ top, height: high }}
      // The keys of the keyboard are about what was pressed last.
      tabIndex={-1}
      onPointerDown={({ currentTarget }) => currentTarget.focus({ preventScroll: true })}
      onKeyDown={(event) => {
        const { key, ctrlKey, metaKey } = event;
        // What is typed in a list is about that.
        if ((event.target as Element).matches("select")) return;
        const has = picked.length > 0;
        const does_ =
          ctrlKey || metaKey
            ? { c: has && does.copy, v: more.copied && does.paste }[key]
            : { Delete: does.remove, Backspace: does.remove, Escape: () => setPicks([]) }[key];
        if (!does_ || (!has && does_ !== does.paste)) return;
        event.preventDefault();
        event.stopPropagation();
        does_();
      }}
    >
      <Bar {...{ picked, does, copied: more.copied }}>
        {picked[0] && (
          <GoesWith
            {...{ engine, film: film.id }}
            scene={byId(props.outline.placements, picked[0].key.placement)?.scene}
            marker={
              picked.every(({ key }) => key.marker === picked[0]?.key.marker)
                ? picked[0].key.marker
                : undefined
            }
            choose={does.goWith}
          />
        )}
      </Bar>
      {lanes?.length === 0 && <span>Nothing of it changes with time in this part</span>}
      <div {...draws}>
        {lanes?.map((lane) => (
          <OneLane
            key={nameOf(lane)}
            {...{ film, whole, lane, picks, picked: pickedNow, ...steady }}
            placement={placement}
            room={rooms[roomOf(id, nameOf(lane))]}
          />
        ))}
        {box && <i data-box style={box} />}
      </div>
    </li>
  );
}

type Does = ReturnType<typeof doing>;

/** What can be done with all chosen keys. Several things are one step. */
function doing(
  picked: Picked[],
  run: Props["run"],
  { copied, copy, paste }: Pick<Props, "copied" | "copy" | "paste">,
  placement: string | undefined,
) {
  const all = (name: string, one: (is: Picked) => Each[]) => {
    const whole = together(name, picked.flatMap(one));
    if (whole) run(whole);
  };
  const its = ({ lane, key }: Picked) => ({
    of: key.placement,
    field: lane.field ?? "",
    own: key.own,
  });
  return {
    shape: (shape: string) =>
      all("How values go on", (is) =>
        is.lane.field === null
          ? []
          : [{ name: "motion.setKeyShape", args: { ...its(is), shape } } as Each],
      ),
    pace: (to: string) =>
      all("How fast it goes", ({ key: { placement, point, side } }) =>
        point === null ? [] : [{ name: paceOf(side), args: { placement, point, to } } as Each],
      ),
    remove: () =>
      all("Take keys away", (is) =>
        is.lane.field === null ? [] : [{ name: "motion.deleteKeys", args: its(is) }],
      ),
    goWith: (marker: string | null) => {
      const by = Map.groupBy(picked, ({ key }) => key.placement);
      const all = [...by].map(([of, all]): Each => {
        const points = all.flatMap(({ key }) => key.point ?? []);
        const fields = Map.groupBy(
          all.filter(({ lane }) => lane.field !== null),
          ({ lane }) => lane.field ?? "",
        );
        const keys = [...fields].map(([field, all]) => ({
          field,
          at: all.map(({ key }) => key.own),
        }));
        const args = {
          ...{ of, marker },
          ...(points.length > 0 && { points: [...new Set(points)] }),
          ...(keys.length > 0 && { keys }),
        };
        return { name: "motion.goWith", args };
      });
      const whole = together("Go along with a marker", all);
      if (whole) run(whole);
    },
    copy: () => {
      const from = picked.find(({ lane }) => lane.field !== null)?.key.placement;
      const keys = keysOf(picked.filter(({ key }) => key.placement === from));
      if (from && keys.length > 0) copy({ from, keys });
    },
    paste: () => {
      if (copied) paste(placement);
    },
  };
}
const paceOf = (side: LaneKey["side"]) =>
  side === "leave" ? "motion.setLeave" : "motion.setArrive";

type BarProps = {
  picked: Picked[];
  does: Does;
  copied: Copied | undefined;
  children: ReactNode;
};

/** What can be done with the chosen keys. */
function Bar({ picked, does, copied, children }: BarProps) {
  const values = picked.filter(({ lane }) => lane.field !== null);
  const speeds = picked.filter(({ lane }) => lane.field === null);
  const off = values.length > 0 ? undefined : "Press a key of a value first";
  const same = (all: string[]) => (all.every((one) => one === all[0]) ? (all[0] ?? "") : "");
  const shape = same(values.map(({ key }) => key.shape));
  const pace = same(speeds.map(({ key }) => (typeof key.pace === "string" ? key.pace : "")));
  const switches = values.every(({ lane }) => lane.kind === "switch");
  const shapes = Object.entries(SHAPES).filter(([id]) => !switches || /step|jump/.test(id));
  return (
    <div>
      {values.length > 0 && (
        <Choice
          label="Goes on"
          does="motion.setKeyShape"
          value={shape}
          options={shape in SHAPES ? shapes : [[shape, "–"], ...shapes]}
          choose={(to) => to in SHAPES && does.shape(to)}
        />
      )}
      {speeds.length > 0 && (
        <Choice
          label="How fast"
          does="motion.setArrive"
          value={pace}
          options={
            pace in PACES ? Object.entries(PACES) : [[pace, "As it is"], ...Object.entries(PACES)]
          }
          choose={(to) => to in PACES && does.pace(to)}
        />
      )}{" "}
      <Do name="motion.deleteKeys" off={off} onClick={does.remove}>
        Take away
      </Do>{" "}
      <Do name="motion.copyKeys" aria-label="Copy keys" off={off} onClick={does.copy}>
        Copy
      </Do>{" "}
      <Do
        name="motion.copyKeys"
        aria-label="Paste keys here"
        off={copied ? undefined : "Copy keys first"}
        onClick={does.paste}
      >
        Paste here
      </Do>{" "}
      {children}
    </div>
  );
}

/** What a hand has of a lane: a key with those of its numbers that are the same, or a handle. */
type Hit = Picked & { ids: string[]; group: number[]; side?: "in" | "out" | undefined };

type LaneProps = Pick<FromLine, "film" | "whole" | "choose" | "go" | "grab"> & {
  lane: Lane;
  placement: string | undefined;
  /** What is chosen, also in the other lanes. */
  picks: string[];
  pick: (ids: string[], more: boolean) => void;
  /** What that is now. */
  picked: () => Picked[];
  /** From where to where it goes when somebody said so. */
  room: Range | undefined;
};

const isMore = (event: { ctrlKey: boolean; metaKey: boolean; shiftKey: boolean }) =>
  event.ctrlKey || event.metaKey || event.shiftKey;

/** One value or the speed: its line, and what somebody said of it. */
const OneLane = memo(function OneLane(props: LaneProps) {
  const { film, whole, lane, placement, picks, pick, room, choose, go, grab } = props;
  const { act } = use(DoingContext) ?? {};
  const field = nameOf(lane);
  const label = lane.field === null ? "Speed" : labelOf(lane.field);
  const box = useRef<HTMLDivElement>(null);
  /** While a hand has something of it, all others stay where they are. */
  const [still, setStill] = useState<Range>();
  const range = still ?? room ?? rangeOf(lane);
  const [held, setHeld] = useState<{ id: string; at: number }>();
  const hit = useRef<Hit & { more: boolean }>(undefined);
  const part = (t: number) => `${(t / whole) * 100}%`;
  const isFlat = lane.kind === "color";
  const down = (v: number) => (isFlat ? LANE / 2 : downOf(range, v));

  // Each one that is seen, also when that is the same key in another shot.
  const times = new Map<string, number>();
  const all = lane.keys.map((key) => {
    const id = idOf(lane, key);
    const nth = times.get(id) ?? 0;
    times.set(id, nth + 1);
    return { key, id, at: `${id} ${nth}` };
  });
  const others = (is: LaneKey, by: number) =>
    lane.keys.find(
      (one) => one.placement === is.placement && one.n === is.n + by && one.shot === is.shot,
    );

  const take = useSteady(() => {
    const is = hit.current;
    const width = box.current?.getBoundingClientRect().width ?? 0;
    if (!is) return undefined;
    const isPicked = is.ids.every((id) => picks.includes(id));
    if (!isPicked) pick(is.ids, false);
    choose(is.key.placement, null);
    setStill(range);
    const taking = is.side
      ? takesHandle(is, is.side, range, others)
      : lane.field === null
        ? takesSpeed(is, range)
        : takesKeys(is, range, isPicked ? props.picked() : []);
    const shows = (at: number | undefined) => {
      setHeld(at === undefined ? undefined : { id: idOf(lane, is.key), at });
      if (at === undefined) setStill(undefined);
    };
    const { placement, shot } = is.key;
    const slide = taking && grab({ along: [placement], shot, both: true, ...taking, shows }, width);
    if (!slide) setStill(undefined);
    return Promise.resolve(slide);
  });
  const hand = useHand(
    take,
    () => {
      const is = hit.current;
      if (!is || is.side) return;
      pick(is.ids, is.more);
      if (is.more) return;
      choose(is.key.placement, null);
      go(is.key.at);
    },
    { both: true },
  );
  const press = (event: PointerEvent<HTMLElement>) => {
    const there = (event.target as Element).closest<HTMLElement>("[data-key]");
    if (!there) return;
    const { key: at = "", group = "", grip } = there.dataset;
    const is = all.find((one) => one.at === at);
    const its = is && groupsOf(lane, is.key)[Number(group)];
    if (!is || !its) return;
    const side = grip === "in" || grip === "out" ? grip : undefined;
    const ids = sidesOf(lane, is.key).map((key) => idOf(lane, key));
    hit.current = { lane, key: is.key, ids, group: its, side, more: isMore(event) };
    hand.onPointerDown(event);
  };

  const wheel = useSteady((event: WheelEvent) => {
    if (!event.altKey || isFlat || lane.kind === "switch") return;
    event.preventDefault();
    event.stopPropagation();
    const top = box.current?.getBoundingClientRect().top ?? 0;
    const by = event.deltaY || event.deltaX;
    const [low, high] = widened(range, event.clientY - top, 2 ** (by / 300));
    act?.("view.setLane", { ...(placement && { placement }), field, low, high });
  });
  useEffect(() => {
    const there = box.current;
    there?.addEventListener("wheel", wheel, { passive: false });
    return () => there?.removeEventListener("wheel", wheel);
  }, [wheel]);

  const picked = all.filter(({ id }) => picks.includes(id));
  /** Handles are only there for one, or nobody could see whose they are. */
  const one = new Set(picks).size === 1 ? picked[0] : undefined;
  const heldKey = held && all.find(({ id }) => id === held.id)?.key;
  const count = countOf(film);
  const timeOf = (at: number, shot: string | null) =>
    timeText(at, { ...count, ...(shot && { zero: film.startTimecode }) });
  return (
    <div ref={box} data-lane={field} data-do="motion.moveKeys" {...hand} onPointerDown={press}>
      {lane.lines.map((line) => (
        <Drawn key={`${line.shot} ${line.from}`} {...{ lane, line, range, whole }} />
      ))}
      <b>
        {label}{" "}
        {!isFlat && lane.kind !== "switch" && (
          <small>
            {short(range[0])} to {short(range[1])} {unitOf(lane)}
          </small>
        )}{" "}
        {room && (
          <Do
            name="view.setLane"
            given={{ ...(placement && { placement }), field }}
            aria-label={`Show all of ${label}`}
          >
            Fit
          </Do>
        )}
      </b>
      <div>
        {all.map(({ key, id, at }) => {
          const v = shownOf(lane, key.v);
          // Where it leaves a point as fast as it came there, a hand takes both.
          if (key !== sidesOf(lane, key)[0]) return null;
          const groups = groupsOf(lane, key);
          // Which of its numbers it is, where they are not all the same.
          const axes = (group: number[]) =>
            groups.length > 1 ? ` ${group.map((i) => AXES[i]).join("")}` : "";
          return groups.map((group, nth) => (
            <Do
              key={`${at} ${group[0]}`}
              name={lane.field === null ? paceOf(key.side) : "motion.moveKeys"}
              data-key={at}
              data-group={nth}
              data-most={(key.most !== null && (key.v[0] ?? 0) >= key.most - 1e-6) || undefined}
              aria-label={`${label}${axes(group)} ${wordsOf(
                lane,
                group.map((i) => v[i] ?? 0),
              )} at ${timeOf(key.at, key.shot)}`}
              aria-pressed={picks.includes(id)}
              style={{
                left: part(key.at),
                top: down(v[group[0] ?? 0] ?? 0),
                ...(isFlat && { background: colorOf(v) }),
              }}
              // A press comes by way of the hand, and only a key of the keyboard is left for this.
              onClick={(event) => {
                if (event.detail > 0) return;
                pick(
                  sidesOf(lane, key).map((key) => idOf(lane, key)),
                  isMore(event),
                );
                go(key.at);
              }}
            />
          ));
        })}
        {one &&
          (["in", "out"] as const).map((side) => (
            <Grips
              key={side}
              {...{ lane, side, whole, down }}
              at={one.at}
              is={one.key}
              // Only when the other end of the line is known a hand knows how far it can go.
              next={others(one.key, side === "in" ? -1 : 1)}
            />
          ))}
      </div>
      {held && heldKey && (
        <output style={{ left: part(held.at) }}>
          {wordsOf(lane, shownOf(lane, heldKey.v))} {unitOf(lane)}{" "}
          {timeOf(heldKey.at, heldKey.shot)}
        </output>
      )}
    </div>
  );
});

const colorOf = (v: number[]) => `rgb(${v.slice(0, 3).map((x) => Math.round(x * 255))})`;

type DrawnProps = { lane: Lane; line: Lane["lines"][number]; range: Range; whole: number };

/** What it is in one shot, as a line or as a band of colors. */
const Drawn = memo(function Drawn({ lane, line, range, whole }: DrawnProps) {
  const { from, to, each, v } = line;
  const style = { left: `${(from / whole) * 100}%`, width: `${((to - from) / whole) * 100}%` };
  if (lane.kind === "color") return <i data-band style={{ ...style, background: bandOf(line) }} />;
  const steps = Math.max(v.length / each - 1, 1);
  return (
    <svg
      aria-hidden="true"
      style={style}
      viewBox={`0 0 ${steps} ${LANE}`}
      preserveAspectRatio="none"
    >
      {pathsOf(lane, line, range).map(({ d, axis }) => (
        <path key={axis ?? ""} d={d} data-axis={axis} />
      ))}
    </svg>
  );
});

type GripsProps = {
  lane: Lane;
  side: "in" | "out";
  at: string;
  is: LaneKey;
  next: LaneKey | undefined;
  whole: number;
  down: (v: number) => number;
};

/** What bends the line between two keys: from the key to where a hand can take it. */
function Grips({ lane, side, at, is, next, whole, down }: GripsProps) {
  const grip = is[side];
  if (!grip || !next || is.slow === 0) return null;
  const left = `${((is.at + grip.t * is.slow) / whole) * 100}%`;
  return groupsOf(lane, is).map((group, nth) => {
    const [i = 0] = group;
    const v = is.v[i] ?? 0;
    // A hand can take it also when it goes further than there is room.
    const within = (y: number) => Math.min(Math.max(y, 4), LANE - 4);
    const [from, to] = [down(v), within(down(v + (grip.v[i] ?? 0)))];
    const x = (t: number) => `${(t / whole) * 100}%`;
    return (
      <span key={i}>
        <svg aria-hidden="true" data-arm>
          <line x1={x(is.at)} x2={left} y1={from} y2={to} />
        </svg>
        <i
          data-do="motion.setKeyShape"
          data-key={at}
          data-group={nth}
          data-grip={side}
          style={{ left, top: to }}
        />
      </span>
    );
  });
}

/** The key itself, or both sides of a point where the speed does not change. */
function sidesOf(lane: Lane, key: LaneKey): LaneKey[] {
  if (lane.field !== null) return [key];
  const isSame = (one: LaneKey) =>
    one.placement === key.placement && one.point === key.point && one.at === key.at;
  return lane.keys.filter((one) => isSame(one) && one.shot === key.shot && one.v[0] === key.v[0]);
}

type Takes = Omit<Taking, "shows" | "along" | "shot" | "both">;

/** Takes keys to another moment, and those of one value also up and down. */
function takesKeys(is: Hit, range: Range, picked: Picked[]): Takes {
  const { lane, key, group } = is;
  // Those of another camera have a time of their own.
  const its = picked.filter((one) => one.key.placement === key.placement && one.lane.field);
  const mine = its.length > 0 ? its : [is];
  // It meets others by that which the hand has, or by any other one that goes along.
  const refs = [key, ...mine.map(({ key }) => key).filter((one) => one !== key)];
  const here = refs.filter(({ shot }) => shot === key.shot);
  const keys = keysOf(mine);
  const goes = new Set(mine.map(({ lane, key }) => idOf(lane, key)));
  const rest = lane.keys.filter((one) => !goes.has(idOf(lane, one)));
  const canRise = keys.length === 1 && (lane.kind === "number" || lane.kind === "numbers");
  const v = key.v[group[0] ?? 0] ?? 0;
  return {
    name: "motion.moveKeys",
    its: here.map(({ at }) => at),
    more: rest.map(({ at }) => at),
    args: (ref, when, _, { down, isStill }) => {
      const pixel = perPixel(range);
      const by = round(v - down * pixel, pixel) - v;
      const add = lane.kind === "number" ? by : key.v.map((_, i) => (group.includes(i) ? by : 0));
      return {
        of: key.placement,
        keys,
        ...(isStill ? { by: 0 } : { from: here[ref]?.t, ...when }),
        ...(canRise && down !== 0 && { add }),
        nearest: true,
      };
    },
  };
}

/** Says how fast something is at a point. When nothing changes there, both sides go together. */
function takesSpeed({ lane, key }: Hit, range: Range): Takes {
  const [v = 0] = shownOf(lane, key.v);
  const both = sidesOf(lane, key);
  return {
    name: both.length > 1 ? "batch" : paceOf(key.side),
    its: [key.at],
    args: (_, __, alone, { down }) => {
      const pixel = perPixel(range);
      const to = writtenOf(lane, Math.max(round(v - down * pixel, pixel), 0));
      const commands = both.map(({ placement, point, side, most }) => ({
        name: paceOf(side),
        args: { placement, point, to: Math.min(to, most ?? to) },
      }));
      const its = alone ? commands.filter(({ name }) => name === paceOf(key.side)) : commands;
      return commands.length > 1
        ? { name: "How fast it goes", commands: its }
        : (commands[0]?.args ?? {});
    },
  };
}

/** Bends the line between two keys. From then on it goes where the handles say. */
function takesHandle(
  is: Hit,
  side: "in" | "out",
  range: Range,
  others: (key: LaneKey, by: number) => LaneKey | undefined,
): Takes | undefined {
  const { lane, key, group } = is;
  const grip = key[side];
  const other = others(key, side === "in" ? -1 : 1);
  if (!grip || !other || lane.field === null) return undefined;
  const [of, field, far] = [key.placement, lane.field, other.own - key.own];
  const [low, high] = [Math.min(far, 0), Math.max(far, 0)];
  // How it goes between two is said by the first of them.
  const bends = side === "out" || other.shape === "free";
  return {
    name: bends ? "motion.setKeyShape" : "batch",
    its: [key.at],
    isFree: true,
    args: (_, __, ___, { by, down }) => {
      const pixel = perPixel(range);
      const t = Math.min(Math.max(Math.round(grip.t + by / key.slow), low), high);
      const all = grip.v.map((x, i) => {
        const v = key.v[i] ?? 0;
        return group.includes(i) && down !== 0 ? round(v + x - down * pixel, pixel) - v : x;
      });
      const handle = { t, v: lane.kind === "number" ? all[0] : all };
      const args = { of, field, own: key.own, [side]: handle };
      if (side === "out") return { ...args, shape: "free" };
      if (bends) return args;
      const free = { of, field, own: other.own, shape: "free" };
      const commands = [free, args].map((args) => ({ name: "motion.setKeyShape", args }));
      return { name: "Bend a line", commands };
    },
  };
}
