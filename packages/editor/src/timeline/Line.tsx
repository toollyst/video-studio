import { type Slide, useHand, useSteady } from "@kopfkino/ui";
import { useRef, useState } from "react";
import type { Answers, Command, Name, Outline, Refused } from "../bridge/messages.ts";
import { countOf, timeText } from "../bridge/time.ts";
import { Do } from "../Do.tsx";

type Said = Exclude<Answers["timeline.rows"], Refused>;
export type Row = Said["rows"][number];
type Mark = Row["marks"][number];
type When = { T: number } | { t: number };

/** So far a hand may tremble before a press takes a row along, in CSS pixels. */
const TREMBLE = 4;

/** What a hand takes along through the time. */
export type Taking = {
  name: Name;
  /** The shot in which it began. Its time counts until the end, whatever is shown elsewhere. */
  shot: string | null;
  /** Each of these moments can meet another one. */
  its: number[];
  /** What goes along, so that nothing of it is met. */
  along: string[];
  /** The arguments when that one of its moments comes then, and with Alt nothing else does. */
  args: (ref: number, when: When, alone: boolean, far: Far) => object;
  /** It can also go up and down, and with Shift only one of the two. */
  both?: boolean;
  /** It meets nothing, and not even a frame. */
  isFree?: boolean;
  /** Other moments that it can meet, which have no marks in the rows. */
  more?: number[];
  /** Hears where the first of its moments is, and nothing once it is over. */
  shows: (at: number | undefined) => void;
};

/** How far a hand is from where it began. */
type Far = {
  /** In flicks. */
  by: number;
  /** In CSS pixels. */
  down: number;
  /** Whether it only goes up and down. */
  isStill: boolean;
};

export type Hands = {
  /** Begins to drag, in a time that is so many pixels wide. */
  grab: (is: Taking, width: number) => Slide | undefined;
  /** What is seen at a moment: when that is in the scene, in which shot, and its camera. */
  find: (
    moment: number,
  ) => Promise<{ at: number; t: number; shot: string | null; camera: string | null } | undefined>;
  /** Everything that goes along with this one. */
  along: (id: string) => Promise<string[]>;
};

type LineProps = Hands & {
  film: Outline["films"][number];
  whole: number;
  choose: (placement: string, point: string | null, more?: boolean) => void;
  go: (t: number) => void;
  /** `placement` is missing where it is about several. */
  row: Pick<Row, "bars" | "marks" | "of"> & Partial<Pick<Row, "placement" | "ends">>;
  /** How far down it is. */
  top: number;
  name: string;
  isChosen: boolean;
  /** Which points of a path are chosen. */
  points: string[];
  used?: Said["used"];
  /** What a hand does that takes it up or down by its name. */
  carry?: { move: (y: number) => void; end: (is: boolean) => void };
  /** Whether its lines are below it. */
  isUnfolded: boolean;
};

/** One command for all of these, as one step. */
function forAll(ids: string[], name: "motion.shift" | "motion.stretch", args: object): object {
  const commands: Command[] = ids.map((placement) => ({ name, args: { placement, ...args } }));
  const called = name === "motion.shift" ? "Move in time" : "Stretch in time";
  return commands.length > 1 ? { name: called, commands } : { placement: ids[0], ...args };
}

/** One that moves: from when to when, and where somebody said something about it. */
export function Line(props: LineProps) {
  const { row, top, name, isChosen, points, used = [], carry, isUnfolded, ...more } = props;
  const { film, whole, choose, grab, find, along } = more;
  const { placement, ends } = row;
  /** The mark that a hand holds, and where it is then: what the shots show there does not count. */
  const [held, setHeld] = useState<{ key: string; is: Mark; at?: number }>();
  /** Where the hand is that has a bar, an end of it, or the end of a stay. */
  const [grip, setGrip] = useState<number>();
  const line = useRef<HTMLLIElement>(null);
  const times = new Map<string, number>();
  const marks = row.marks.map((is): [string, Mark] => {
    const what = `${is.placement} ${is.shot ?? ""} ${is.point ?? is.t}`;
    const n = (times.get(what) ?? 0) + 1;
    times.set(what, n);
    return [`${what} ${n}`, is];
  });
  const isThere = held && marks.some(([key]) => key === held.key);
  if (held && !isThere) marks.push([held.key, held.is]);
  // Always in the same order: one that is moved in the page would slip out of the hand.
  marks.sort(([a], [b]) => (a < b ? -1 : 1));
  const says = (at: number, shot: string | null) =>
    timeText(at, { ...countOf(film), ...(shot && { zero: film.startTimecode }) });
  const part = (t: number) => `${(t / whole) * 100}%`;
  const width = () => line.current?.getBoundingClientRect().width ?? 0;

  const from = useRef({ x: 0, more: false });
  const shift = useSteady(async () => {
    const box = line.current?.getBoundingClientRect();
    if (!box) return undefined;
    const seen = await find(((from.current.x - box.left) / box.width) * whole);
    const id = placement ?? seen?.camera;
    if (!seen || !id) return undefined;
    const ids = await along(id);
    if (!isChosen) choose(id, null);
    const its = row.marks.filter((is) => is.shot === seen.shot && is.placement === id);
    // With too many of them, or none, it goes by what was under the hand.
    const refs = its.length > 0 ? its : [seen];
    const args = (ref: number, when: When) =>
      forAll(ids, "motion.shift", { from: refs[ref]?.t, ...when });
    return grab(
      {
        name: ids.length > 1 ? "batch" : "motion.shift",
        ...{ shot: seen.shot, its: refs.map(({ at }) => at), along: ids, args, shows: setGrip },
      },
      box.width,
    );
  });
  const hand = useHand(shift, () => {
    const { x, more } = from.current;
    if (placement) return choose(placement, null, more);
    const box = line.current?.getBoundingClientRect();
    if (box)
      find(((x - box.left) / box.width) * whole).then(
        (is) => is?.camera && choose(is.camera, null, more),
      );
  });

  /** The first or last of all marks, wherever that is seen. */
  const endOf = (edge: 0 | 1) => {
    const there = row.marks.filter(({ t }) => t === ends?.[edge]);
    return there.at(edge - 1);
  };
  return (
    // The bars themselves come and go while one of them is dragged.
    <li
      ref={line}
      data-do="motion.shift"
      data-moves={placement}
      data-chosen={isChosen || undefined}
      style={{ top }}
      {...hand}
      onPointerDown={(event) => {
        // With Shift a box is drawn over it, and with Alt too it goes without meeting anything.
        if ((event.shiftKey && !event.altKey) || !(event.target as Element).matches("[data-bar]"))
          return;
        from.current = { x: event.clientX, more: isMore(event) };
        hand.onPointerDown(event);
      }}
    >
      {(row.of > 0 || isUnfolded) && (
        <Do
          name="view.unfold"
          given={placement ? { placement } : {}}
          aria-expanded={isUnfolded}
          aria-label={`Lines of ${name}`}
        >
          {isUnfolded ? "▾" : "▸"}
        </Do>
      )}
      {placement && carry ? (
        <Title {...{ name, carry }} choose={(more) => choose(placement, null, more)} />
      ) : (
        <b>{name}</b>
      )}
      {row.bars.map(([from, to]) => (
        <i key={from} data-bar style={{ left: part(from), width: part(to - from) }} />
      ))}
      {marks.map(([key, is]) => {
        const mine = held?.key === key;
        const its = {
          is,
          width,
          grab,
          shows: (at: number | undefined) =>
            setHeld(at === undefined ? undefined : { key, is: mine ? held.is : is, at }),
        };
        // It is where the engine lets it come to, as long as it is seen there.
        const at = mine && !isThere ? (held.at ?? is.at) : is.at;
        return (
          <One
            key={key}
            {...more}
            {...its}
            at={at}
            part={part}
            // As long as the film shows something of the scene, the rest of that is pale.
            isOut={used.length > 0 && !used.some(({ from, to }) => from <= is.t && is.t <= to)}
            isChosen={is.point !== null && points.includes(is.point)}
            says={says(is.at, is.shot)}
            stays={setGrip}
          />
        );
      })}
      {isChosen &&
        placement &&
        ends &&
        ends[0] < ends[1] &&
        ([0, 1] as const).map((edge) => (
          <End
            key={edge}
            {...{ edge, ends, placement, along, grab, width, part }}
            is={endOf(edge)}
            shows={setGrip}
          />
        ))}
      {(grip ?? held?.at) !== undefined && (
        <output style={{ left: part(grip ?? held?.at ?? 0) }}>
          {says(grip ?? held?.at ?? 0, row.marks[0]?.shot ?? null)}
        </output>
      )}
      {row.marks.length === 0 && row.of > 0 && row.bars.length > 0 && (
        <small data-count>{row.of} keys</small>
      )}
    </li>
  );
}

const isMore = (event: { ctrlKey: boolean; metaKey: boolean; shiftKey: boolean }) =>
  event.ctrlKey || event.metaKey || event.shiftKey;

type TitleProps = {
  name: string;
  choose: (more: boolean) => void;
  carry: NonNullable<LineProps["carry"]>;
};

/** Chooses what moves in a row, and takes the row to another place. */
function Title({ name, choose, carry }: TitleProps) {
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
      onClick={(event) => {
        if (!moved.current) choose(isMore(event));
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

type Held = Pick<Hands, "grab"> & {
  /** How wide all of the time is, in CSS pixels. */
  width: () => number;
  part: (t: number) => string;
  shows: (at: number | undefined) => void;
};

type EndProps = Held & {
  /** The first or the last one. */
  edge: 0 | 1;
  /** When both are, in the scene. */
  ends: [number, number];
  placement: string;
  /** Nothing when it is not seen, but a hand can have it all the same. */
  is: Mark | undefined;
} & Pick<Hands, "along">;

/** Lets all that something does take longer or shorter. The other end stays where it is. */
function End({ edge, ends, placement, is, along, grab, width, part, shows }: EndProps) {
  const take = useSteady(async () => {
    if (!is) return undefined;
    const ids = await along(placement);
    const both = { from: ends[edge], fixed: ends[1 - edge] };
    const args = (_: number, when: When) => forAll(ids, "motion.stretch", { ...both, ...when });
    const name = ids.length > 1 ? "batch" : "motion.stretch";
    return grab({ name, shot: is.shot, its: [is.at], along: ids, args, shows }, width());
  });
  const hand = useHand(take, () => {});
  return (
    <i
      data-do="motion.stretch"
      data-end={edge ? "end" : "start"}
      style={is ? { left: part(is.at) } : { display: "none" }}
      {...hand}
    />
  );
}

type OneProps = Held & {
  choose: LineProps["choose"];
  go: LineProps["go"];
  is: Mark;
  at: number;
  isChosen: boolean;
  isOut: boolean;
  says: string;
  /** Hears until when it stays while a hand has the end of that. */
  stays: (at: number | undefined) => void;
};

/** A moment that somebody set. What was said there goes to another one with a hand. */
function One({ is, at, isChosen, isOut, says, choose, go, ...more }: OneProps) {
  const { grab, width, part, shows, stays } = more;
  const { placement, point, shot, until } = is;
  /** While a hand has its end, that is there also when it does not stay any more. */
  const [end, setEnd] = useState<number>();
  const take = (does: "motion.setPointTime" | "motion.setStay", from: number) => {
    choose(placement, point);
    const keys = { of: placement, from: is.t };
    const taking: Taking = {
      ...{ name: point ? does : "motion.moveKeys", shot, its: [from], along: [placement] },
      // Nobody has to hit the last moment that it can be there.
      args: (_, when, keepRest) => ({
        ...(point ? { placement, point, keepRest } : keys),
        ...{ ...when, nearest: true },
      }),
      shows: (at) => {
        if (does === "motion.setPointTime") return shows(at);
        setEnd(at);
        stays(at);
      },
    };
    return Promise.resolve(grab(taking, width()));
  };
  const press = () => {
    choose(placement, point);
    go(is.at);
  };
  const hand = useHand(
    useSteady(() => take("motion.setPointTime", is.at)),
    press,
  );
  const last = until ?? end;
  const pull = useHand(
    useSteady(() => take("motion.setStay", last ?? is.at)),
    press,
  );
  const long =
    last === undefined ? undefined : `calc(${part(Math.max((until ?? at) - at, 0))} + 14px)`;
  return (
    <>
      <Do
        name="view.choose"
        data-moment={point ?? ""}
        data-passes={is.passes || undefined}
        data-stays={last !== undefined || undefined}
        data-out={isOut || undefined}
        aria-label={`${point ? (is.passes ? "Passes" : "Is there") : "Key"} at ${says}`}
        aria-pressed={isChosen}
        style={{ left: part(at), width: long }}
        {...hand}
        // A press comes by way of the hand, and only a key of the keyboard is left for this.
        onClick={({ detail }: { detail: number }) => detail === 0 && press()}
      >
        {!is.passes && is.n}
      </Do>
      {last !== undefined && (
        <i data-do="motion.setStay" style={{ left: part(until ?? at) }} {...pull} />
      )}
    </>
  );
}
