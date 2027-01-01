import { useSteady } from "@kopfkino/ui";
import { type Ref, useEffect, useImperativeHandle, useRef, useState } from "react";
import { type App, refused } from "../all/app.ts";
import type { Drag } from "../bridge/drag.ts";
import type { Engine } from "../bridge/engine.ts";
import type { FilmFrames, Outline } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND, flicks, lengthText, nearestFrame, startOf } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { defaults } from "../defaults/defaults.ts";
import { byId } from "../names.ts";
import { useWatch } from "../use.ts";
import { type ReadTime, TimeField } from "../values/TimeField.tsx";
import type { Part } from "./play.ts";
import {
  after,
  type Cut,
  cutsOf,
  edgeOf,
  frameOf,
  limitsOf,
  longerBy,
  movedTo,
  placeOf,
  type Side,
  shownAt,
  sideAt,
  type Trims,
} from "./trims.ts";
import type { usePlaying } from "./usePlaying.ts";

/** What the keys and the other parts of the page want of it. */
export type Trimmer = Pick<App, "trim.go" | "trim.side" | "trim.by" | "trim.around"> & {
  /** J, K and L, with `way` -1, 0 and 1. */
  shuttle: (way: 1 | 0 | -1, held: boolean) => void;
  /** Whoever does something else is done with what was trimmed. What plays goes on. */
  settle: () => void;
  /** The same, and nothing plays that the cut goes along with. */
  finish: () => void;
  /** What was repeated before is repeated again. */
  leave: () => void;
  /** Somebody goes to this frame. Gives which one it is when the cut goes along no more. */
  goes: (n: number) => number;
  /** Whether what a hand holds right now is this. */
  holds: () => boolean;
  /** The number that is typed next says how much. */
  type: () => void;
  /** As if nothing had been, as long as it plays. Gives whether that was so. */
  cancel: () => boolean;
};

type Props = {
  ref: Ref<Trimmer>;
  engine: Engine | undefined;
  outline: Outline;
  film: Outline["films"][number];
  frames: FilmFrames;
  /** The frame on screen. */
  n: number;
  trims: Trims;
  setTrims: (to: Trims) => void;
  /** How long everything is with what is only tried, or nothing when that is over. */
  setTried: (frames: FilmFrames | undefined) => void;
  plays: Pick<ReturnType<typeof usePlaying>, "atOnce" | "does" | "part" | "loops" | "playing"> & {
    shuttle: (way: 1 | 0 | -1, held: boolean) => void;
  };
  go: (n: number) => void;
  drag: (name: string) => Drag;
  read: ReadTime;
};

/** What is trimmed right now, which becomes one step. */
type Turn = {
  drag: Drag;
  /** How everything was before it. */
  base: FilmFrames;
  cut: Cut;
  side: Side;
  by: number;
  /** As long as it plays and the cut goes along: how far it was opened for that. */
  opened?: number | undefined;
  /** Whether it was told to play already. What played before that was something else. */
  plays?: boolean;
  /** Until the engine has said how everything is without this. A step back can be on its way. */
  sure?: Promise<void>;
  /** Whether the film is to begin again at its end when that is over. */
  loops?: boolean;
  rests?: ReturnType<typeof setTimeout>;
};
type Told = Pick<Turn, "base" | "cut" | "side" | "by"> & { was: Map<string, number> };

/** Trims the shots of a film where one ends and the next begins. Everything has a key. */
export function Trimming(props: Props) {
  const {
    ref,
    engine,
    outline,
    film,
    frames,
    n,
    trims,
    setTrims,
    setTried,
    plays,
    go,
    drag,
    read,
  } = props;
  const { fps } = film;
  const turn = useRef<Turn>(undefined);
  /** The film without what is only tried. The engine says so a bit later than it is known here. */
  const known = useRef(frames);
  /** How many steps are on their way. What comes meanwhile can be from before them. */
  const coming = useRef(0);
  /** The frame that this has put on screen last. Whoever begins is at the cut. */
  const shown = useRef(n);
  /** Goes along with the cut when that turns out to be somewhere else, unless somebody left. */
  const stay = useSteady(() => {
    const is = now();
    if (!is || before || plays.playing || n !== shown.current) return;
    const at = shownAt(known.current, is.cut, is.side, 0);
    if (at !== n) show(0, { base: known.current, ...is });
  });
  useEffect(() => {
    if (turn.current || coming.current > 0) return;
    known.current = frames;
    stay();
  }, [frames, stay]);
  const sent = useSteady(async (done: Promise<void>) => {
    coming.current++;
    await done;
    // It can have been refused, so the engine says how long everything is by now.
    const said = await engine?.ask("film.frames", { film: film.id }).catch(() => undefined);
    coming.current--;
    if (turn.current || coming.current > 0) return;
    if (said && "shots" in said) known.current = said;
    setTried(undefined);
    stay();
  });
  const [told, setTold] = useState<Told>();
  /** What was repeated before it was what is around the cut. */
  const [before, setBefore] = useState<{ part: Part; loops: boolean }>();
  const field = useRef<HTMLSpanElement>(null);

  const markers = useWatch(engine, "film.markers", { film: film.id });
  const sounds = useWatch(engine, "film.sounds", { film: film.id });
  /** Where all markers and sounds are that somebody hears or sees in the film. */
  const places = () => {
    const all = new Map<string, number>();
    if (markers && "markers" in markers)
      for (const { marker, at } of markers.markers) if (at[0] !== undefined) all.set(marker, at[0]);
    if (sounds && "sounds" in sounds)
      for (const { sound, start } of sounds.sounds) if (start !== null) all.set(sound, start);
    return all;
  };

  const now = () => {
    const at = placeOf(known.current, trims.cut, n);
    const cut = cutsOf(known.current)[at];
    return cut && { at, cut, side: sideAt(cut, trims.side) };
  };
  const show = (by: number, of: Pick<Turn, "base" | "cut" | "side">) => {
    shown.current = shownAt(of.base, of.cut, of.side, by);
    go(shown.current);
  };

  function begin(): Turn | undefined {
    const is = now();
    if (!is) return undefined;
    const { cut, side } = is;
    const started = drag(edgeOf(cut, side)[0]);
    turn.current = { drag: started, base: known.current, cut, side, by: 0 };
    setTold({ base: known.current, cut, side, by: 0, was: places() });
    return turn.current;
  }
  const tell = (by: number) => setTold((old) => old && { ...old, by });
  /** All that was done before is done by now, and nothing of this is tried yet. */
  async function look(is: Turn) {
    const said = await engine?.ask("film.frames", { film: film.id }).catch(() => undefined);
    if (!said || !("shots" in said)) return;
    const old = is.base;
    const long = ({ shots }: FilmFrames) => shots.map(({ shot, frames }) => [shot, frames]).join();
    if (long(said) === long(old)) return;
    is.base = said;
    const [least, most] = limitsOf(said, is.cut, is.side);
    const within = (by: number) => Math.min(Math.max(by, least), most);
    if (is.opened !== undefined) is.opened = within(is.opened);
    is.by = within(is.by);
    setTold((told) => (told?.base === old ? { ...told, base: said, by: is.by } : told));
    if (turn.current !== is) return;
    setTried(after(said, is.cut, is.side, is.opened ?? is.by));
    if (is.opened === undefined && !before) show(is.by, is);
  }
  function put(is: Turn, by: number) {
    is.by = by;
    is.drag.update(async () => {
      is.sure ??= look(is);
      await is.sure;
      const by = is.opened ?? is.by;
      const time = Math.sign(by) * startOf(Math.abs(by), fps);
      return { ...edgeOf(is.cut, is.side)[1], by: time };
    });
    setTried(after(is.base, is.cut, is.side, by));
  }

  const settle = useSteady(() => {
    const is = turn.current;
    // What plays and is followed ends by itself, or with a key.
    if (!is || is.opened !== undefined) return;
    clearTimeout(is.rests);
    turn.current = undefined;
    known.current = after(is.base, is.cut, is.side, is.by);
    void sent(is.by === 0 ? is.drag.cancel() : is.drag.commit());
  });
  // Nobody can trim what is not there any more.
  useEffect(
    () => () => {
      if (turn.current?.opened !== undefined) void sent(turn.current.drag.cancel());
      else settle();
    },
    [settle, sent],
  );

  const by = useSteady((frames: number) => {
    if (turn.current?.opened !== undefined) finish();
    const is = turn.current ?? begin();
    if (!is) return refused("badValue", "This film has no shots yet");
    const [least, most] = limitsOf(is.base, is.cut, is.side);
    put(is, Math.min(Math.max(is.by + frames, least), most));
    tell(is.by);
    if (before) void repeat(is.by, is);
    else show(is.by, is);
    clearTimeout(is.rests);
    is.rests = setTimeout(settle, defaults.value.editor.trim.rests * 1000);
  });

  const choose = (to: Trims) => {
    settle();
    setTrims(to);
    setTold(undefined);
    const cut = cutsOf(known.current)[placeOf(known.current, to.cut, n)];
    if (!cut) return;
    const is = { base: known.current, cut, side: sideAt(cut, to.side) };
    if (before) void repeat(0, is);
    else show(0, is);
  };

  /** Plays what is around the cut when it is so many frames later. */
  async function repeat(by: number, { base, cut, side }: Pick<Turn, "base" | "cut" | "side">) {
    const at = frameOf(base, cut) + (side === "back" ? 0 : by);
    const last = base.frames + longerBy(side, by) - 1;
    const far = nearestFrame(flicks(defaults.value.editor.trim.around), fps);
    const [from, to] = [Math.max(at - far, 0), Math.min(at + far, last)];
    const its = { film: film.id, from: startOf(from, fps), to: startOf(to, fps) };
    await turn.current?.drag.done();
    await plays.does["play.setRange"](its);
    return its;
  }
  const around = useSteady(async () => {
    if (before) return leave();
    if (turn.current?.opened !== undefined) finish();
    const is = turn.current ?? (now() && { ...now(), base: known.current, by: 0 });
    if (!is?.cut || !is.side) return refused("badValue", "This film has no shots yet");
    setBefore({ part: plays.part, loops: plays.loops });
    const { from } = await repeat(is.by, is as Turn);
    await plays.does["play.loop"]({ on: true });
    await plays.does["play.seek"]({ film: film.id, t: from });
    await plays.does["play.shuttle"]({ film: film.id, rate: 1 });
  });
  const leave = useSteady((shows = true) => {
    if (!before) return;
    setBefore(undefined);
    const { part, loops } = before;
    void plays.does["play.stop"]();
    void plays.does["play.setRange"]({ film: film.id, ...part });
    void plays.does["play.loop"]({ on: loops });
    const is = turn.current ?? { ...now(), base: known.current, by: 0 };
    if (shows && is.cut && is.side) show(is.by, is as Turn);
  });
  // The film can be gone from the screen by then.
  useEffect(() => () => leave(false), [leave]);

  /** Whether what the cut goes along with has begun to play. */
  const went = useRef(false);
  /** How much later the cut is when this frame is the last one before it, or the first after. */
  const byAt = (is: Turn, at: number) => {
    const there = frameOf(is.base, is.cut);
    if (is.side === "back") return at - there + (is.opened ?? 0);
    return at + 1 - there;
  };
  /** Plays on beyond the cut, which goes along until K is pressed. */
  async function follow(way: 1 | -1) {
    settle();
    leave();
    const is = begin();
    if (!is) return;
    const [least, most] = limitsOf(is.base, is.cut, is.side);
    const far = nearestFrame(flicks(defaults.value.editor.trim.open), fps);
    const opened = is.side === "back" ? Math.max(-far, least) : Math.min(far, most);
    is.opened = opened;
    went.current = false;
    is.loops = before ? before.loops : plays.loops;
    if (is.loops) void plays.does["play.loop"]({ on: false });
    put(is, opened);
    await is.drag.done();
    if (turn.current !== is || is.opened === undefined) return;
    const there = frameOf(is.base, is.cut);
    const from = is.side === "back" ? there - is.opened : there - 1;
    await plays.does["play.seek"]({ film: film.id, t: startOf(Math.max(from, 0), fps) });
    if (turn.current !== is || is.opened === undefined) return;
    is.plays = true;
    plays.shuttle(way, false);
  }
  /** How far the cut can go along with what plays. */
  const reach = (is: Turn) => {
    const [least, most] = limitsOf(is.base, is.cut, is.side);
    return is.side === "back" ? [is.opened ?? least, most] : [least, is.opened ?? most];
  };
  function stopThere(is: Turn) {
    void plays.does["play.stop"]();
    if (is.loops) void plays.does["play.loop"]({ on: true });
  }
  /** It is where the film stands by now. */
  const finish = useSteady(() => {
    const is = turn.current;
    if (!is || is.opened === undefined) return;
    const [from = 0, most = 0] = reach(is);
    // Who stops it before it began is where it would have begun.
    const at = went.current ? byAt(is, plays.atOnce()) : 0;
    const to = Math.min(Math.max(at, from), most);
    stopThere(is);
    is.opened = undefined;
    put(is, to);
    tell(to);
    show(to, is);
    settle();
  });
  const goes = useSteady((n: number) => {
    const is = turn.current;
    if (!is || is.opened === undefined) return n;
    const { base, cut, side, opened } = is;
    finish();
    return movedTo(n, base, cut, side, [opened, is.by]);
  });
  const followed = useSteady((_: number, playing: boolean) => {
    const is = turn.current;
    if (!is || is.opened === undefined) {
      went.current = false;
      return;
    }
    if (!is.plays) return;
    if (playing) went.current = true;
    else if (!went.current) return;
    // The page can hear of the longer film only after it began to play.
    const by = byAt(is, plays.atOnce());
    tell(by);
    const [from = 0, to = 0] = reach(is);
    // At an end of what was opened, or of the film, nothing more comes.
    if (!playing || by < from || by > to) finish();
  });
  useEffect(() => followed(n, plays.playing), [n, plays.playing, followed]);

  const shuttle = useSteady((way: 1 | 0 | -1, held: boolean) => {
    const follows = turn.current?.opened !== undefined;
    if (way !== 0 && !follows) return held ? undefined : void follow(way);
    if (way !== 0) return plays.shuttle(way, held);
    if (follows) return finish();
    if (before) return leave();
    void plays.does["play.stop"]();
  });
  const cancel = useSteady(() => {
    const is = turn.current;
    if (!is || is.opened === undefined) return false;
    turn.current = undefined;
    setTold(undefined);
    stopThere(is);
    void sent(is.drag.cancel());
    show(0, is);
    return true;
  });

  const is = now();
  const step = useSteady(({ by }: { by: number }) => {
    if (turn.current?.opened !== undefined) finish();
    const all = cutsOf(known.current);
    const cut = all[Math.min(Math.max((now()?.at ?? 0) + by, 0), all.length - 1)];
    if (cut) choose({ ...trims, cut });
  });
  const takeSide = useSteady(({ side }: { side: Side }) => {
    if (turn.current?.opened !== undefined) finish();
    const cut = now()?.cut;
    if (!cut) return;
    if (sideAt(cut, side) !== side) return refused("badValue", "There is no shot on that side");
    choose({ cut, side });
  });
  useImperativeHandle(
    ref,
    (): Trimmer => ({
      "trim.go": step,
      "trim.side": takeSide,
      "trim.by": ({ frames }) => by(frames),
      "trim.around": around,
      ...{ shuttle, settle, cancel, goes },
      finish: () => {
        finish();
        settle();
        setTold(undefined);
      },
      leave: () => leave(false),
      holds: () => turn.current !== undefined,
      type: () => {
        const input = field.current?.querySelector("input");
        input?.focus();
        // The sign takes the place of what is there.
        input?.select();
      },
    }),
    [step, takeSide, by, around, shuttle, settle, cancel, goes, leave, finish],
  );

  if (!is) return <div data-trimming>This film has no shots yet</div>;
  const { far } = defaults.value.editor.trim;
  const number = (id: string | undefined) => byId(outline.shots, id ?? "")?.number ?? "";
  const { front, back } = is.cut;
  const sides = [
    ["front", front && `End of ${number(front)}`],
    ["both", front && back && "Both"],
    ["back", back && `Beginning of ${number(back)}`],
  ] as const;
  return (
    <div data-trimming>
      Cut {is.at + 1} of {cutsOf(known.current).length}{" "}
      <Do name="trim.go" given={{ by: -1 }} aria-label="Cut before">
        ↑
      </Do>{" "}
      <Do name="trim.go" given={{ by: 1 }} aria-label="Cut after">
        ↓
      </Do>{" "}
      {sides.map(
        ([side, says]) =>
          says && (
            <Do key={side} name="trim.side" given={{ side }} aria-pressed={is.side === side}>
              {says}
            </Do>
          ),
      )}{" "}
      {[-far, -1, 1, far].map((frames) => (
        <Do key={frames} name="trim.by" given={{ frames }}>
          {frames > 0 ? `+${frames}` : `−${-frames}`}
        </Do>
      ))}{" "}
      <span ref={field}>
        <TimeField
          label="By"
          as="shift"
          film={film.id}
          value="0"
          now={0}
          does="trim.by"
          read={read}
          enter={({ t = 0 }) => {
            by(nearestFrame(t, fps));
            // Then the keys trim again.
            field.current?.querySelector("input")?.blur();
            return true;
          }}
        />
      </span>{" "}
      <Do name="trim.around" aria-pressed={before !== undefined}>
        Play around it
      </Do>{" "}
      <Do name="trim.start" given={{ on: false }}>
        Done
      </Do>{" "}
      <output>{told && says(told, places(), number, fps)}</output>{" "}
      <small>Pull a shot to move what it shows, and with Alt to move where it stands.</small>
    </div>
  );
}

const many = (count: number, what: string) => `${count} ${what}${count === 1 ? "" : "s"}`;

/** What became of it: how much earlier or later, both lengths, the film, and what went along. */
function says(
  { base, cut, side, by, was }: Told,
  is: Map<string, number>,
  number: (id: string | undefined) => string,
  fps: FilmFrames["fps"],
): string {
  const [least, most] = limitsOf(base, cut, side);
  const far =
    by === 0 ? "as it was" : `${many(Math.abs(by), "frame")} ${by > 0 ? "later" : "earlier"}`;
  const left = by === least || by === most ? "Only one frame is left" : "";
  const long = (frames: number) => lengthText(startOf(frames, fps), fps);
  const then = after(base, cut, side, by);
  const lengths = [side !== "back" && cut.front, side !== "front" && cut.back].flatMap((id) => {
    const [old, now] = [base, then].map((all) => all.shots.find(({ shot }) => shot === id));
    return id && old && now ? [`${number(id)}: ${long(old.frames)} → ${long(now.frames)}`] : [];
  });
  const more = longerBy(side, by);
  const film = more === 0 ? "" : `film ${more > 0 ? "+" : "−"}${many(Math.abs(more), "frame")}`;
  const along = (kind: string, what: string) => {
    const moved = [...was].filter(([id, at]) => {
      const now = is.get(id);
      return (
        id.startsWith(kind) && now !== undefined && Math.abs(now - at) > FLICKS_PER_SECOND / 1e6
      );
    });
    return moved.length > 0 ? many(moved.length, what) : "";
  };
  const went = [along("au", "sound"), along("mk", "marker")].filter(Boolean).join(" and ");
  return [far, left, ...lengths, film, went && `${went} went along`].filter(Boolean).join(" · ");
}
