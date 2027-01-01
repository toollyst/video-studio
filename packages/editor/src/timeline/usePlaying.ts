import {
  type RefObject,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { type App, refused } from "../all/app.ts";
import type { Engine } from "../bridge/engine.ts";
import { ears, MOST_LATE, setEars } from "../bridge/media/device.ts";
import type { FilmFrames, FilmLook, Outline, Played, PlayState } from "../bridge/messages.ts";
import { nearestFrame, startOf } from "../bridge/time.ts";
import type { Doing } from "../Do.tsx";
import type { Moment } from "../move/hand.ts";
import { byId } from "../names.ts";
import type { Trouble } from "../top/Top.tsx";
import { ALL, faster, nextOf, shotStart } from "./play.ts";
import type { Time } from "./Timeline.tsx";

type Needs = {
  engine: Engine | undefined;
  running: RefObject<Engine | undefined>;
  /** The film that is on screen, if one is. */
  film: string | undefined;
  films: Outline["films"];
  frames: FilmFrames | undefined;
  /** The frame that the page shows. */
  n: number;
  setTime: (how: (old: Time) => Time) => void;
  setLook: (look: FilmLook) => void;
  setTrouble: (trouble: Trouble) => void;
  /** What is chosen in the scene that is on screen. */
  chosen: () => string[];
  act: Doing["act"];
  /** Before it goes to that frame. Gives which one it is by then. */
  leads: (n: number) => number;
};

/** Everything about a film that plays, and about going to another moment of it. */
export function usePlaying(needs: Needs) {
  const { engine, running, film, films, frames, n, setTime, setLook, setTrouble } = needs;
  const { chosen, act } = needs;
  const rate = frames?.fps;
  const [playing, setPlaying] = useState(false);
  /** How many frames were left out since it began to play. */
  const [missed, setMissed] = useState(0);
  /** How many times as fast it plays, and what comes again and again. */
  const [rates, setRates] = useState(0);
  const [part, setPart] = useState(ALL);
  const [loops, setLoops] = useState(false);
  /** The same as somebody wants it, before the engine has said so. */
  const wants = useRef({ rate: 0, part: ALL, asks: 0 });
  /** Where somebody went who goes on from there before that is drawn. */
  const went = useRef<number>(undefined);
  /** Whether K is held down, and whether J or L goes slowly meanwhile. */
  const slowly = useRef({ k: false, goes: false });
  /** How often somebody went elsewhere while it plays, and the engine does not know it yet. */
  const going = useRef(0);
  /** The frame that was on screen last while it plays. What is on the page can be older. */
  const heard = useRef(0);

  const hear = useEffectEvent((now: PlayState & Partial<Played>) => {
    // As long as nothing plays, the time is what somebody made it.
    if ((playing || now.playing) && now.film === film && rate && going.current === 0) {
      heard.current = now.at;
      setTime((old) => ({ ...old, moment: startOf(now.at, rate) }));
    }
    setPlaying(now.playing);
    setMissed(now.missed);
    const { rate: rates, from, to } = now;
    setRates(rates);
    setLoops(now.again);
    setPart((old) => (old.from === from && old.to === to ? old : { from, to }));
    if (wants.current.asks === 0) Object.assign(wants.current, { rate: rates, part: { from, to } });
    if (now.look) setLook(now.look);
    if (now.why) setTrouble({ why: now.why, restart: true });
  });
  useEffect(() => {
    if (engine) engine.onplay = (now) => hear(now);
  }, [engine]);

  /** Until this is answered the time is what somebody made it, and not where it played. */
  function untilThen(answer: Promise<unknown>) {
    going.current++;
    const there = () => {
      going.current--;
    };
    answer.then(there, there);
  }

  /** What is not looked at does not play. */
  function stop() {
    wants.current.rate = 0;
    running.current?.play("play.stop").catch(() => {});
  }

  /** It can have begun to play just now, and the page has not heard of it. */
  function stopBefore() {
    wants.current.rate = 0;
    if (running.current) untilThen(running.current.play("play.stop"));
  }

  function go(where: Partial<Time>) {
    const wanted = rate && where.moment !== undefined ? nearestFrame(where.moment, rate) : 0;
    const is = needs.leads(wanted);
    const to = rate && is !== wanted ? { ...where, moment: startOf(is, rate) } : where;
    setTime((old) => ({ ...old, ...to }));
    const engine = running.current;
    if (!engine || !film || !rate || !frames || to.moment === undefined) return;
    const there = nearestFrame(to.moment, rate);
    if (!playing) {
      const shown = Math.min(Math.max(there, 0), Math.max(frames.frames - 1, 0));
      went.current = shown === n ? undefined : shown;
      return;
    }
    heard.current = there;
    untilThen(engine.play("play.seek", { film, t: to.moment }));
  }

  /** What plays stops at the moment in which a hand took something. */
  function standStill({ when }: Moment) {
    if (!playing || !("T" in when)) return;
    go({ moment: when.T });
    stop();
  }

  /** The frame somebody sees who does something right now. */
  const atOnce = () => went.current ?? (playing ? heard.current : n);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another frame is when
  useLayoutEffect(() => {
    went.current = undefined;
  }, [n]);

  /** Stops there. */
  function stopAt(to: number) {
    if (!frames) return refused("badValue", "No film is seen now");
    if (playing) stop();
    const there = Math.min(Math.max(to, 0), frames.frames - 1);
    go({ moment: startOf(there, frames.fps) });
  }

  /** The points of what is chosen, as frames of the shot that is on screen. */
  async function toPoint(by: number) {
    const at = atOnce();
    const engine = running.current;
    if (!engine || !film) return;
    const its = await engine.ask("motion.path", { placements: chosen() });
    if ("refused" in its) return its;
    const paths = its.paths.flatMap((path) => ("points" in path ? path.points : []));
    const moments = paths.flatMap(({ t }) => t ?? []);
    const said = await engine.ask("film.framesAt", { film, at, moments });
    if ("refused" in said) return said;
    const to = nextOf(said.frames, at, by);
    if (to !== undefined) stopAt(to);
  }

  /** What J, K and L do, by themselves and while K is held down. */
  function shuttle(way: 1 | 0 | -1, held: boolean) {
    const is = slowly.current;
    if (way === 0) {
      is.k = true;
      if (!held) act("play.stop");
    } else if (!is.k) {
      if (!held) act("play.shuttle", { rate: faster(wants.current.rate, way) });
    } else if (!held) {
      act("play.step", { frames: way });
    } else if (!is.goes) {
      is.goes = true;
      act("play.shuttle", { rate: way / 2 });
    }
  }
  /** One of them is let go of. */
  function letGo(way: number | undefined) {
    const is = slowly.current;
    if (way === 0) is.k = false;
    if (is.goes) act("play.stop");
    is.goes = false;
  }

  /** What is not seen does not play. One that is not there or has no frame the engine refuses. */
  const unseen = (id: string) =>
    id !== film && byId(films, id)
      ? refused("badValue", "this film is not seen now", "view.scene shows it")
      : undefined;
  /** Until the engine has said what became of it, what is wanted is what was asked for. */
  async function asking<Said>(what: Partial<typeof wants.current>, asks: () => Said) {
    const is = Object.assign(wants.current, what);
    is.asks++;
    const said = await Promise.resolve(asks()).catch(() => undefined);
    is.asks--;
    return said;
  }

  const does = {
    "play.toggle": (args) => unseen(args.film) ?? running.current?.play("play.toggle", args),
    "play.seek": async (args) => {
      const said = unseen(args.film) ?? (await running.current?.play("play.seek", args));
      // One that stands does not say where it is, and the page would stay where it was.
      if (said && "at" in said && rate) {
        const moment = startOf(said.at, rate);
        setTime((old) => ({ ...old, moment }));
      }
      return said;
    },
    "play.stop": () => {
      wants.current.rate = 0;
      return running.current?.play("play.stop");
    },
    "play.shuttle": (args) =>
      unseen(args.film) ??
      asking({ rate: args.rate }, () => running.current?.play("play.shuttle", args)),
    "play.setRange": (args) =>
      unseen(args.film) ??
      asking({ part: { from: args.from ?? null, to: args.to ?? null } }, () =>
        running.current?.play("play.setRange", args),
      ),
    "play.loop": (args) => running.current?.play("play.loop", args),
    "play.setSound": ({ on, late }) => {
      if (Math.abs(late ?? 0) > MOST_LATE)
        return refused("outOfRange", `"late" goes from -${MOST_LATE} to ${MOST_LATE} milliseconds`);
      const isOn = on ?? (typeof late === "number" ? ears.value.on : !ears.value.on);
      setEars({ on: isOn, late: late ?? ears.value.late });
    },
    "play.step": ({ frames }) => stopAt(atOnce() + frames),
    "play.toShot": ({ by }) => frames && stopAt(shotStart(frames, atOnce(), by)),
    "play.toPoint": ({ by }) => toPoint(by),
    "play.toStart": () => stopAt(0),
    "play.toEnd": () => stopAt(Number.MAX_SAFE_INTEGER),
  } satisfies Partial<App>;

  const is = { playing, missed, rate: rates, part, loops, wants };
  return {
    ...is,
    ended: () => setPlaying(false),
    stop,
    stopBefore,
    go,
    standStill,
    atOnce,
    /** Whether somebody went elsewhere while it plays, and that is not on screen yet. */
    isGoing: () => going.current > 0,
    shuttle,
    letGo,
    does,
  };
}
